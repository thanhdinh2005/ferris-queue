#[derive(Debug, Clone, Copy, PartialEq)]
pub enum JobState {
    Pending,
    Running,
    Done,
    Failed,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TransitionError {
    InvalidTransition { from: JobState, to: JobState },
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

    pub fn start(&mut self) -> Result<(), TransitionError> {
        match self.state {
            JobState::Pending => {
                self.state = JobState::Running;
                Ok(())
            }
            JobState::Running => Err(TransitionError::InvalidTransition {
                from: self.state,
                to: JobState::Running,
            }),
            JobState::Done => Err(TransitionError::InvalidTransition {
                from: self.state,
                to: JobState::Running,
            }),
            JobState::Failed => Err(TransitionError::InvalidTransition {
                from: self.state,
                to: JobState::Running,
            }),
        }
    }
    pub fn complete(&mut self) -> Result<(), TransitionError> {
        match self.state {
            JobState::Running => {
                self.state = JobState::Done;
                Ok(())
            }
            JobState::Pending => Err(TransitionError::InvalidTransition {
                from: self.state,
                to: JobState::Done,
            }),
            JobState::Done => Err(TransitionError::InvalidTransition {
                from: self.state,
                to: JobState::Done,
            }),
            JobState::Failed => Err(TransitionError::InvalidTransition {
                from: self.state,
                to: JobState::Done,
            }),
        }
    }
    pub fn fail(&mut self) -> Result<(), TransitionError> {
        match self.state {
            JobState::Running => {
                self.state = JobState::Failed;
                Ok(())
            }
            JobState::Pending => Err(TransitionError::InvalidTransition {
                from: self.state,
                to: JobState::Failed,
            }),
            JobState::Done => Err(TransitionError::InvalidTransition {
                from: self.state,
                to: JobState::Failed,
            }),
            JobState::Failed => Err(TransitionError::InvalidTransition {
                from: self.state,
                to: JobState::Failed,
            }),
        }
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

#[cfg(test)]
mod transition_tests {
    use super::*;
    use crate::job::JobState;

    // ---------------------------------------------------------------------
    // Scope note: what a US-4 test can and cannot observe
    // ---------------------------------------------------------------------
    //
    // A transition is observable through exactly two channels: `state()` for
    // the new lifecycle stage and `name()` for "the same job was mutated, not
    // replaced". There is no `id` on `Job` (QG-1) and none is asserted here.
    //
    // Two consequences shape the tests below:
    //   * A rejected transition is a *state* claim, not just an error claim:
    //     `Err(..)` alone would still pass an implementation that corrupted the
    //     state before giving up, so every failure test re-reads `state()`.
    //   * `TransitionError::InvalidTransition { from, to }` is compared with
    //     `assert_eq!` on purpose (D15). The payload has to name both endpoints,
    //     otherwise a caller logging the failure cannot tell a re-`start()` on a
    //     running job from a `start()` on a terminal one.

    // ---------------------------------------------------------------------
    // Helpers
    // ---------------------------------------------------------------------

    /// The three lifecycle actions, named so the transition table can be
    /// written as data instead of three copies of the same loop.
    #[derive(Debug, Clone, Copy)]
    enum Transition {
        Start,
        Complete,
        Fail,
    }

    impl Transition {
        const ALL: [Transition; 3] = [Transition::Start, Transition::Complete, Transition::Fail];

        /// The state the action moves the job *to* when the diagram allows it.
        fn target(self) -> JobState {
            match self {
                Transition::Start => JobState::Running,
                Transition::Complete => JobState::Done,
                Transition::Fail => JobState::Failed,
            }
        }

        fn apply(self, job: &mut Job) -> Result<(), TransitionError> {
            match self {
                Transition::Start => job.start(),
                Transition::Complete => job.complete(),
                Transition::Fail => job.fail(),
            }
        }
    }

    /// Build a job that sits in `state`, using only the public API, so the
    /// fixture cannot paper over a broken transition.
    fn job_in_state(state: JobState) -> Job {
        let mut job = Job::new("fixture");
        match state {
            JobState::Pending => {}
            JobState::Running => {
                Transition::Start
                    .apply(&mut job)
                    .expect("Pending -> Running");
            }
            JobState::Done => {
                Transition::Start
                    .apply(&mut job)
                    .expect("Pending -> Running");
                Transition::Complete
                    .apply(&mut job)
                    .expect("Running -> Done");
            }
            JobState::Failed => {
                Transition::Start
                    .apply(&mut job)
                    .expect("Pending -> Running");
                Transition::Fail.apply(&mut job).expect("Running -> Failed");
            }
        }
        assert_eq!(job.state(), state, "fixture failed to reach {state:?}");
        job
    }

    // ---------------------------------------------------------------------
    // AC1 — start() moves a fresh job from Pending to Running
    // ---------------------------------------------------------------------

    #[test]
    fn start_from_pending_succeeds_and_moves_to_running() {
        // Arrange
        let mut job = Job::new("send-welcome-email");
        assert_eq!(
            job.state(),
            JobState::Pending,
            "precondition: a new job is Pending"
        );

        // Act
        let result = job.start();

        // Assert
        assert_eq!(result, Ok(()));
        assert_eq!(job.state(), JobState::Running);
    }

    // ---------------------------------------------------------------------
    // AC2 — complete() moves a Running job to Done
    // ---------------------------------------------------------------------

    #[test]
    fn complete_from_running_succeeds_and_moves_to_done() {
        // Arrange
        let mut job = Job::new("send-welcome-email");
        job.start()
            .expect("precondition: Pending -> Running is allowed");

        // Act
        let result = job.complete();

        // Assert
        assert_eq!(result, Ok(()));
        assert_eq!(job.state(), JobState::Done);
    }

    // ---------------------------------------------------------------------
    // AC3 — fail() moves a Running job to Failed
    // ---------------------------------------------------------------------

    #[test]
    fn fail_from_running_succeeds_and_moves_to_failed() {
        // Arrange
        let mut job = Job::new("send-welcome-email");
        job.start()
            .expect("precondition: Pending -> Running is allowed");

        // Act
        let result = job.fail();

        // Assert
        assert_eq!(result, Ok(()));
        assert_eq!(job.state(), JobState::Failed);
    }

    // ---------------------------------------------------------------------
    // AC4 — Pending cannot jump straight to a terminal state
    // ---------------------------------------------------------------------

    #[test]
    fn complete_from_pending_is_rejected_instead_of_skipping_running() {
        // Arrange: a job that has never run.
        let mut job = Job::new("send-welcome-email");

        // Act
        let result = job.complete();

        // Assert: rejected, and the state is untouched.
        assert_eq!(
            result,
            Err(TransitionError::InvalidTransition {
                from: JobState::Pending,
                to: JobState::Done,
            })
        );
        assert_eq!(
            job.state(),
            JobState::Pending,
            "a rejected transition must not mutate the job"
        );
    }

    #[test]
    fn fail_from_pending_is_rejected_instead_of_skipping_running() {
        // Arrange: a job that has never run.
        let mut job = Job::new("send-welcome-email");

        // Act
        let result = job.fail();

        // Assert: rejected, and the state is untouched.
        assert_eq!(
            result,
            Err(TransitionError::InvalidTransition {
                from: JobState::Pending,
                to: JobState::Failed,
            })
        );
        assert_eq!(
            job.state(),
            JobState::Pending,
            "a rejected transition must not mutate the job"
        );
    }

    // ---------------------------------------------------------------------
    // AC5 — Done is terminal
    // ---------------------------------------------------------------------

    #[test]
    fn a_done_job_rejects_every_transition() {
        // Arrange
        let mut job = Job::new("nightly-report");
        job.start().expect("precondition: Pending -> Running");
        job.complete().expect("precondition: Running -> Done");
        assert_eq!(job.state(), JobState::Done, "precondition: job is Done");

        // Act / Assert: no transition leaves a terminal state.
        assert_eq!(
            job.start(),
            Err(TransitionError::InvalidTransition {
                from: JobState::Done,
                to: JobState::Running,
            })
        );
        assert_eq!(job.state(), JobState::Done, "Done cannot be re-entered");

        assert_eq!(
            job.complete(),
            Err(TransitionError::InvalidTransition {
                from: JobState::Done,
                to: JobState::Done,
            })
        );
        assert_eq!(
            job.state(),
            JobState::Done,
            "Done cannot be completed twice"
        );

        assert_eq!(
            job.fail(),
            Err(TransitionError::InvalidTransition {
                from: JobState::Done,
                to: JobState::Failed,
            })
        );
        assert_eq!(
            job.state(),
            JobState::Done,
            "a finished job cannot be marked as failed afterwards"
        );
    }

    // ---------------------------------------------------------------------
    // AC6 — Failed is terminal
    // ---------------------------------------------------------------------

    #[test]
    fn a_failed_job_rejects_every_transition() {
        // Arrange
        let mut job = Job::new("nightly-report");
        job.start().expect("precondition: Pending -> Running");
        job.fail().expect("precondition: Running -> Failed");
        assert_eq!(job.state(), JobState::Failed, "precondition: job is Failed");

        // Act / Assert: a failure cannot be retried, rescued or overwritten.
        assert_eq!(
            job.start(),
            Err(TransitionError::InvalidTransition {
                from: JobState::Failed,
                to: JobState::Running,
            })
        );
        assert_eq!(
            job.state(),
            JobState::Failed,
            "Failed cannot be restarted in this slice (no retry policy)"
        );

        assert_eq!(
            job.complete(),
            Err(TransitionError::InvalidTransition {
                from: JobState::Failed,
                to: JobState::Done,
            })
        );
        assert_eq!(
            job.state(),
            JobState::Failed,
            "a failed job cannot be reported as done"
        );

        assert_eq!(
            job.fail(),
            Err(TransitionError::InvalidTransition {
                from: JobState::Failed,
                to: JobState::Failed,
            })
        );
        assert_eq!(job.state(), JobState::Failed, "failing twice is rejected");
    }

    // ---------------------------------------------------------------------
    // AC7 — a Running job cannot be started again
    // ---------------------------------------------------------------------

    #[test]
    fn start_from_running_is_rejected() {
        // Arrange
        let mut job = Job::new("nightly-report");
        job.start()
            .expect("precondition: the first start is allowed");

        // Act
        let result = job.start();

        // Assert: `from` and `to` are both Running here — the requested target
        // equals the current state, and it is still an invalid transition.
        assert_eq!(
            result,
            Err(TransitionError::InvalidTransition {
                from: JobState::Running,
                to: JobState::Running,
            }),
            "restarting an already running job must be refused"
        );
        assert_eq!(job.state(), JobState::Running);
    }

    // ---------------------------------------------------------------------
    // AC8 / AC9 — the two full lifecycles
    // ---------------------------------------------------------------------

    #[test]
    fn start_then_fail_reaches_failed() {
        // Arrange
        let mut job = Job::new("resize-image");

        // Act
        let started = job.start();
        let failed = job.fail();

        // Assert
        assert_eq!(started, Ok(()));
        assert_eq!(failed, Ok(()));
        assert_eq!(job.state(), JobState::Failed);
    }

    #[test]
    fn start_then_complete_reaches_done() {
        // Arrange
        let mut job = Job::new("resize-image");

        // Act
        let started = job.start();
        let completed = job.complete();

        // Assert
        assert_eq!(started, Ok(()));
        assert_eq!(completed, Ok(()));
        assert_eq!(job.state(), JobState::Done);
    }

    // ---------------------------------------------------------------------
    // AC10 — a transition rewrites the state and nothing else
    // ---------------------------------------------------------------------

    #[test]
    fn every_successful_transition_keeps_the_job_name() {
        // Arrange: a non-ASCII name, so accidental re-creation or truncation of
        // the `String` would be visible.
        let name = "báo cáo đêm — 🦀 tác vụ #7";

        let mut to_done = Job::new(name);
        assert_eq!(to_done.name(), name, "precondition: name as constructed");

        // Act / Assert: the Done path.
        to_done.start().expect("Pending -> Running");
        assert_eq!(to_done.name(), name, "start() must not touch the name");
        assert_eq!(to_done.state(), JobState::Running);

        to_done.complete().expect("Running -> Done");
        assert_eq!(to_done.name(), name, "complete() must not touch the name");
        assert_eq!(to_done.state(), JobState::Done);

        // Act / Assert: the Failed path, on an independently created job.
        let mut to_failed = Job::new(name);
        to_failed.start().expect("Pending -> Running");
        to_failed.fail().expect("Running -> Failed");
        assert_eq!(to_failed.name(), name, "fail() must not touch the name");
        assert_eq!(to_failed.state(), JobState::Failed);
    }

    // ---------------------------------------------------------------------
    // State-machine invariant — the whole transition table
    // ---------------------------------------------------------------------

    #[test]
    fn the_transition_table_matches_the_state_diagram() {
        // The per-AC tests above walk the diagram by hand. This one encodes the
        // diagram itself: 4 states x 3 actions = 12 cells, each asserted for
        // both the `Result` and the resulting `state()`. An implementation that
        // special-cases only the cells mentioned in the AC rows still fails here.
        const STATES: [JobState; 4] = [
            JobState::Pending,
            JobState::Running,
            JobState::Done,
            JobState::Failed,
        ];

        for from in STATES {
            for transition in Transition::ALL {
                // Arrange
                let to = transition.target();
                let allowed = matches!(
                    (from, transition),
                    (JobState::Pending, Transition::Start)
                        | (JobState::Running, Transition::Complete)
                        | (JobState::Running, Transition::Fail)
                );
                let mut job = job_in_state(from);

                // Act
                let result = transition.apply(&mut job);

                // Assert
                if allowed {
                    assert_eq!(
                        result,
                        Ok(()),
                        "{transition:?} from {from:?} is on the diagram and must succeed"
                    );
                    assert_eq!(job.state(), to);
                } else {
                    assert_eq!(
                        result,
                        Err(TransitionError::InvalidTransition { from, to }),
                        "{transition:?} from {from:?} is not on the diagram and must be refused"
                    );
                    assert_eq!(
                        job.state(),
                        from,
                        "the refused {transition:?} must leave the job {from:?}"
                    );
                }
            }
        }
    }

    // ---------------------------------------------------------------------
    // Edge case — a refused transition does not poison the job
    // ---------------------------------------------------------------------

    #[test]
    fn a_refused_transition_leaves_the_job_ready_for_a_valid_one() {
        // Arrange
        let mut job = Job::new("send-welcome-email");

        // Act / Assert: the wrong action first.
        assert!(
            job.complete().is_err(),
            "Pending cannot complete before it runs"
        );
        assert_eq!(job.state(), JobState::Pending);

        // Act / Assert: the right action still works afterwards.
        job.start()
            .expect("an earlier refusal must not make the job unusable");
        assert_eq!(job.state(), JobState::Running);

        job.complete().expect("the normal path still works");
        assert_eq!(job.state(), JobState::Done);
    }

    // ---------------------------------------------------------------------
    // Contract shape (protects the published signature and the error payload)
    // ---------------------------------------------------------------------

    #[test]
    fn the_transition_methods_borrow_mutably_and_return_the_documented_result() {
        // Compile-time: each method must be reachable as a plain function that
        // takes `&mut Job` and returns `Result<(), TransitionError>`. Receiving
        // `self` (move), `&self` (no mutation possible) or a different error
        // type breaks these `const` items instead of silently changing the API.
        const START: fn(&mut Job) -> Result<(), TransitionError> = Job::start;
        const COMPLETE: fn(&mut Job) -> Result<(), TransitionError> = Job::complete;
        const FAIL: fn(&mut Job) -> Result<(), TransitionError> = Job::fail;

        // Runtime: the caller keeps ownership across every transition, which is
        // what lets a later slice hold the job between steps.
        let mut job = Job::new("send-welcome-email");
        START(&mut job).expect("Pending -> Running");
        COMPLETE(&mut job).expect("Running -> Done");

        assert_eq!(
            job.name(),
            "send-welcome-email",
            "the job was borrowed, not moved"
        );
        assert_eq!(job.state(), JobState::Done);
        assert!(FAIL(&mut job).is_err(), "Done is terminal");
    }

    #[test]
    fn the_transition_error_carries_both_endpoints_and_compares_by_value() {
        // D15: the payload names the transition that was refused, so a caller
        // can log it without re-deriving the endpoints itself.
        let refused_start_on_done = TransitionError::InvalidTransition {
            from: JobState::Done,
            to: JobState::Running,
        };

        // `Clone`: the error stays usable after it has been inspected once.
        let cloned = refused_start_on_done.clone();
        assert_eq!(cloned, refused_start_on_done);

        // `PartialEq`: equality is decided by the payload, not by the variant.
        assert_ne!(
            refused_start_on_done,
            TransitionError::InvalidTransition {
                from: JobState::Pending,
                to: JobState::Running,
            },
            "errors with different `from` endpoints must not compare equal"
        );
        assert_ne!(
            refused_start_on_done,
            TransitionError::InvalidTransition {
                from: JobState::Done,
                to: JobState::Failed,
            },
            "errors with different `to` endpoints must not compare equal"
        );

        // `Debug`: the two endpoints are visible in the rendering, which is what
        // makes a failing assertion above readable.
        assert_ne!(
            format!("{refused_start_on_done:?}"),
            format!(
                "{:?}",
                TransitionError::InvalidTransition {
                    from: JobState::Done,
                    to: JobState::Failed,
                }
            ),
            "Debug must render the `from`/`to` payload"
        );
    }
}
