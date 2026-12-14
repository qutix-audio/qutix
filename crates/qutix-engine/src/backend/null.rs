// SPDX-License-Identifier: GPL-3.0-or-later

//! The null backend: runs a chain on silence at real-time pace, without an
//! audio interface. It behaves like a device for everything except the sound,
//! so the core and its API can be tested on any machine.

use super::StreamStats;
use crate::Chain;
use crate::chain::MAX_CHANNELS;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// A chain running on the null backend.
pub struct NullStream {
    stop: Arc<AtomicBool>,
    stats: Arc<StreamStats>,
    thread: Option<JoinHandle<Chain>>,
}

/// Starts processing `chain` in blocks of its `max_block_size`, one block per
/// block-length of real time.
pub fn start(mut chain: Chain) -> NullStream {
    let stop = Arc::new(AtomicBool::new(false));
    let stats = Arc::new(StreamStats::default());
    let thread = {
        let stop = stop.clone();
        let stats = stats.clone();
        std::thread::spawn(move || {
            let config = *chain.config();
            let frames = config.max_block_size;
            let period = Duration::from_secs_f64(frames as f64 / f64::from(config.sample_rate));
            let silence = vec![0.0f32; frames];
            let mut output = vec![0.0f32; frames * config.channels];
            let inputs: [&[f32]; MAX_CHANNELS] = [&silence[..]; MAX_CHANNELS];
            let mut next = Instant::now();

            while !stop.load(Ordering::Relaxed) {
                let mut outputs: [&mut [f32]; MAX_CHANNELS] = Default::default();
                for (slot, chunk) in outputs.iter_mut().zip(output.chunks_mut(frames)) {
                    *slot = chunk;
                }
                let channels = config.channels;
                chain.process(&inputs[..channels], &mut outputs[..channels], frames);
                stats.add_block();
                next += period;
                let now = Instant::now();
                if next > now {
                    std::thread::sleep(next - now);
                } else {
                    stats.add_underrun();
                    next = now;
                }
            }
            chain
        })
    };
    NullStream {
        stop,
        stats,
        thread: Some(thread),
    }
}

impl NullStream {
    /// Counters of the running stream.
    pub fn stats(&self) -> &StreamStats {
        &self.stats
    }

    /// Stops the stream and gives the chain back.
    pub fn stop(mut self) -> Chain {
        self.stop.store(true, Ordering::Relaxed);
        self.thread
            .take()
            .and_then(|t| t.join().ok())
            .expect("the null backend thread panicked")
    }
}

impl Drop for NullStream {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use qutix_core::AudioConfig;

    #[test]
    fn processes_blocks_at_real_time_pace() {
        let chain = Chain::new(AudioConfig {
            sample_rate: 48_000,
            max_block_size: 480,
            channels: 1,
        });
        let stream = start(chain);
        std::thread::sleep(Duration::from_millis(200));
        let blocks = stream.stats().blocks();
        let chain = stream.stop();
        // 10 ms blocks over 200 ms: about 20, with room for slow CI machines.
        assert!((5..=40).contains(&blocks), "{blocks} blocks");
        assert!(chain.is_empty());
    }
}
