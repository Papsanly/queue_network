use crate::{
    blocks::{Block, BlockId},
    routers::Router,
};
use std::collections::HashMap;

/// Routes events to destinations in fixed priority order.
/// Picks the first route (highest priority) whose queue is not at capacity.
/// If all queues are full, falls back to the highest-priority route.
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
    fn next(&self, blocks: &HashMap<BlockId, Box<dyn Block>>) -> Option<BlockId> {
        for &block_id in &self.routes {
            let block = blocks
                .get(block_id)
                .expect("block id in priority router should exist in blocks");

            match block.queue() {
                Some(queue) => {
                    let capacity = queue.capacity().unwrap_or(usize::MAX);
                    if queue.length() < capacity {
                        return Some(block_id);
                    }
                }
                None => {
                    // No queue — block accepts directly (or rejects internally)
                    return Some(block_id);
                }
            }
        }

        // All routes are full — fall back to highest priority
        self.routes.first().cloned()
    }
}
