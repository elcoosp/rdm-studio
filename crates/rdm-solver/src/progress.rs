//! Cooperative progress reporting and cancellation for long solvers
//! (M18.05). The traits are object-safe and poll-based: pushover,
//! modal, buckling and the static behavior-iteration loops check the
//! [`CancelToken`] between iterations and report through the
//! [`ProgressSink`], so the desktop shell can drive a `Channel`-based
//! progress bar and a `cancel` command (M18.10) while the wasm worker
//! keeps its existing poll protocols. Cancel latency is tested to
//! stay far below the 100 ms budget (see `progress_tests`).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

/// Progress sink of a long-running solve: `done`/`total` in solver-native
/// units (hinge events, eigenmodes, behavior-iteration passes).
pub trait ProgressSink: Send + Sync {
    /// Called between solver iterations; must be cheap (never blocks).
    fn on_progress(&self, done: u64, total: u64);
}

/// Cooperative cancellation token polled between solver iterations.
pub trait CancelToken: Send + Sync {
    /// True when the caller requested cancellation; the solver aborts
    /// with a `Cancelled` error at the next poll point.
    fn is_cancelled(&self) -> bool;
}

/// No-op sink used by the plain entry points (no reporting overhead).
#[derive(Debug, Default, Clone, Copy)]
pub struct NullProgress;

impl ProgressSink for NullProgress {
    fn on_progress(&self, _done: u64, _total: u64) {}
}

/// Never-cancelled token used by the plain entry points.
#[derive(Debug, Default, Clone, Copy)]
pub struct NoCancel;

impl CancelToken for NoCancel {
    fn is_cancelled(&self) -> bool {
        false
    }
}

/// Atomic-flag cancel token — the shared primitive between the UI thread
/// (sets the flag) and the solver (polls it).
#[derive(Debug, Default)]
pub struct AtomicCancel {
    flag: AtomicBool,
}

impl AtomicCancel {
    /// Creates a not-cancelled token.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// A token backed by a shared flag (the desktop shell keeps the
    /// `Arc` so a second window / command can flip it).
    #[must_use]
    pub fn shared() -> (Arc<AtomicBool>, SharedCancel) {
        let flag = Arc::new(AtomicBool::new(false));
        (
            Arc::clone(&flag),
            SharedCancel {
                flag,
                cancelled_at: std::sync::Mutex::new(None),
            },
        )
    }

    /// Requests cancellation.
    pub fn cancel(&self) {
        self.flag.store(true, Ordering::SeqCst);
    }

    /// Clears the cancellation request (reuse of the token).
    pub fn reset(&self) {
        self.flag.store(false, Ordering::SeqCst);
    }
}

impl CancelToken for AtomicCancel {
    fn is_cancelled(&self) -> bool {
        self.flag.load(Ordering::SeqCst)
    }
}

/// Cancel view over a shared flag that records WHEN the cancel was
/// observed (the latency tests read `elapsed_since_cancel`).
#[derive(Debug)]
pub struct SharedCancel {
    flag: Arc<AtomicBool>,
    cancelled_at: std::sync::Mutex<Option<Instant>>,
}

impl SharedCancel {
    /// Requests cancellation and returns immediately.
    pub fn cancel(&self) {
        *self
            .cancelled_at
            .lock()
            // R5-ratified: PoisonError recovery — a poisoned mutex still
            // yields its inner data; the std idiom preserves the cancel flag.
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(Instant::now());
        self.flag.store(true, Ordering::SeqCst);
    }

    /// Elapsed since [`SharedCancel::cancel`] (None when not cancelled).
    #[must_use]
    pub fn elapsed_since_cancel(&self) -> Option<Duration> {
        self.cancelled_at
            .lock()
            // R5-ratified: PoisonError recovery (see cancel() above).
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .map(|at| at.elapsed())
    }
}

impl CancelToken for SharedCancel {
    fn is_cancelled(&self) -> bool {
        self.flag.load(Ordering::SeqCst)
    }
}

/// Counting sink for tests and telemetry: records the last `(done, total)`
/// pair and the report count.
#[derive(Debug, Default)]
pub struct CountingSink {
    /// Number of progress reports observed.
    pub reports: AtomicU64,
    /// Last reported `done` value.
    pub last_done: AtomicU64,
    /// Last reported `total` value.
    pub last_total: AtomicU64,
}

impl ProgressSink for CountingSink {
    fn on_progress(&self, done: u64, total: u64) {
        self.reports.fetch_add(1, Ordering::SeqCst);
        self.last_done.store(done, Ordering::SeqCst);
        self.last_total.store(total, Ordering::SeqCst);
    }
}

/// Test helper: a sink that flips a [`SharedCancel`] after `after_reports`
/// progress reports — measures the poll-to-abort latency deterministically
/// (the cancel fires from INSIDE the progress callback, exactly like a
/// fast UI cancel between two polls).
pub struct CancelAfterReports {
    /// Shared token flipped once the threshold is reached.
    pub token: SharedCancel,
    after_reports: u64,
    seen: AtomicU64,
}

impl CancelAfterReports {
    /// Builds the helper around a freshly shared token.
    #[must_use]
    pub fn new(after_reports: u64) -> (Arc<AtomicBool>, Self) {
        let (flag, token) = AtomicCancel::shared();
        (
            flag,
            Self {
                token,
                after_reports,
                seen: AtomicU64::new(0),
            },
        )
    }
}

impl ProgressSink for CancelAfterReports {
    fn on_progress(&self, _done: u64, _total: u64) {
        if self.seen.fetch_add(1, Ordering::SeqCst) + 1 >= self.after_reports {
            self.token.cancel();
        }
    }
}
