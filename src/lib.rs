//! Santa's Express Delivery Challenge.
//!
//! Cost model: a trip whose farthest house is index `i` costs
//! `3 + (i + 1)` minutes (3 min loading + round trip of `20 * (i + 1)` miles
//! at 1,200 mph = 20 miles/min). Total time is the sum over all trips.

pub mod balanced_beam;
pub mod beam;
pub mod beam_lns;
pub mod check;
pub mod crossover;
pub mod improve;
pub mod parse;
pub mod repack;
pub mod solve;
pub mod straddle_lns;

/// A plan: one inner vec of house indexes per trip.
pub type Plan = Vec<Vec<usize>>;

pub const CAPACITY: u32 = 100;
pub const LOAD_MINUTES: u64 = 3;
