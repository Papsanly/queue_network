use crate::{
    metadata::{get_type, MetadataStore, PatientType},
    queues::Queue,
    stats::{Stats, StepStats},
    weighted_average::{weighted_average, weighted_total},
};
use std::{collections::VecDeque, fmt::Debug, time::Duration};

pub struct PriorityQueue {
    metadata: MetadataStore,
    priority_type: PatientType,
    queue: VecDeque<usize>,
    capacity: Option<usize>,
    pub lengths: Vec<(Duration, usize)>,
}

#[derive(Debug)]
pub struct PriorityQueueStats {
    final_length: usize,
    average_length: f32,
}

#[derive(Debug)]
pub struct PriorityQueueStepStats {
    length: usize,
}

impl PriorityQueue {
    pub fn new(metadata: MetadataStore, priority_type: PatientType) -> Self {
        Self {
            metadata,
            priority_type,
            queue: VecDeque::new(),
            capacity: None,
            lengths: Vec::new(),
        }
    }

    pub fn with_capacity(mut self, capacity: usize) -> Self {
        self.capacity = Some(capacity);
        self
    }
}

impl Queue for PriorityQueue {
    fn length(&self) -> usize {
        self.queue.len()
    }

    fn weighted_total(&self) -> f32 {
        weighted_total(&self.lengths)
    }

    fn capacity(&self) -> Option<usize> {
        self.capacity
    }

    fn enqueue(&mut self, event_id: usize, simulation_duration: Duration) {
        self.queue.push_back(event_id);
        self.lengths.push((simulation_duration, self.queue.len()));
    }

    fn dequeue(&mut self, simulation_duration: Duration) -> usize {
        let priority_pos = self
            .queue
            .iter()
            .position(|&id| get_type(&self.metadata, id) == Some(self.priority_type));

        let event_id = match priority_pos {
            Some(pos) => self.queue.remove(pos).unwrap(),
            None => self
                .queue
                .pop_front()
                .expect("queue should not be empty when dequeueing"),
        };

        self.lengths.push((simulation_duration, self.queue.len()));
        event_id
    }
}

impl Stats for PriorityQueue {
    fn stats(&self) -> Box<dyn Debug> {
        Box::new(PriorityQueueStats {
            final_length: self.queue.len(),
            average_length: weighted_average(&self.lengths),
        })
    }
}

impl StepStats for PriorityQueue {
    fn step_stats(&self) -> Box<dyn Debug> {
        Box::new(PriorityQueueStepStats {
            length: self.queue.len(),
        })
    }
}
