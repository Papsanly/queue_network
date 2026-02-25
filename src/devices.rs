use crate::{
    stats::{Stats, StepStats},
    weighted_average::weighted_average,
};
use std::{collections::HashSet, fmt::Debug, time::Duration};

pub struct Devices {
    capacity: Option<usize>,
    active: HashSet<usize>,
    pub workloads: Vec<(Duration, f32)>,
}

#[derive(Debug)]
pub struct DevicesStats {
    capacity: String,
    busy: usize,
    average_workload: f32,
}

#[derive(Debug)]
pub struct DevicesStepStats {
    busy: usize,
    workload: f32,
}

impl Default for Devices {
    fn default() -> Self {
        Self::new(1)
    }
}

impl Devices {
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity: Some(capacity),
            active: HashSet::new(),
            workloads: Vec::new(),
        }
    }

    pub fn infinite() -> Self {
        Self {
            capacity: None,
            active: HashSet::new(),
            workloads: Vec::new(),
        }
    }

    pub fn busy(&self) -> usize {
        self.active.len()
    }

    pub fn idle(&self) -> usize {
        match self.capacity {
            Some(cap) => cap - self.active.len(),
            None => usize::MAX,
        }
    }

    pub fn count(&self) -> Option<usize> {
        self.capacity
    }

    pub fn load(&mut self, event_id: usize, simulation_duration: Duration) {
        if let Some(cap) = self.capacity {
            if self.active.len() >= cap {
                panic!("all devices are busy");
            }
        }
        self.active.insert(event_id);
        self.workloads.push((simulation_duration, self.workload()));
    }

    pub fn unload(&mut self, event_id: usize, simulation_duration: Duration) {
        if !self.active.remove(&event_id) {
            panic!("event id {} not found in active devices", event_id);
        }
        self.workloads.push((simulation_duration, self.workload()));
    }

    pub fn workload(&self) -> f32 {
        match self.capacity {
            Some(cap) if cap > 0 => self.active.len() as f32 / cap as f32,
            _ => 0.0,
        }
    }

    pub fn active_events(&self) -> impl Iterator<Item = &usize> {
        self.active.iter()
    }
}

impl Stats for Devices {
    fn stats(&self) -> Box<dyn Debug> {
        Box::new(DevicesStats {
            capacity: match self.capacity {
                Some(cap) => cap.to_string(),
                None => "infinite".to_string(),
            },
            busy: self.active.len(),
            average_workload: weighted_average(&self.workloads),
        })
    }
}

impl StepStats for Devices {
    fn step_stats(&self) -> Box<dyn Debug> {
        Box::new(DevicesStepStats {
            busy: self.active.len(),
            workload: self.workload(),
        })
    }
}
