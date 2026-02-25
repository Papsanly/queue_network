use crate::{
    blocks::{Block, BlockId},
    events::Event,
    stats::{Stats, StepStats},
};
use std::{
    collections::{BinaryHeap, HashMap},
    fmt::Debug,
    time::Duration,
};

#[derive(Debug)]
pub struct DisposeBlockStats {
    pub disposed_events: usize,
}

pub struct DisposeBlock {
    pub id: BlockId,
    pub disposed_events: usize,
    on_dispose: Option<Box<dyn Fn(usize, Duration)>>,
}

impl DisposeBlock {
    pub fn new(id: BlockId) -> Self {
        Self {
            id,
            disposed_events: 0,
            on_dispose: None,
        }
    }

    pub fn on_dispose(mut self, on_dispose: impl Fn(usize, Duration) + 'static) -> Self {
        self.on_dispose = Some(Box::new(on_dispose));
        self
    }
}

impl Stats for DisposeBlock {
    fn stats(&self) -> Box<dyn Debug> {
        Box::new(DisposeBlockStats {
            disposed_events: self.disposed_events,
        })
    }
}

impl StepStats for DisposeBlock {
    fn step_stats(&self) -> Box<dyn Debug> {
        self.stats()
    }
}

impl Block for DisposeBlock {
    fn id(&self) -> BlockId {
        self.id
    }

    fn kind(&self) -> &'static str {
        "dispose"
    }

    fn next(
        &self,
        _blocks: &HashMap<BlockId, Box<dyn Block>>,
        _event_id: usize,
    ) -> Option<BlockId> {
        None
    }

    fn process_in(
        &mut self,
        event_id: usize,
        _event_queue: &mut BinaryHeap<Event>,
        simulation_duration: Duration,
    ) -> bool {
        self.disposed_events += 1;
        if let Some(on_dispose) = &self.on_dispose {
            on_dispose(event_id, simulation_duration);
        }
        true
    }
}
