use rand::{distr::Distribution, rng, Rng};
use rand_distr::Gamma;
use std::time::Duration;

pub struct Deterministic {
    value: f32,
}

impl Deterministic {
    pub fn new(value: f32) -> Deterministic {
        Deterministic { value }
    }
}

impl Distribution<f32> for Deterministic {
    fn sample<R: Rng + ?Sized>(&self, _rng: &mut R) -> f32 {
        self.value
    }
}

/// Creates an Erlang distribution with given shape `k` and `mean`.
/// Erlang(k, mean) = Gamma(shape=k, scale=mean/k).
pub fn erlang(k: u32, mean: f32) -> Gamma<f32> {
    let scale = mean / k as f32;
    Gamma::new(k as f32, scale).expect("invalid Erlang parameters")
}

/// Helper: wraps a `Distribution<f32>` into a delay function `Fn(usize) -> Duration`.
/// The `event_id` is ignored — every call samples from the same distribution.
pub fn delay_from<D: Distribution<f32> + 'static>(dist: D) -> Box<dyn Fn(usize) -> Duration> {
    Box::new(move |_event_id: usize| {
        let sample: f32 = rng().sample(&dist);
        Duration::from_secs_f32(sample.max(0.0))
    })
}
