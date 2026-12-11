//! FerrisQueue — a learning-oriented job scheduler & task execution engine.
//!
//! US-1: [`Job`] and its [`JobState`].
//! US-2: [`Queue`], a bounded FIFO queue of jobs, and [`QueueError`].
//! The tests below are the acceptance contracts for the completed user stories.

use std::collections::VecDeque;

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

#[derive(Debug)]
pub struct Queue {
    jobs: VecDeque<Job>,
    capacity: usize,
}

#[derive(Debug)]
pub enum QueueError {
    Full { rejected: Job },
}

impl Queue {
    pub fn new(capacity: usize) -> Self {
        Queue {
            jobs: VecDeque::new(),
            capacity,
        }
    }
    pub fn capacity(&self) -> usize {
        self.capacity
    }
    pub fn len(&self) -> usize {
        self.jobs.len()
    }
    pub fn is_empty(&self) -> bool {
        self.jobs.is_empty()
    }
    pub fn enqueue(&mut self, job: Job) -> Result<(), QueueError> {
        if self.len() >= self.capacity() {
            Err(QueueError::Full { rejected: job })
        } else {
            self.jobs.push_back(job);
            Ok(())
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
mod queue_tests {
    use super::*;

    // ---------------------------------------------------------------------
    // Scope note: what a US-2 test can and cannot observe
    // ---------------------------------------------------------------------
    //
    // At this slice a queue exposes `new`, `capacity`, `len`, `is_empty` and
    // `enqueue` only. There is no `dequeue`, `peek` or `iter`, so a test can
    // observe *how many* jobs the queue holds but never *which* jobs. No test
    // below pretends otherwise, and no accessor was added to make observation
    // easier.
    //
    // The one channel that carries a job back out is `QueueError::Full`, and
    // even there only `name()` and `state()` are readable. `Job` exposes no
    // `id`, and the caller has already moved its value into `enqueue`, so the
    // *instance identity* of the returned job is unobservable (`ptr::eq` is
    // ruled out for the same reason). AC7 therefore verifies "the job comes
    // back carrying the same name and state it went in with", not "it is the
    // same allocation". Closing that gap needs an `id` on `Job` (QG-1/D1).

    // ---------------------------------------------------------------------
    // AC1 — a fresh queue starts empty and reports its declared capacity
    // ---------------------------------------------------------------------

    #[test]
    fn new_queue_is_empty_and_reports_the_declared_capacity() {
        // Arrange / Act
        let queue = Queue::new(3);

        // Assert
        assert_eq!(queue.capacity(), 3);
        assert_eq!(queue.len(), 0);
        assert!(queue.is_empty());
    }

    #[test]
    fn capacity_is_reported_verbatim_for_every_declared_value() {
        // `capacity()` is a plain report of the constructor argument, not a
        // measurement of the current load: it must not drift with usage.
        for capacity in [0usize, 1, 3, 1_000] {
            let queue = Queue::new(capacity);

            assert_eq!(
                queue.capacity(),
                capacity,
                "capacity() must report the value passed to new()"
            );
            assert_eq!(
                queue.len(),
                0,
                "capacity {capacity}: a new queue must start with no jobs"
            );
        }
    }

    // ---------------------------------------------------------------------
    // AC2 — enqueue into a queue with spare capacity is accepted
    // ---------------------------------------------------------------------

    #[test]
    fn enqueue_with_spare_capacity_succeeds_and_grows_len_by_one() {
        // Arrange
        let mut queue = Queue::new(3);
        assert_eq!(queue.len(), 0, "precondition: the queue starts empty");

        // Act
        queue
            .enqueue(Job::new("send-welcome-email"))
            .expect("a queue with spare capacity must accept the job");

        // Assert: exactly one job was added, and the queue is no longer empty.
        assert_eq!(queue.len(), 1);
        assert!(!queue.is_empty());
        assert_eq!(
            queue.capacity(),
            3,
            "accepting a job must not alter capacity"
        );
    }

    #[test]
    fn every_successful_enqueue_grows_len_by_exactly_one() {
        // Arrange: a queue that can hold exactly three jobs.
        let mut queue = Queue::new(3);

        // Act + Assert: each accepted job adds one, no more and no less.
        for expected_len in 1..=3 {
            queue
                .enqueue(Job::new("nightly-report"))
                .expect("this enqueue must still find a free slot");
            assert_eq!(
                queue.len(),
                expected_len,
                "each successful enqueue must grow len by exactly one"
            );
        }

        assert_eq!(queue.capacity(), 3);
        assert!(!queue.is_empty());
    }

    // ---------------------------------------------------------------------
    // AC3 — enqueue into a full queue is rejected without partial success
    // ---------------------------------------------------------------------

    #[test]
    fn enqueue_into_a_full_queue_is_rejected_without_changing_len() {
        // Arrange: fill a capacity-2 queue to the brim.
        let mut queue = Queue::new(2);
        queue
            .enqueue(Job::new("first"))
            .expect("the first job fits");
        queue
            .enqueue(Job::new("second"))
            .expect("the second job fits");
        assert_eq!(queue.len(), 2, "precondition: the queue must be full");

        // Act
        let result = queue.enqueue(Job::new("third"));

        // Assert: rejected, and the rejection left no trace on the queue.
        assert!(
            matches!(&result, Err(QueueError::Full { .. })),
            "a full queue must reject the job, got {result:?}"
        );
        assert_eq!(
            queue.len(),
            2,
            "a rejected enqueue must not change len (no partial success)"
        );
    }

    // ---------------------------------------------------------------------
    // AC4 — capacity 0 is legal and rejects every enqueue
    // ---------------------------------------------------------------------

    #[test]
    fn zero_capacity_queue_rejects_every_enqueue_and_stays_empty() {
        // Arrange
        let mut queue = Queue::new(0);
        assert_eq!(queue.capacity(), 0);

        // Act + Assert: every attempt is refused, and nothing accumulates.
        // Repeating the attempt is what separates "rejects cleanly" from
        // "rejects once and then rotates to garbage state".
        for attempt in 1..=3 {
            let result = queue.enqueue(Job::new("nowhere-to-go"));

            assert!(
                matches!(&result, Err(QueueError::Full { .. })),
                "attempt {attempt}: a capacity-0 queue must reject every job, got {result:?}"
            );
            assert_eq!(
                queue.len(),
                0,
                "attempt {attempt}: a rejected enqueue must not change len"
            );
            assert!(
                queue.is_empty(),
                "attempt {attempt}: a capacity-0 queue must stay empty"
            );
        }
    }

    // ---------------------------------------------------------------------
    // AC5 — capacity 1: the boundary between "fits" and "full"
    // ---------------------------------------------------------------------

    #[test]
    fn single_slot_queue_accepts_one_job_and_rejects_the_next() {
        // Arrange
        let mut queue = Queue::new(1);

        // Act 1: the only slot is free.
        queue
            .enqueue(Job::new("first"))
            .expect("the only slot must be available");

        // Assert 1
        assert_eq!(queue.len(), 1);

        // Act 2: the only slot is now taken.
        let result = queue.enqueue(Job::new("second"));

        // Assert 2
        assert!(
            matches!(&result, Err(QueueError::Full { .. })),
            "the only slot is taken, so the second job must be rejected, got {result:?}"
        );
        assert_eq!(queue.len(), 1, "the rejected job must not occupy a slot");
    }

    // ---------------------------------------------------------------------
    // AC6 — a queue that rejected once keeps working correctly
    // ---------------------------------------------------------------------

    #[test]
    fn queue_that_rejected_a_job_keeps_rejecting_and_stays_at_capacity() {
        // Arrange: a full capacity-2 queue.
        let mut queue = Queue::new(2);
        queue
            .enqueue(Job::new("first"))
            .expect("the first job fits");
        queue
            .enqueue(Job::new("second"))
            .expect("the second job fits");
        let capacity = queue.capacity();

        // Act + Assert: repeated rejections must not leak, duplicate or
        // corrupt the stored jobs — `len` has to stay pinned at capacity.
        for attempt in 1..=3 {
            let result = queue.enqueue(Job::new("overflow"));

            assert!(
                matches!(&result, Err(QueueError::Full { .. })),
                "attempt {attempt}: the queue is still full, so this must be rejected"
            );
            assert_eq!(
                queue.len(),
                capacity,
                "attempt {attempt}: len must stay equal to capacity after a rejection"
            );
            assert_eq!(queue.len(), queue.capacity());
        }
    }

    // ---------------------------------------------------------------------
    // AC2 + AC6 across instances — one full queue must not consume another's
    // ---------------------------------------------------------------------

    #[test]
    fn queues_with_the_same_capacity_do_not_share_state() {
        // Arrange: two independent queues declaring the same capacity 1.
        let mut first = Queue::new(1);
        first
            .enqueue(Job::new("first"))
            .expect("the only slot of the first queue must be available");

        // Precondition: the first queue is genuinely full.
        assert!(
            matches!(
                first.enqueue(Job::new("rejected-by-first")),
                Err(QueueError::Full { .. })
            ),
            "precondition: the first queue must be full"
        );

        // Act: the second queue, created the same way, still owns its own slot.
        // Accepting the job is the assertion itself; `expect` reports the reason
        // if a shared budget says otherwise.
        Queue::new(1)
            .enqueue(Job::new("second"))
            .expect("a full queue must not consume the capacity of another queue");

        // Assert: the first queue is untouched by the second queue's success.
        assert_eq!(first.len(), 1, "the first queue keeps exactly its one job");
    }

    // ---------------------------------------------------------------------
    // AC7 — a rejected job is handed back intact, never silently dropped
    // ---------------------------------------------------------------------

    #[test]
    fn rejected_job_is_handed_back_intact_in_the_error() {
        // Arrange: a full capacity-1 queue holding a different job.
        let mut queue = Queue::new(1);
        queue
            .enqueue(Job::new("first"))
            .expect("the only slot must be available");

        // Act
        // The `match` below spells out both `Result` arms and the whole of
        // `QueueError` with no wildcard, so a new error variant (or a changed
        // one) fails to compile (E0004) instead of passing silently.
        let rejected = match queue.enqueue(Job::new("second")) {
            Ok(()) => panic!("enqueue into a full queue must be rejected"),
            Err(QueueError::Full { rejected }) => rejected,
        };

        // Assert: what comes back carries the name the caller handed in and
        // the state it was in, so the rejected job was not silently dropped.
        //
        // Scope limit: this proves the job's *values* survived, not that it is
        // the same instance — `Job` has no `id`, and `enqueue` took the value
        // by move, so `ptr::eq` is impossible. `assert_eq!` on `QueueError` is
        // likewise impossible by design (D6). See the scope note above.
        assert_eq!(
            rejected.name(),
            "second",
            "the caller must get the rejected job back, not a discarded one"
        );
        assert_eq!(
            rejected.state(),
            JobState::Pending,
            "a rejection must leave the job in its original state"
        );
    }

    #[test]
    fn job_rejected_by_a_zero_capacity_queue_is_also_handed_back() {
        // Arrange
        let mut queue = Queue::new(0);
        let name = "báo cáo đêm — 🦀 tác vụ #7";

        // Act: the extreme case of "never had room for anything".
        let Err(QueueError::Full { rejected }) = queue.enqueue(Job::new(name)) else {
            panic!("a capacity-0 queue must reject every job");
        };

        // Assert: still no silent data loss, and the name survives verbatim.
        assert_eq!(rejected.name(), name);
        assert_eq!(rejected.state(), JobState::Pending);
    }

    // ---------------------------------------------------------------------
    // AC8 — `Queue` is printable through `Debug`
    // ---------------------------------------------------------------------

    #[test]
    fn queue_renders_through_the_debug_trait() {
        // `format!("{queue:?}")` is the assertion's whole compile-time teeth:
        // without `#[derive(Debug)]` on `Queue` this file does not build.
        let mut queue = Queue::new(2);
        queue
            .enqueue(Job::new("nightly-report"))
            .expect("capacity is 2");

        let first = format!("{queue:?}");
        let second = format!("{queue:?}");

        // Deliberately *not* asserting the printed shape: that would freeze
        // the private representation (`jobs`, `capacity`) and break on any
        // legitimate redesign. What is required here is only that formatting
        // works and is stable for the same state.
        assert!(!first.is_empty(), "Debug output must not be empty");
        assert_eq!(
            first, second,
            "Debug output must be stable for the same queue state"
        );
    }

    #[test]
    fn debug_output_reflects_the_queue_contents() {
        // A hand-written `impl Debug for Queue` that prints a constant (say,
        // just the type name) would keep the test above green while hiding every
        // job. Requiring two *different* states to render differently forces the
        // output to encode the stored jobs.
        let empty = format!("{:?}", Queue::new(2));

        let mut holding_one = Queue::new(2);
        holding_one
            .enqueue(Job::new("nightly-report"))
            .expect("capacity is 2");
        let filled = format!("{holding_one:?}");

        // Still no assertion on the exact string: only that the rendering is
        // state-sensitive, which survives any legitimate reformatting.
        assert_ne!(
            empty, filled,
            "Debug must distinguish an empty queue from one holding a job"
        );
    }
}
