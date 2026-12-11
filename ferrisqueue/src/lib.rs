//! FerrisQueue — a learning-oriented job scheduler & task execution engine.
//!
//! US-1: [`Job`] and its [`JobState`].
//! US-2: [`Queue`], a bounded FIFO queue of jobs, and [`QueueError`].
//! The tests below are the acceptance contracts for the completed user stories.

mod job;
mod queue;

pub use job::{Job, JobState};
pub use queue::{Queue, QueueError};
