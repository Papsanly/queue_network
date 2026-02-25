use crate::{
    blocks::{Block, BlockId},
    metadata::{get_type, MetadataStore},
    routers::Router,
};
use std::collections::HashMap;

pub struct TypeRouter {
    metadata: MetadataStore,
    routes: HashMap<u8, BlockId>,
    default: Option<BlockId>,
}

impl TypeRouter {
    pub fn new(metadata: MetadataStore, routes: &[(u8, BlockId)]) -> Self {
        Self {
            metadata,
            routes: routes.iter().copied().collect(),
            default: None,
        }
    }

    pub fn with_default(mut self, default: BlockId) -> Self {
        self.default = Some(default);
        self
    }
}

impl Router for TypeRouter {
    fn next(&self, _blocks: &HashMap<BlockId, Box<dyn Block>>, event_id: usize) -> Option<BlockId> {
        let patient_type = get_type(&self.metadata, event_id).unwrap_or(0);
        self.routes.get(&patient_type).copied().or(self.default)
    }
}
