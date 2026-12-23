//! FerrisQueue — a learning-oriented job scheduler & task execution engine.
//!
//! US-1: [`Job`] and its [`JobState`].
//! US-2: [`Queue`], a bounded FIFO queue of jobs, and [`QueueError`].
//! US-3: [`Queue::dequeue`] for FIFO job retrieval.
//! US-4: [`Job::start`], [`Job::complete`], [`Job::fail`] for state transitions, and [`TransitionError`].
//! US-5: [`Queue::claim_next`] and [`Queue::run_once`] for job execution, and [`RunError`].
//! The tests below are the acceptance contracts for the completed user stories.

mod job;
mod queue;

pub use job::{Job, JobState, TransitionError};
pub use queue::{Queue, QueueError, RunError};
