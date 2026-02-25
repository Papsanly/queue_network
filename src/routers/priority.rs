use crate::{
    blocks::{Block, BlockId},
    routers::Router,
};
use std::collections::HashMap;

pub struct PriorityRouter {
    routes: Vec<BlockId>,
}

impl PriorityRouter {
    pub fn new(queues: &[BlockId]) -> Self {
        Self {
            routes: queues.to_vec(),
        }
    }
}

impl Router for PriorityRouter {
    fn next(&self, blocks: &HashMap<BlockId, Box<dyn Block>>, _event_id: usize) -> Option<BlockId> {
        self.routes
            .iter()
            .min_by_key(|&block_id| {
                blocks
                    .get(block_id)
                    .expect("block id in priority router should exist in blocks")
                    .queue()
                    .expect("block in priority router should have a queue")
                    .length()
            })
            .cloned()
    }
}
