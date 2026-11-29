//! M16.07 — Idealised force pulses for blast, impact and harmonic loading.
//!
//! Every variant evaluates the instantaneous force `p(t)` in N through
//! [`ForcePulse::value`]; the sampled series `p(t_i)` feeds
//! [`crate::newmark::solve_forces`].

use serde::{Deserialize, Serialize};

/// Idealised force-time histories.
///
/// All amplitudes are in N and all times in seconds. Every pulse returns
/// `0.0` before its start time; finite pulses return `0.0` after they end.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub enum ForcePulse {
    /// Triangular blast pulse: linear rise from 0 at `t_start` to `peak` at
    /// `t_start + t_rise`, then linear decay to 0 at
    /// `t_start + t_total` (requires `t_rise ≤ t_total`).
    TriangularBlast {
        /// Peak force in N.
        peak: f64,
        /// Rise time in s.
        t_rise: f64,
        /// Total pulse duration in s (including the rise).
        t_total: f64,
        /// Start time in s.
        t_start: f64,
    },
    /// Rectangular pulse of constant `amplitude` on `[t_start, t_end)`.
    Rectangular {
        /// Force magnitude in N.
        amplitude: f64,
        /// Start time in s.
        t_start: f64,
        /// End time in s (exclusive bound of the plateau).
        t_end: f64,
    },
    /// Half-sine pulse: `amplitude·sin(π·(t − t_start)/duration)` for
    /// `t_start ≤ t ≤ t_start + duration`, 0 otherwise.
    HalfSine {
        /// Peak force in N (reached at mid-pulse).
        amplitude: f64,
        /// Start time in s.
        t_start: f64,
        /// Pulse duration in s.
        duration: f64,
    },
    /// Sustained harmonic load `amplitude·sin(omega·(t − t_start))` for
    /// `t ≥ t_start` (zero before).
    Harmonic {
        /// Force amplitude in N.
        amplitude: f64,
        /// Circular frequency in rad/s.
        omega: f64,
        /// Start time in s.
        t_start: f64,
    },
    /// Step load: constant `value` from `t_start` onwards.
    Constant {
        /// Force magnitude in N.
        value: f64,
        /// Start time in s.
        t_start: f64,
    },
}

impl ForcePulse {
    /// Instantaneous force at time `t` in N.
    #[must_use]
    pub fn value(&self, t: f64) -> f64 {
        match *self {
            Self::TriangularBlast {
                peak,
                t_rise,
                t_total,
                t_start,
            } => {
                let tau = t - t_start;
                if tau < 0.0 || tau > t_total {
                    return 0.0;
                }
                if tau <= t_rise {
                    if t_rise > 0.0 {
                        peak * tau / t_rise
                    } else {
                        peak
                    }
                } else if t_total > t_rise {
                    peak * (t_total - tau) / (t_total - t_rise)
                } else {
                    // Degenerate `t_rise == t_total`: the pulse is a spike.
                    0.0
                }
            }
            Self::Rectangular {
                amplitude,
                t_start,
                t_end,
            } => {
                if t >= t_start && t < t_end {
                    amplitude
                } else {
                    0.0
                }
            }
            Self::HalfSine {
                amplitude,
                t_start,
                duration,
            } => {
                if duration > 0.0 && t >= t_start && t <= t_start + duration {
                    amplitude * (std::f64::consts::PI * (t - t_start) / duration).sin()
                } else {
                    0.0
                }
            }
            Self::Harmonic {
                amplitude,
                omega,
                t_start,
            } => {
                if t >= t_start {
                    amplitude * (omega * (t - t_start)).sin()
                } else {
                    0.0
                }
            }
            Self::Constant { value, t_start } => {
                if t >= t_start {
                    value
                } else {
                    0.0
                }
            }
        }
    }
}
