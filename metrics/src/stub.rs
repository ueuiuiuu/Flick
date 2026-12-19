//! Empty sampler for non-Windows hosts (the UI itself targets Windows).

use crate::Snapshot;

pub struct Sampler;

impl Sampler {
    pub fn new() -> Self {
        Sampler
    }

    pub fn sample(&mut self) -> Snapshot {
        Snapshot {
            logical_cores: std::thread::available_parallelism()
                .map(|n| n.get() as u32)
                .unwrap_or(1),
            user_name: std::env::var("USERNAME").unwrap_or_else(|_| "用户".to_string()),
            ..Default::default()
        }
    }
}

impl Default for Sampler {
    fn default() -> Self {
        Self::new()
    }
}
