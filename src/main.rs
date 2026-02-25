mod blocks;
mod devices;
mod distributions;
mod events;
mod metadata;
mod network;
mod queues;
mod routers;
mod stats;
mod weighted_average;

use crate::{
    blocks::{CreateBlock, DisposeBlock, ProcessBlock},
    devices::Devices,
    distributions::{delay_from, erlang},
    metadata::{get_type, new_metadata_store, set_type},
    network::QueueNetwork,
    queues::{PriorityQueue, RegularQueue},
    routers::{DirectRouter, TypeRouter},
};
use rand::{rng, Rng};
use rand_distr::{Exp, Uniform};
use std::{cell::RefCell, rc::Rc, time::Duration};

fn main() {
    let metadata = new_metadata_store();

    // --- Shared statistics collectors ---

    // Track lab arrival times for computing inter-arrival intervals
    let lab_arrivals: Rc<RefCell<Vec<Duration>>> = Rc::new(RefCell::new(Vec::new()));

    // Track per-patient arrival times (set at create)
    let arrival_times: Rc<RefCell<std::collections::HashMap<usize, Duration>>> =
        Rc::new(RefCell::new(std::collections::HashMap::new()));

    // Track per-patient original type (before any transforms)
    let original_types: Rc<RefCell<std::collections::HashMap<usize, u8>>> =
        Rc::new(RefCell::new(std::collections::HashMap::new()));

    // Track completion times: (event_id, duration_in_system)
    let completion_times: Rc<RefCell<Vec<(usize, u8, f32)>>> = Rc::new(RefCell::new(Vec::new()));

    // --- Distributions ---
    let arrival_dist = Exp::new(1.0_f32 / 15.0).unwrap();
    let escort_dist = Uniform::new(3.0_f32, 8.0).unwrap();
    let travel_to_lab_dist = Uniform::new(2.0_f32, 5.0).unwrap();
    let travel_from_lab_dist = Uniform::new(2.0_f32, 5.0).unwrap();
    let lab_registration_dist = erlang(3, 4.5);
    let lab_analysis_dist = erlang(2, 4.0);

    // Type-dependent registration times at admission doctor
    let admission_meta = metadata.clone();
    let admission_delay: Box<dyn Fn(usize) -> Duration> = Box::new(move |event_id: usize| {
        let patient_type = get_type(&admission_meta, event_id).unwrap_or(1);
        let mean: f32 = match patient_type {
            1 => 15.0,
            2 => 40.0,
            3 => 30.0,
            _ => 15.0,
        };
        let dist = Exp::new(1.0 / mean).unwrap();
        let sample: f32 = rng().sample(dist);
        Duration::from_secs_f32(sample.max(0.0))
    });

    // --- on_create: assign patient type by probability, record arrival time ---
    let create_meta = metadata.clone();
    let create_arrival_times = arrival_times.clone();
    let create_original_types = original_types.clone();
    let on_create = move |event_id: usize, time: Duration| {
        let r: f32 = rng().random();
        let patient_type: u8 = if r < 0.5 {
            1
        } else if r < 0.6 {
            2
        } else {
            3
        };
        set_type(&create_meta, event_id, patient_type);
        create_arrival_times.borrow_mut().insert(event_id, time);
        create_original_types
            .borrow_mut()
            .insert(event_id, patient_type);
    };

    // --- on_enter for travel_from_lab: change type 2 -> 1 ---
    let transform_meta = metadata.clone();
    let on_enter_transform = move |event_id: usize, _time: Duration| {
        set_type(&transform_meta, event_id, 1);
    };

    // --- on_enter for travel_to_lab: record lab arrival time ---
    let lab_arrivals_ref = lab_arrivals.clone();
    let on_enter_lab = move |_event_id: usize, time: Duration| {
        lab_arrivals_ref.borrow_mut().push(time);
    };

    // --- on_enter for dispose_ward: record completion ---
    let ward_arrival_times = arrival_times.clone();
    let ward_original_types = original_types.clone();
    let ward_completions = completion_times.clone();
    let on_enter_ward = move |event_id: usize, time: Duration| {
        if let Some(&arrival) = ward_arrival_times.borrow().get(&event_id) {
            let orig_type = ward_original_types
                .borrow()
                .get(&event_id)
                .copied()
                .unwrap_or(0);
            let duration = (time - arrival).as_secs_f32();
            ward_completions
                .borrow_mut()
                .push((event_id, orig_type, duration));
        }
    };

    // --- on_enter for dispose_exit: record completion (type 3) ---
    let exit_arrival_times = arrival_times.clone();
    let exit_original_types = original_types.clone();
    let exit_completions = completion_times.clone();
    let on_enter_exit = move |event_id: usize, time: Duration| {
        if let Some(&arrival) = exit_arrival_times.borrow().get(&event_id) {
            let orig_type = exit_original_types
                .borrow()
                .get(&event_id)
                .copied()
                .unwrap_or(0);
            let duration = (time - arrival).as_secs_f32();
            exit_completions
                .borrow_mut()
                .push((event_id, orig_type, duration));
        }
    };

    // --- Routers ---
    // After admission: type 1 -> escort, type 2,3 -> travel_to_lab
    let admission_router = TypeRouter::new(
        metadata.clone(),
        &[(1, "escort"), (2, "travel_to_lab"), (3, "travel_to_lab")],
    );

    // After lab_analysis: type 2 -> travel_from_lab, type 3 -> dispose_exit
    let lab_analysis_router = TypeRouter::new(
        metadata.clone(),
        &[(2, "travel_from_lab"), (3, "dispose_exit")],
    );

    // --- Build network ---
    let mut network = QueueNetwork::new()
        // CREATE: patients arrive, exponential mean=15 min
        .add_block(
            CreateBlock::builder("create")
                .delay_fn(delay_from(arrival_dist))
                .router(DirectRouter::new("admission_doctor"))
                .on_create(on_create)
                .build(),
        )
        // ADMISSION DOCTOR: 2 doctors, priority queue (type 1 first)
        .add_block(
            ProcessBlock::builder("admission_doctor")
                .delay_fn(admission_delay)
                .devices(Devices::new(2))
                .queue(PriorityQueue::new(metadata.clone(), 1))
                .router(admission_router)
                .build(),
        )
        // ESCORT: 3 escorts, uniform 3-8 min, unlimited queue
        .add_block(
            ProcessBlock::builder("escort")
                .delay_fn(delay_from(escort_dist))
                .devices(Devices::new(3))
                .queue(RegularQueue::default())
                .router(DirectRouter::new("dispose_ward"))
                .build(),
        )
        // TRAVEL TO LAB: infinite devices, uniform 2-5 min, track arrivals
        .add_block(
            ProcessBlock::builder("travel_to_lab")
                .delay_fn(delay_from(travel_to_lab_dist))
                .devices(Devices::infinite())
                .on_enter(on_enter_lab)
                .router(DirectRouter::new("lab_registration"))
                .build(),
        )
        // LAB REGISTRATION: 1 registrar, Erlang k=3 mean=4.5
        .add_block(
            ProcessBlock::builder("lab_registration")
                .delay_fn(delay_from(lab_registration_dist))
                .devices(Devices::new(1))
                .queue(RegularQueue::default())
                .router(DirectRouter::new("lab_analysis"))
                .build(),
        )
        // LAB ANALYSIS: 2 lab technicians, Erlang k=2 mean=4
        .add_block(
            ProcessBlock::builder("lab_analysis")
                .delay_fn(delay_from(lab_analysis_dist))
                .devices(Devices::new(2))
                .queue(RegularQueue::default())
                .router(lab_analysis_router)
                .build(),
        )
        // TRAVEL FROM LAB: infinite devices, uniform 2-5 min, transform type 2 -> 1
        .add_block(
            ProcessBlock::builder("travel_from_lab")
                .delay_fn(delay_from(travel_from_lab_dist))
                .devices(Devices::infinite())
                .on_enter(on_enter_transform)
                .router(DirectRouter::new("admission_doctor"))
                .build(),
        )
        // DISPOSE: ward delivery (types 1 and 2 after escort)
        .add_block(DisposeBlock::new("dispose_ward").on_dispose(on_enter_ward))
        // DISPOSE: lab exit (type 3 after lab analysis)
        .add_block(DisposeBlock::new("dispose_exit").on_dispose(on_enter_exit));

    // Simulate for 480 minutes (8 hours)
    network.simulate(Duration::from_secs_f32(480.0));

    // --- Print block statistics ---
    println!("\n============================================================");
    println!("======== Результати симуляції лікарні (480 хв) ========");
    println!("============================================================\n");

    let block_order = [
        "create",
        "admission_doctor",
        "escort",
        "travel_to_lab",
        "lab_registration",
        "lab_analysis",
        "travel_from_lab",
        "dispose_ward",
        "dispose_exit",
    ];

    for block_id in &block_order {
        if let Some(block) = network.blocks.get(block_id) {
            println!("{}: {:#?}", block_id, block.stats());
        }
    }

    // --- Required statistics ---
    println!("\n============================================");
    println!("======== Необхідна статистика ========");
    println!("============================================\n");

    // 1. System time by patient type
    let completions = completion_times.borrow();
    let mut type1_times: Vec<f32> = Vec::new();
    let mut type2_times: Vec<f32> = Vec::new();
    let mut type3_times: Vec<f32> = Vec::new();

    for &(_id, orig_type, duration) in completions.iter() {
        match orig_type {
            1 => type1_times.push(duration),
            2 => type2_times.push(duration),
            3 => type3_times.push(duration),
            _ => {}
        }
    }

    let avg = |v: &[f32]| -> f32 {
        if v.is_empty() {
            0.0
        } else {
            v.iter().sum::<f32>() / v.len() as f32
        }
    };

    println!("1) Середній час перебування хворого в системі:");
    println!(
        "   Тип 1 (обстежені, направлені на лікування): {:.2} хв ({} пацієнтів)",
        avg(&type1_times),
        type1_times.len()
    );
    println!(
        "   Тип 2 (не повністю обстежені):              {:.2} хв ({} пацієнтів)",
        avg(&type2_times),
        type2_times.len()
    );
    println!(
        "   Тип 3 (попереднє обстеження):               {:.2} хв ({} пацієнтів)",
        avg(&type3_times),
        type3_times.len()
    );

    let all_times: Vec<f32> = completions.iter().map(|&(_, _, d)| d).collect();
    println!(
        "   Загальний середній:                         {:.2} хв ({} пацієнтів)",
        avg(&all_times),
        all_times.len()
    );

    // 2. Lab inter-arrival intervals
    let arrivals = lab_arrivals.borrow();
    let mut sorted_arrivals = arrivals.clone();
    sorted_arrivals.sort();

    if sorted_arrivals.len() >= 2 {
        let intervals: Vec<f32> = sorted_arrivals
            .windows(2)
            .map(|w| (w[1] - w[0]).as_secs_f32())
            .collect();
        let avg_interval = intervals.iter().sum::<f32>() / intervals.len() as f32;
        println!("\n2) Інтервал між прибуттями хворих у лабораторію:");
        println!(
            "   Середній інтервал: {:.2} хв ({} прибуттів у лабораторію)",
            avg_interval,
            sorted_arrivals.len()
        );
    } else {
        println!("\n2) Недостатньо даних для обчислення інтервалу між прибуттями в лабораторію");
    }

    // Additional useful stats
    println!("\n--- Додаткова статистика ---");
    println!(
        "Всього створено пацієнтів: {}",
        network
            .blocks
            .get("create")
            .map(|b| format!("{:?}", b.stats()))
            .unwrap_or_default()
    );
    println!(
        "Доставлено в палату:       {}",
        network
            .blocks
            .get("dispose_ward")
            .map(|b| format!("{:?}", b.stats()))
            .unwrap_or_default()
    );
    println!(
        "Вийшли з лабораторії:      {}",
        network
            .blocks
            .get("dispose_exit")
            .map(|b| format!("{:?}", b.stats()))
            .unwrap_or_default()
    );
}
