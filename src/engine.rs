//! The clicking loop. Runs on a worker thread, keeps its own precise clock and
//! reports state through atomics so the UI can poll it without locking.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crate::native::{self, MouseButtonKind};

#[derive(Clone, Copy, Debug)]
pub struct ClickConfig {
    pub interval_ms: u64,
    pub button: MouseButtonKind,
    pub double_click: bool,
    pub repeat_forever: bool,
    pub repeat_count: u32,
    pub fixed_position: bool,
    pub x: i32,
    pub y: i32,
}

#[derive(Default)]
pub struct Engine {
    running: Arc<AtomicBool>,
    clicks: Arc<AtomicU32>,
    /// Bumped on every start, so a thread can tell whether its run was replaced.
    runs: Arc<AtomicU64>,
    /// Stop request for the current run only.
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Engine {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }

    /// Clicks made in the current run, or in the last one once it has ended.
    pub fn clicks(&self) -> u32 {
        self.clicks.load(Ordering::SeqCst)
    }

    pub fn start(&mut self, settings: ClickConfig) {
        if self.is_running() {
            return;
        }

        let running = Arc::clone(&self.running);
        let clicks = Arc::clone(&self.clicks);
        let runs = Arc::clone(&self.runs);
        let run = runs.fetch_add(1, Ordering::SeqCst) + 1;

        // A fresh flag per run: a thread left over from the previous run is
        // still asleep inside its interval and watches this flag, not the
        // shared `running` state, so the next start cannot revive it.
        let stop = Arc::new(AtomicBool::new(false));
        self.stop = Arc::clone(&stop);

        running.store(true, Ordering::SeqCst);
        clicks.store(0, Ordering::SeqCst);

        self.thread = std::thread::Builder::new()
            .name("auto-clicker".into())
            .spawn(move || {
                let interval = settings.interval_ms.max(1);
                let period = Duration::from_millis(interval);
                let mut next = Instant::now();
                let mut count: u32 = 0;
                let limit = settings.repeat_count.max(1);

                while !stop.load(Ordering::SeqCst) {
                    if settings.fixed_position {
                        native::set_cursor_pos(settings.x, settings.y);
                    }

                    native::click(settings.button, settings.double_click);
                    count = count.wrapping_add(1);
                    clicks.store(count, Ordering::SeqCst);

                    if !settings.repeat_forever && count >= limit {
                        break;
                    }

                    next += period;
                    let now = Instant::now();
                    if next < now {
                        // Never catch up: after a stall a burst of clicks would
                        // be much worse than a slightly longer interval.
                        next = now;
                    }

                    while !stop.load(Ordering::SeqCst) {
                        let now = Instant::now();
                        if next <= now {
                            break;
                        }
                        let left = next - now;
                        if left > Duration::from_millis(2) {
                            std::thread::sleep(left - Duration::from_millis(1));
                        } else {
                            std::hint::spin_loop();
                        }
                    }
                }

                // Only the newest run reports back: a thread that finishes
                // late must not clear the state of the run that replaced it.
                if runs.load(Ordering::SeqCst) == run {
                    running.store(false, Ordering::SeqCst);
                }
            })
            .ok();
    }

    pub fn stop(&mut self) {
        self.running.store(false, Ordering::SeqCst);
        self.stop.store(true, Ordering::SeqCst);
    }
}
