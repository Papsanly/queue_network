use crate::{
    blocks::{Block, BlockId},
    events::{Event, EventType},
    routers::Router,
    stats::{Stats, StepStats},
};
use std::{
    collections::{BinaryHeap, HashMap},
    fmt::Debug,
    time::Duration,
};

pub struct CreateBlockBuilder {
    id: BlockId,
    first_at: (usize, Duration),
    router: Option<Box<dyn Router>>,
    delay_fn: Option<Box<dyn Fn(usize) -> Duration>>,
    on_create: Option<Box<dyn Fn(usize, Duration)>>,
}

impl CreateBlockBuilder {
    pub fn delay_fn(mut self, delay_fn: impl Fn(usize) -> Duration + 'static) -> Self {
        self.delay_fn = Some(Box::new(delay_fn));
        self
    }

    pub fn router(mut self, router: impl Router + 'static) -> Self {
        self.router = Some(Box::new(router));
        self
    }

    pub fn first_at(mut self, first_at: (usize, Duration)) -> Self {
        self.first_at = first_at;
        self
    }

    pub fn on_create(mut self, on_create: impl Fn(usize, Duration) + 'static) -> Self {
        self.on_create = Some(Box::new(on_create));
        self
    }

    pub fn build(self) -> CreateBlock {
        CreateBlock {
            id: self.id,
            first_at: self.first_at,
            created_events: 0,
            router: self.router.expect("CreateBlock requires a router"),
            delay_fn: self.delay_fn.expect("CreateBlock requires a delay_fn"),
            on_create: self.on_create,
        }
    }
}

#[derive(Debug)]
pub struct CreateBlockStats {
    pub created_events: usize,
}

pub struct CreateBlock {
    pub id: BlockId,
    pub created_events: usize,
    router: Box<dyn Router>,
    first_at: (usize, Duration),
    delay_fn: Box<dyn Fn(usize) -> Duration>,
    on_create: Option<Box<dyn Fn(usize, Duration)>>,
}

impl CreateBlock {
    pub fn builder(id: BlockId) -> CreateBlockBuilder {
        CreateBlockBuilder {
            id,
            first_at: (0, Duration::ZERO),
            router: None,
            delay_fn: None,
            on_create: None,
        }
    }

    fn delay(&self, event_id: usize) -> Duration {
        (self.delay_fn)(event_id)
    }
}

impl Stats for CreateBlock {
    fn stats(&self) -> Box<dyn Debug> {
        Box::new(CreateBlockStats {
            created_events: self.created_events,
        })
    }
}

impl StepStats for CreateBlock {
    fn step_stats(&self) -> Box<dyn Debug> {
        self.stats()
    }
}

impl Block for CreateBlock {
    fn id(&self) -> BlockId {
        self.id
    }

    fn kind(&self) -> &'static str {
        "create"
    }

    fn next(&self, blocks: &HashMap<BlockId, Box<dyn Block>>, event_id: usize) -> Option<BlockId> {
        self.router.next(blocks, event_id)
    }

    fn init(&mut self, event_queue: &mut BinaryHeap<Event>) {
        event_queue.push(Event(
            self.first_at.1,
            self.id,
            EventType::Out,
            self.first_at.0,
        ));
    }

    fn process_out(
        &mut self,
        event_id: usize,
        event_queue: &mut BinaryHeap<Event>,
        simulation_duration: Duration,
    ) {
        if let Some(on_create) = &self.on_create {
            on_create(event_id, simulation_duration);
        }
        event_queue.push(Event(
            simulation_duration + self.delay(event_id),
            self.id,
            EventType::Out,
            event_id + 1,
        ));
        self.created_events += 1;
    }
}
