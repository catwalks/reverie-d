//! Deterministic, offline decision model. Only the runner knows the fixtures and labels.
#![forbid(unsafe_code)]

pub mod delivery;
mod evidence;
mod gate;
mod model;
pub mod projection;
pub mod recovery;
mod scenarios;
mod simulation;
pub mod sparks;

pub use evidence::{Channel, State};
pub use gate::{Candidate, Decision, FeedbackStatus, Outcome, Reason};
pub use model::{DAY, Model, PARAMETERS, Parameters};
pub use simulation::{Metrics, Run, SCENARIOS, run};

#[cfg(test)]
mod tests;
