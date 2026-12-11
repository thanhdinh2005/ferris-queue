//! FerrisQueue — a learning-oriented job scheduler & task execution engine.
//!
//! Slice 1: a self-contained `Job` value that owns its name and starts in
//! [`JobState::Pending`]. The tests below are the acceptance contract for
//! this slice.

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum JobState {
    Pending,
    Running,
    Done,
    Failed,
}

#[derive(Debug)]
pub struct Job {
    name: String,
    state: JobState,
}

impl Job {
    pub fn new(name: &str) -> Self {
        Job {
            name: String::from(name),
            state: JobState::Pending,
        }
    }

    pub fn name(&self) -> &str {
        self.name.as_str()
    }

    pub fn state(&self) -> JobState {
        self.state
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // ---------------------------------------------------------------------
    // Happy path
    // ---------------------------------------------------------------------

    #[test]
    fn new_job_starts_in_pending_state() {
        // Arrange
        let name = "send-welcome-email";

        // Act
        let job = Job::new(name);

        // Assert
        assert_eq!(job.state(), JobState::Pending);
    }

    #[test]
    fn new_job_exposes_the_name_it_was_created_with() {
        // Arrange
        let job = Job::new("send-welcome-email");

        // Act: the explicit `&str` annotation records that `name()` hands back a
        // borrow of the job's own name instead of cloning it into a fresh `String`.
        let name: &str = job.name();

        // Assert
        assert_eq!(name, "send-welcome-email");
    }

    // ---------------------------------------------------------------------
    // Edge cases
    // ---------------------------------------------------------------------

    #[test]
    fn job_name_preserves_unicode_text() {
        let name = "báo cáo đêm — 🦀 tác vụ #7";
        let job = Job::new(name);

        assert_eq!(job.name(), name);
    }

    #[test]
    fn job_name_is_kept_verbatim_without_trimming() {
        let name = "  nightly-report  ";
        let job = Job::new(name);

        assert_eq!(job.name(), name);
    }

    #[test]
    fn job_accepts_and_keeps_an_empty_name() {
        // Decision: an empty name is valid. It is stored verbatim and never
        // trimmed, and `Job::new` is infallible, so there is no error path to
        // assert here — reaching the assertions below is itself the proof that
        // `Job::new("")` did not panic or reject the input.
        let job = Job::new("");

        assert_eq!(job.name(), "");
        assert_eq!(job.state(), JobState::Pending);
    }

    #[test]
    fn a_job_outlives_the_string_it_was_built_from() {
        let job = {
            let owned_name = String::from("resize-image");
            Job::new(&owned_name)
        };

        assert_eq!(job.name(), "resize-image");
    }

    #[test]
    fn separately_created_jobs_keep_their_own_name_and_state() {
        let first = Job::new("send-email");
        let second = Job::new("resize-image");

        assert_eq!(first.name(), "send-email");
        assert_eq!(second.name(), "resize-image");
        assert_eq!(first.state(), JobState::Pending);
        assert_eq!(second.state(), JobState::Pending);
    }

    // ---------------------------------------------------------------------
    // Contract shape (protects requirements at compile time)
    // ---------------------------------------------------------------------

    #[test]
    fn job_state_exposes_exactly_the_four_required_variants() {
        // Compile-time half: this `match` names every variant and deliberately
        // has no wildcard arm, so adding, removing or renaming a variant fails
        // to compile (E0004 / E0599) instead of silently passing.
        fn is_named_exhaustively(state: JobState) {
            match state {
                JobState::Pending | JobState::Running | JobState::Done | JobState::Failed => {}
            }
        }
        const _: fn(JobState) = is_named_exhaustively;

        // Runtime half: the four variants must behave as four distinct states
        // through the enum's own `PartialEq`. This is what makes comparisons
        // such as `job.state() == JobState::Pending` trustworthy for the
        // transitions of later slices.
        let states = [
            JobState::Pending,
            JobState::Running,
            JobState::Done,
            JobState::Failed,
        ];

        for (index, state) in states.iter().enumerate() {
            for other in &states[index + 1..] {
                assert_ne!(
                    *state, *other,
                    "{state:?} and {other:?} must be distinct job states"
                );
            }
        }
    }
}
