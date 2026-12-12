//! The ink ruler's memory: when the last clicks happened and in which ink.
//! Marks older than the visible window are dropped when the ruler is read.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use crate::theme::Ink;

#[derive(Clone, Copy, Debug)]
pub struct Mark {
    pub at: Instant,
    pub ink: Ink,
    /// A click leaves a tall tick; a movement only a short one.
    pub tall: bool,
}

#[derive(Default)]
pub struct Ruler {
    marks: VecDeque<Mark>,
    /// Click count read from the engine on the previous pass.
    seen_clicks: u32,
}

impl Ruler {
    pub fn clear(&mut self) {
        self.marks.clear();
    }

    pub fn push(&mut self, mark: Mark) {
        self.marks.push_back(mark);
        if self.marks.len() > 4096 {
            self.marks.pop_front();
        }
    }

    /// Turns the engine's click counter into evenly spaced ticks. The engine
    /// only reports how many clicks happened, so the ticks are spread over the
    /// time since the previous pass at the run's interval.
    pub fn feed_clicks(&mut self, now: Instant, clicks: u32, period: Duration) {
        // A new run resets the counter to zero.
        if clicks < self.seen_clicks {
            self.seen_clicks = 0;
        }
        let delta = clicks - self.seen_clicks;
        self.seen_clicks = clicks;
        for i in 0..delta.min(600) {
            let ago = period.saturating_mul(delta.min(600) - 1 - i);
            self.push(Mark {
                at: now.checked_sub(ago).unwrap_or(now),
                ink: Ink::Live,
                tall: true,
            });
        }
    }

    /// Forgets the counter, so a run that starts from zero is read correctly.
    pub fn reset_clicks(&mut self) {
        self.seen_clicks = 0;
    }

    /// Marks inside the last `window`, as positions from 0 (oldest) to 1 (now).
    pub fn recent(&mut self, now: Instant, window: Duration) -> Vec<(f32, Mark)> {
        while let Some(first) = self.marks.front() {
            if now.saturating_duration_since(first.at) > window {
                self.marks.pop_front();
            } else {
                break;
            }
        }
        let window = window.as_secs_f64().max(0.001);
        self.marks
            .iter()
            .map(|mark| {
                let age = now.saturating_duration_since(mark.at).as_secs_f64();
                ((1.0 - age / window) as f32, *mark)
            })
            .collect()
    }
}
