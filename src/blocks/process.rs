use crate::{
    blocks::{Block, BlockId},
    devices::Devices,
    events::{Event, EventType},
    queues::Queue,
    routers::Router,
    stats::{Stats, StepStats},
};
use std::{
    collections::{BinaryHeap, HashMap},
    fmt::Debug,
    time::Duration,
};

#[derive(Debug)]
pub struct ProcessBlockStepStats {
    pub processed: usize,
    pub rejections: usize,
    pub devices: Box<dyn Debug>,
    pub rejection_probability: f32,
    pub queue: Box<dyn Debug>,
}

#[derive(Debug)]
pub struct ProcessBlockStats {
    pub processed: usize,
    pub rejections: usize,
    pub devices: Box<dyn Debug>,
    pub rejection_probability: f32,
    pub queue: Box<dyn Debug>,
    pub average_waited_time: f32,
    pub average_event_duration: f32,
}

pub struct ProcessBlock {
    pub id: BlockId,
    pub queue: Option<Box<dyn Queue>>,
    pub devices: Devices,
    pub processed: usize,
    pub rejections: usize,
    event_durations: HashMap<usize, (Option<Duration>, Option<Duration>)>,
    router: Box<dyn Router>,
    delay_fn: Box<dyn Fn(usize) -> Duration>,
    on_enter: Option<Box<dyn Fn(usize, Duration)>>,
}

pub struct ProcessBlockBuilder {
    id: BlockId,
    router: Option<Box<dyn Router>>,
    delay_fn: Option<Box<dyn Fn(usize) -> Duration>>,
    devices: Devices,
    queue: Option<Box<dyn Queue>>,
    on_enter: Option<Box<dyn Fn(usize, Duration)>>,
}

impl ProcessBlockBuilder {
    pub fn router(mut self, router: impl Router + 'static) -> Self {
        self.router = Some(Box::new(router));
        self
    }

    pub fn delay_fn(mut self, delay_fn: impl Fn(usize) -> Duration + 'static) -> Self {
        self.delay_fn = Some(Box::new(delay_fn));
        self
    }

    pub fn queue(mut self, queue: impl Queue + 'static) -> Self {
        self.queue = Some(Box::new(queue));
        self
    }

    pub fn devices(mut self, devices: impl Into<Devices>) -> Self {
        self.devices = devices.into();
        self
    }

    pub fn on_enter(mut self, on_enter: impl Fn(usize, Duration) + 'static) -> Self {
        self.on_enter = Some(Box::new(on_enter));
        self
    }

    pub fn build(self) -> ProcessBlock {
        ProcessBlock {
            id: self.id,
            queue: self.queue,
            processed: 0,
            rejections: 0,
            devices: self.devices,
            router: self.router.expect("ProcessBlock requires a router"),
            delay_fn: self.delay_fn.expect("ProcessBlock requires a delay_fn"),
            event_durations: HashMap::new(),
            on_enter: self.on_enter,
        }
    }
}

impl ProcessBlock {
    pub fn builder(id: BlockId) -> ProcessBlockBuilder {
        ProcessBlockBuilder {
            id,
            router: None,
            delay_fn: None,
            devices: Devices::default(),
            queue: None,
            on_enter: None,
        }
    }

    fn delay(&self, event_id: usize) -> Duration {
        (self.delay_fn)(event_id)
    }
}

impl Stats for ProcessBlock {
    fn stats(&self) -> Box<dyn Debug> {
        let event_durations = self
            .event_durations
            .iter()
            .filter(|(_, (start, end))| start.is_some() && end.is_some());
        Box::new(ProcessBlockStats {
            processed: self.processed,
            rejections: self.rejections,
            devices: self.devices.stats(),
            rejection_probability: if self.rejections + self.processed > 0 {
                self.rejections as f32 / (self.rejections + self.processed) as f32
            } else {
                0.0
            },
            queue: self
                .queue
                .as_ref()
                .map(|q| q.stats())
                .unwrap_or(Box::new(None::<()>)),
            average_waited_time: self
                .queue
                .as_ref()
                .map(|q| {
                    if self.processed > 0 {
                        q.weighted_total() / self.processed as f32
                    } else {
                        0.0
                    }
                })
                .unwrap_or(0.0),
            average_event_duration: {
                let count = event_durations.clone().count();
                if count > 0 {
                    event_durations
                        .map(|(_, (start, end))| end.unwrap() - start.unwrap())
                        .sum::<Duration>()
                        .as_secs_f32()
                        / count as f32
                } else {
                    0.0
                }
            },
        })
    }
}

impl StepStats for ProcessBlock {
    fn step_stats(&self) -> Box<dyn Debug> {
        Box::new(ProcessBlockStepStats {
            processed: self.processed,
            rejections: self.rejections,
            devices: self.devices.step_stats(),
            rejection_probability: if self.rejections + self.processed > 0 {
                self.rejections as f32 / (self.rejections + self.processed) as f32
            } else {
                0.0
            },
            queue: self
                .queue
                .as_ref()
                .map(|q| q.step_stats())
                .unwrap_or(Box::new(None::<()>)),
        })
    }
}

impl Block for ProcessBlock {
    fn id(&self) -> BlockId {
        self.id
    }

    fn kind(&self) -> &'static str {
        "process"
    }

    fn next(&self, blocks: &HashMap<BlockId, Box<dyn Block>>, event_id: usize) -> Option<BlockId> {
        self.router.next(blocks, event_id)
    }

    fn queue(&self) -> Option<&dyn Queue> {
        self.queue.as_deref()
    }

    fn init(&mut self, event_queue: &mut BinaryHeap<Event>) {
        let event_ids: Vec<usize> = self.devices.active_events().copied().collect();
        for event_id in event_ids {
            event_queue.push(Event(
                self.delay(event_id),
                self.id,
                EventType::Out,
                event_id,
            ));
        }
    }

    fn process_in(
        &mut self,
        event_id: usize,
        event_queue: &mut BinaryHeap<Event>,
        simulation_duration: Duration,
    ) -> bool {
        if let Some(on_enter) = &self.on_enter {
            on_enter(event_id, simulation_duration);
        }
        self.event_durations
            .insert(event_id, (Some(simulation_duration), None));
        if self.devices.idle() != 0 {
            self.devices.load(event_id, simulation_duration);
            event_queue.push(Event(
                simulation_duration + self.delay(event_id),
                self.id,
                EventType::Out,
                event_id,
            ));
            true
        } else {
            let Some(queue) = &mut self.queue else {
                self.rejections += 1;
                return false;
            };
            if queue.length() < queue.capacity().unwrap_or(usize::MAX) {
                queue.enqueue(event_id, simulation_duration);
                true
            } else {
                self.rejections += 1;
                false
            }
        }
    }

    fn process_out(
        &mut self,
        event_id: usize,
        event_queue: &mut BinaryHeap<Event>,
        simulation_duration: Duration,
    ) {
        self.event_durations.entry(event_id).or_default().1 = Some(simulation_duration);
        self.processed += 1;
        self.devices.unload(event_id, simulation_duration);
        if let Some(queue) = &mut self.queue {
            if queue.length() != 0 {
                let next_event_id = queue.dequeue(simulation_duration);
                let delay = self.delay(next_event_id);
                self.devices.load(next_event_id, simulation_duration);
                event_queue.push(Event(
                    simulation_duration + delay,
                    self.id,
                    EventType::Out,
                    next_event_id,
                ));
            }
        }
    }
}
