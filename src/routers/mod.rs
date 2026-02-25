mod direct;
mod priority;
mod probability;
mod shortest_queue;
mod type_router;

use crate::blocks::{Block, BlockId};
pub use direct::DirectRouter;
pub use probability::ProbabilityRouter;
pub use shortest_queue::ShortestQueueRouter;
use std::collections::HashMap;
pub use type_router::TypeRouter;

pub trait Router {
    fn next(&self, blocks: &HashMap<BlockId, Box<dyn Block>>, event_id: usize) -> Option<BlockId>;
}
