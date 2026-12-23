use std::collections::VecDeque;
use crate::{job, JobState, Job};

#[derive(Debug)]
pub struct Queue {
    jobs: VecDeque<Job>,
    capacity: usize,
}

#[derive(Debug)]
pub enum QueueError {
    Full { rejected: Job },
}

#[derive(Debug)]
pub enum RunError {
    NoPendingJobs,
    JobFailed {
        job: Job,
        error: job::TransitionError,
    },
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

    pub fn dequeue(&mut self) -> Option<Job> {
        self.jobs.pop_front()
    }

    pub fn claim_next(&mut self) -> Option<Job> {
        let index = self
            .jobs
            .iter()
            .position(|job| job.state() == JobState::Pending)?;
        let mut job = self
            .jobs
            .remove(index)
            .expect("index from position must be valid");
        job.start().expect("pending job must be able to start");
        Some(job)
    }

    pub fn run_once(&mut self) -> Result<(), RunError> {
        let mut job = self.claim_next().ok_or(RunError::NoPendingJobs)?;
        match job.complete() {
            Ok(()) => Ok(()),
            Err(e) => Err(RunError::JobFailed { job, error: e })
        }
    }
}

#[cfg(test)]
mod queue_tests {
    use super::*;
    use crate::job::JobState;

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

    // ---------------------------------------------------------------------
    // US-3 — dequeue returns jobs in FIFO order
    // ---------------------------------------------------------------------

    #[test]
    fn dequeue_from_an_empty_queue_returns_none_without_changing_len() {
        let mut queue = Queue::new(2);

        assert!(queue.dequeue().is_none());
        assert_eq!(queue.len(), 0);
        assert!(queue.is_empty());
    }

    #[test]
    fn dequeue_returns_the_first_enqueued_job() {
        let mut queue = Queue::new(2);
        queue.enqueue(Job::new("a")).expect("first job fits");
        queue.enqueue(Job::new("b")).expect("second job fits");

        let job = queue.dequeue().expect("queue contains the first job");

        assert_eq!(job.name(), "a");
        assert_eq!(queue.len(), 1);
    }

    #[test]
    fn dequeue_returns_the_second_job_then_queue_becomes_empty() {
        let mut queue = Queue::new(2);
        queue.enqueue(Job::new("a")).expect("first job fits");
        queue.enqueue(Job::new("b")).expect("second job fits");
        let _first = queue.dequeue().expect("queue contains the first job");

        let second = queue.dequeue().expect("queue contains the second job");

        assert_eq!(second.name(), "b");
        assert_eq!(queue.len(), 0);
        assert!(queue.is_empty());
    }

    #[test]
    fn dequeue_repeatedly_from_an_empty_queue_returns_none() {
        let mut queue = Queue::new(1);
        queue.enqueue(Job::new("only")).expect("job fits");
        let _job = queue.dequeue().expect("queue contains the job");

        assert!(queue.dequeue().is_none());
        assert_eq!(queue.len(), 0);
    }

    #[test]
    fn dequeue_returns_five_jobs_in_fifo_order() {
        let mut queue = Queue::new(5);
        for name in ["j1", "j2", "j3", "j4", "j5"] {
            queue.enqueue(Job::new(name)).expect("queue has room");
        }

        for expected_name in ["j1", "j2", "j3", "j4", "j5"] {
            let job = queue.dequeue().expect("a queued job is available");
            assert_eq!(job.name(), expected_name);
        }
        assert!(queue.is_empty());
    }

    #[test]
    fn dequeue_from_a_zero_capacity_queue_returns_none() {
        let mut queue = Queue::new(0);

        assert!(queue.dequeue().is_none());
        assert_eq!(queue.len(), 0);
    }

    #[test]
    fn dequeue_frees_a_slot_for_a_later_enqueue() {
        let mut queue = Queue::new(1);
        queue.enqueue(Job::new("first")).expect("only slot is free");

        let removed = queue.dequeue().expect("queue contains the job");
        assert_eq!(removed.name(), "first");
        queue
            .enqueue(Job::new("second"))
            .expect("dequeue freed the slot");

        assert_eq!(queue.len(), 1);
        assert_eq!(
            queue.dequeue().expect("second job was enqueued").name(),
            "second"
        );
    }

    #[test]
    fn dequeue_preserves_unicode_name_and_pending_state() {
        let mut queue = Queue::new(1);
        let name = "báo cáo đêm — 🦀 tác vụ #7";
        queue.enqueue(Job::new(name)).expect("job fits");

        let job = queue.dequeue().expect("queue contains the job");

        assert_eq!(job.name(), name);
        assert_eq!(job.state(), JobState::Pending);
    }

    #[test]
    fn enqueue_between_dequeues_preserves_fifo_order() {
        let mut queue = Queue::new(3);
        queue.enqueue(Job::new("a")).expect("first job fits");
        queue.enqueue(Job::new("b")).expect("second job fits");
        assert_eq!(queue.dequeue().expect("a is at the front").name(), "a");
        queue.enqueue(Job::new("c")).expect("a slot was freed");

        assert_eq!(queue.dequeue().expect("b is next").name(), "b");
        assert_eq!(queue.dequeue().expect("c follows b").name(), "c");
        assert!(queue.is_empty());
    }
}

#[cfg(test)]
mod run_once_tests {
    use super::*;
    use crate::job::{Job, JobState, TransitionError};

    // ---------------------------------------------------------------------
    // Scope note: what a US-5 test can and cannot observe
    // ---------------------------------------------------------------------
    //
    // `claim_next` hands the job out owned, so both `name()` and `state()` are
    // readable by the caller — everything about the claimed job is observable.
    //
    // `run_once` returns `Result<(), RunError>`, so *nothing* about the job
    // itself is observable: no callback (D19), no job handed back on success,
    // no `peek`/`iter` on `Queue`. What the tests below can and do assert is
    // queue-level: which slot was freed, whether a Pending job is still
    // reachable, and which error is reported. AC6's "the job reached
    // Done/Failed" is therefore verified as "the job no longer sits in the
    // queue as Pending and the slot it occupied is free", not by reading
    // `state()` of a job the caller never receives.
    //
    // Two further consequences, both recorded instead of papered over:
    //
    //   * `RunError::JobFailed` is unreachable through the public API in this
    //     slice: `claim_next` only ever hands out `Running` jobs, and
    //     `Running -> Done` is always allowed (US-4 transition table), so
    //     `run_once` cannot fail after a successful claim. That variant is
    //     asserted as a *contract shape* (payload fields, `Debug`), never as
    //     behaviour, because inventing a behaviour for it would mean inventing
    //     a requirement.
    //   * `Job` is deliberately not `Clone`/`PartialEq` (D6), and `RunError`
    //     carries a `Job`, so `RunError` cannot be compared with `assert_eq!`
    //     here. Errors are matched structurally (`matches!`, `let ... else`)
    //     and their payload is read field by field. This is a consequence of
    //     D6, not of the implementation under test.
    //
    // Ownership note: the `run_once` tests below assume D18 (R3) literally —
    // `run_once` is `claim_next() + complete()`, so a job that `run_once` runs
    // leaves the queue, exactly like one that `claim_next` hands out, and
    // `len()` drops by one. US-05 §2.3 states the opposite ("len() không
    // đổi"); D18, D19 and D20 cannot all hold under §2.3, since §2.3 would
    // require returning an owned `Job` that is still stored in the queue,
    // which `Job: !Clone` forbids. D18/D20 win, and §2.3 is treated as
    // pre-decision-gate text.

    // ---------------------------------------------------------------------
    // Helpers
    // ---------------------------------------------------------------------

    /// Build a job that already sits in `state`, using only the public API, so
    /// a fixture cannot hide a broken transition.
    fn job_in(state: JobState, name: &str) -> Job {
        let mut job = Job::new(name);
        match state {
            JobState::Pending => {}
            JobState::Running => job.start().expect("Pending -> Running"),
            JobState::Done => {
                job.start().expect("Pending -> Running");
                job.complete().expect("Running -> Done");
            }
            JobState::Failed => {
                job.start().expect("Pending -> Running");
                job.fail().expect("Running -> Failed");
            }
        }
        assert_eq!(job.state(), state, "fixture failed to reach {state:?}");
        job
    }

    /// Fill a queue of the given capacity with Pending jobs, in order.
    fn queue_with_pending(capacity: usize, names: &[&str]) -> Queue {
        let mut queue = Queue::new(capacity);
        for name in names {
            queue
                .enqueue(Job::new(name))
                .expect("the queue was sized for these jobs");
        }
        queue
    }

    // ---------------------------------------------------------------------
    // AC1 — claiming from an empty queue yields nothing and changes nothing
    // ---------------------------------------------------------------------

    #[test]
    fn claim_next_from_an_empty_queue_returns_none_and_leaves_the_queue_unchanged() {
        // Arrange
        let mut queue = Queue::new(3);
        assert!(queue.is_empty(), "precondition: the queue is empty");

        // Act
        let claimed = queue.claim_next();

        // Assert: both halves matter — `None` alone would still pass an
        // implementation that quietly grew the queue.
        assert!(
            claimed.is_none(),
            "an empty queue has no Pending job to claim, got {claimed:?}"
        );
        assert_eq!(queue.len(), 0, "a failed claim must not change len");
        assert!(
            queue.is_empty(),
            "a failed claim must leave the queue empty"
        );
        assert_eq!(
            queue.capacity(),
            3,
            "a failed claim must not alter capacity"
        );

        // Repeated attempts must stay just as harmless as the first one.
        assert!(queue.claim_next().is_none());
        assert_eq!(queue.len(), 0);
    }

    #[test]
    fn claim_next_from_a_zero_capacity_queue_returns_none() {
        // Arrange: the smallest legal queue, which can never hold a job.
        let mut queue = Queue::new(0);

        // Act
        let claimed = queue.claim_next();

        // Assert
        assert!(
            claimed.is_none(),
            "a capacity-0 queue can never hold a Pending job, got {claimed:?}"
        );
        assert_eq!(queue.len(), 0);
    }

    // ---------------------------------------------------------------------
    // AC2 — claiming marks the job Running and removes it from the queue
    // ---------------------------------------------------------------------

    #[test]
    fn claim_next_marks_the_job_running_and_moves_it_out_of_the_queue() {
        // Arrange
        let mut queue = Queue::new(3);
        queue
            .enqueue(Job::new("send-welcome-email"))
            .expect("capacity is 3");
        assert_eq!(queue.len(), 1, "precondition: one Pending job is queued");

        // Act
        let claimed = queue.claim_next();

        // Assert: the two effects are asserted separately, because an
        // implementation can get one right and the other wrong (returning the
        // job without starting it, or starting it without removing it).
        let job = claimed.expect("a Pending job is available");
        assert_eq!(
            job.state(),
            JobState::Running,
            "claiming must move the job to Running, atomically with the removal"
        );
        assert_eq!(job.name(), "send-welcome-email");
        assert_eq!(
            queue.len(),
            0,
            "the claimed job must leave the queue, so len drops by one"
        );
        assert!(queue.is_empty());
        assert_eq!(queue.capacity(), 3, "claiming must not alter capacity");
    }

    // ---------------------------------------------------------------------
    // AC5 — the claimed job is owned by the caller
    // ---------------------------------------------------------------------

    #[test]
    fn claim_next_hands_out_a_job_the_caller_can_complete() {
        // Arrange
        let mut queue = queue_with_pending(2, &["resize-image"]);

        // Act
        let mut job = queue.claim_next().expect("a Pending job is available");

        // Assert: ownership is proven by *using* it. A job left in the queue
        // could only be handed out as `&Job`/clone, and `complete()` needs
        // `&mut Job` — so this call is the ownership claim, not a comment.
        job.complete()
            .expect("the caller owns a Running job, so Running -> Done is available to it");
        assert_eq!(job.state(), JobState::Done);

        // The caller's job is no longer the queue's job: finishing it must not
        // put a Done job back into the queue.
        assert_eq!(queue.len(), 0, "the caller's job is not the queue's job");
        assert!(queue.claim_next().is_none());
    }

    #[test]
    fn claim_next_hands_out_a_job_the_caller_can_fail_without_disturbing_the_queue() {
        // Arrange: two Pending jobs, so the queue still holds state after the
        // claim and can be inspected afterwards.
        let mut queue = queue_with_pending(2, &["nightly-report", "keep-me"]);

        // Act
        let mut claimed = queue.claim_next().expect("a Pending job is available");
        claimed
            .fail()
            .expect("Running -> Failed is available to the owner");

        // Assert: the caller's failure is local to its own value.
        assert_eq!(claimed.state(), JobState::Failed);
        assert_eq!(
            queue.len(),
            1,
            "failing the claimed job must not remove or duplicate other jobs"
        );

        let next = queue
            .claim_next()
            .expect("the second job is still Pending and claimable");
        assert_eq!(next.name(), "keep-me");
        assert_eq!(next.state(), JobState::Running);
        assert!(queue.is_empty());
    }

    // ---------------------------------------------------------------------
    // AC4 — only Pending jobs are claimed
    // ---------------------------------------------------------------------

    #[test]
    fn claim_next_skips_a_running_job_at_the_front_of_the_queue() {
        // Arrange: a Running job sits in front of a Pending one. This is the
        // case that separates `claim_next` from `dequeue`: popping the front
        // regardless of state would hand out the Running job.
        let mut queue = Queue::new(3);
        queue
            .enqueue(job_in(JobState::Running, "already-running"))
            .expect("capacity is 3");
        queue
            .enqueue(Job::new("pending-behind"))
            .expect("capacity is 3");

        // Act
        let claimed = queue.claim_next();

        // Assert
        let job = claimed.expect("a Pending job exists behind the Running one");
        assert_eq!(
            job.name(),
            "pending-behind",
            "the Running job must never be claimed"
        );
        assert_eq!(job.state(), JobState::Running);
        assert_eq!(
            queue.len(),
            1,
            "only the claimed job left the queue; the Running job stays"
        );

        // And the Running job stays unclaimed forever (no retry in this slice).
        assert!(queue.claim_next().is_none());
        assert_eq!(queue.len(), 1);
    }

    #[test]
    fn claim_next_never_claims_jobs_that_are_not_pending() {
        // Arrange: every non-Pending state is represented, Done and Failed
        // included, so an implementation that only special-cases Running is
        // caught here.
        let mut queue = Queue::new(4);
        queue
            .enqueue(job_in(JobState::Done, "done"))
            .expect("capacity is 4");
        queue
            .enqueue(job_in(JobState::Failed, "failed"))
            .expect("capacity is 4");
        queue
            .enqueue(job_in(JobState::Running, "running"))
            .expect("capacity is 4");

        // Act / Assert: nothing to claim, and nothing lost.
        assert!(queue.claim_next().is_none());
        assert_eq!(
            queue.len(),
            3,
            "a failed claim must not remove a terminal or running job"
        );

        // A Pending job added afterwards is still claimable, so the queue was
        // not merely refusing everything.
        queue.enqueue(Job::new("pending")).expect("capacity is 4");
        let claimed = queue.claim_next().expect("the Pending job is claimable");
        assert_eq!(claimed.name(), "pending");
        assert_eq!(
            queue.len(),
            3,
            "the terminal and running jobs must survive the claim"
        );
    }

    #[test]
    fn claim_next_keeps_a_queue_with_only_non_pending_jobs_unchanged() {
        // Arrange: no Pending job at all, but the queue is not empty — the
        // distinction AC1 cannot make.
        let mut queue = Queue::new(2);
        queue
            .enqueue(job_in(JobState::Running, "r1"))
            .expect("capacity is 2");
        queue
            .enqueue(job_in(JobState::Running, "r2"))
            .expect("capacity is 2");

        // Act / Assert: repeated claims must be stable, not gradually draining.
        for attempt in 1..=3 {
            assert!(
                queue.claim_next().is_none(),
                "attempt {attempt}: no Pending job exists"
            );
            assert_eq!(
                queue.len(),
                2,
                "attempt {attempt}: a failed claim must leave every job in place"
            );
        }
    }

    // ---------------------------------------------------------------------
    // AC7 — FIFO order over the Pending jobs only
    // ---------------------------------------------------------------------

    #[test]
    fn claim_next_picks_pending_jobs_in_fifo_order_across_a_mixed_queue() {
        // Arrange: Pending, Running, Pending — the exact AC7 shape.
        let mut queue = Queue::new(3);
        queue.enqueue(Job::new("pending-a")).expect("capacity is 3");
        queue
            .enqueue(job_in(JobState::Running, "running-b"))
            .expect("capacity is 3");
        queue.enqueue(Job::new("pending-c")).expect("capacity is 3");

        // Act / Assert: the Pending jobs come out front-to-back; the Running
        // job in the middle is stepped over, not reordered around.
        let first = queue.claim_next().expect("pending-a is claimable");
        assert_eq!(first.name(), "pending-a");
        assert_eq!(first.state(), JobState::Running);

        let second = queue.claim_next().expect("pending-c is claimable next");
        assert_eq!(
            second.name(),
            "pending-c",
            "FIFO over Pending jobs must skip the Running job in the middle"
        );
        assert_eq!(second.state(), JobState::Running);

        assert!(queue.claim_next().is_none(), "running-b is never claimed");
        assert_eq!(queue.len(), 1, "only running-b is left in the queue");
    }

    #[test]
    fn claim_next_drains_every_pending_job_in_fifo_order_then_returns_none() {
        // Arrange
        let names = ["j1", "j2", "j3", "j4", "j5"];
        let mut queue = queue_with_pending(5, &names);

        // Act / Assert: whole-queue drain, in order, one job per call.
        for (index, expected_name) in names.iter().enumerate() {
            let job = queue.claim_next().expect("a Pending job is available");
            assert_eq!(
                job.name(),
                *expected_name,
                "claim {} must return the oldest remaining Pending job",
                index + 1
            );
            assert_eq!(job.state(), JobState::Running);
            assert_eq!(
                queue.len(),
                names.len() - index - 1,
                "each claim must remove exactly one job"
            );
        }

        // Act / Assert: exhausted, and staying exhausted.
        assert!(queue.claim_next().is_none());
        assert!(queue.is_empty());
        assert_eq!(queue.len(), 0);
    }

    // ---------------------------------------------------------------------
    // AC3 — claiming frees the slot it occupied
    // ---------------------------------------------------------------------

    #[test]
    fn claim_next_frees_a_slot_in_a_full_queue() {
        // Arrange: a queue filled to capacity, so any claim must free a slot.
        let mut queue = queue_with_pending(2, &["first", "second"]);
        assert_eq!(
            queue.len(),
            queue.capacity(),
            "precondition: the queue is full"
        );
        assert!(
            matches!(
                queue.enqueue(Job::new("third")),
                Err(QueueError::Full { .. })
            ),
            "precondition: a full queue rejects a third job"
        );

        // Act
        let claimed = queue.claim_next().expect("first is claimable");

        // Assert
        assert_eq!(claimed.name(), "first");
        assert_eq!(claimed.state(), JobState::Running);
        assert_eq!(queue.len(), 1, "the claimed slot must be released");

        // The released slot is reusable immediately — this is what AC3 asks
        // for, and it fails if the job is only marked Running in place.
        queue
            .enqueue(Job::new("third"))
            .expect("claiming a job must free its slot for the next enqueue");
        assert_eq!(queue.len(), 2);
    }

    // ---------------------------------------------------------------------
    // Edge case — the claim is a move, not a re-creation
    // ---------------------------------------------------------------------

    #[test]
    fn claim_next_returns_the_job_with_its_name_untouched() {
        // Arrange: a non-ASCII name, so an implementation that rebuilds the
        // job (instead of moving it) or truncates the `String` is visible.
        let name = "báo cáo đêm — 🦀 tác vụ #7";
        let mut queue = queue_with_pending(1, &[name]);

        // Act
        let job = queue.claim_next().expect("the only job is claimable");

        // Assert
        assert_eq!(job.name(), name, "the claimed job keeps its identity");
        assert_eq!(job.state(), JobState::Running);
    }

    // ---------------------------------------------------------------------
    // run_once — AC1: nothing to run is reported, not panicked and not hidden
    // ---------------------------------------------------------------------

    #[test]
    fn run_once_on_an_empty_queue_reports_no_pending_jobs() {
        // Arrange
        let mut queue = Queue::new(2);

        // Act
        let result = queue.run_once();

        // Assert: the dedicated variant, not "some error".
        assert!(
            matches!(&result, Err(RunError::NoPendingJobs)),
            "an empty queue has nothing to run, got {result:?}"
        );
        assert_eq!(queue.len(), 0, "a failed run_once must not change len");
        assert!(queue.is_empty());

        // Repeated calls must report the same thing, not flip to Ok(()) once
        // some internal flag was consumed.
        assert!(matches!(queue.run_once(), Err(RunError::NoPendingJobs)));
        assert_eq!(queue.len(), 0);
    }

    #[test]
    fn run_once_on_a_zero_capacity_queue_reports_no_pending_jobs() {
        // Arrange: extreme case — no job can ever have been enqueued.
        let mut queue = Queue::new(0);

        // Act
        let result = queue.run_once();

        // Assert
        assert!(
            matches!(&result, Err(RunError::NoPendingJobs)),
            "a capacity-0 queue has nothing to run, got {result:?}"
        );
        assert_eq!(queue.len(), 0);
        assert_eq!(queue.capacity(), 0);
    }

    #[test]
    fn run_once_does_not_run_jobs_that_are_not_pending() {
        // Arrange: a *non-empty* queue with nothing runnable. This is the case
        // that a `len() == 0` shortcut gets wrong.
        let mut queue = Queue::new(3);
        queue
            .enqueue(job_in(JobState::Running, "running"))
            .expect("capacity is 3");
        queue
            .enqueue(job_in(JobState::Done, "done"))
            .expect("capacity is 3");
        queue
            .enqueue(job_in(JobState::Failed, "failed"))
            .expect("capacity is 3");

        // Act
        let result = queue.run_once();

        // Assert: reported as "no Pending job", and the queue is untouched —
        // a Running job must not be executed twice, nor a terminal job
        // resurrected.
        assert!(
            matches!(&result, Err(RunError::NoPendingJobs)),
            "only Pending jobs are runnable, got {result:?}"
        );
        assert_eq!(
            queue.len(),
            3,
            "a failed run_once must leave every job in place"
        );
    }

    // ---------------------------------------------------------------------
    // run_once — AC6 + AC2/AC3 under D18: it claims like claim_next, then
    // finishes the job itself (D19), so the job leaves the queue
    // ---------------------------------------------------------------------

    #[test]
    fn run_once_runs_a_pending_job_and_removes_it_from_the_queue() {
        // Arrange
        let mut queue = queue_with_pending(2, &["send-welcome-email"]);
        assert_eq!(queue.len(), 1, "precondition: one Pending job is queued");

        // Act
        let result = queue.run_once();

        // Assert
        assert!(
            result.is_ok(),
            "running a Pending job must succeed, got {result:?}"
        );
        assert_eq!(
            queue.len(),
            0,
            "run_once uses claim_next (D18), so the job leaves the queue"
        );
        assert!(queue.is_empty());

        // The job must not be left behind as Pending: a second call finds
        // nothing, which proves the job was actually taken and finished rather
        // than re-queued for another round.
        assert!(matches!(queue.run_once(), Err(RunError::NoPendingJobs)));
        assert_eq!(queue.len(), 0);
    }

    #[test]
    fn run_once_frees_a_slot_in_a_full_queue() {
        // Arrange: a full queue, so the claim has to release capacity.
        let mut queue = queue_with_pending(1, &["only"]);
        assert_eq!(
            queue.len(),
            queue.capacity(),
            "precondition: the queue is full"
        );

        // Act
        assert!(queue.run_once().is_ok(), "the Pending job must run");

        // Assert: AC3's consequence applied to run_once — if the job were only
        // marked Done in place, the queue would still be full.
        queue
            .enqueue(Job::new("next"))
            .expect("run_once must free the slot it claimed");
        assert_eq!(queue.len(), 1);

        // And the new job is the one that runs next.
        assert!(queue.run_once().is_ok());
        assert!(queue.is_empty());
    }

    #[test]
    fn run_once_skips_a_running_job_and_runs_the_pending_job_behind_it() {
        // Arrange
        let mut queue = Queue::new(3);
        queue
            .enqueue(job_in(JobState::Running, "running-front"))
            .expect("capacity is 3");
        queue
            .enqueue(Job::new("pending-behind"))
            .expect("capacity is 3");

        // Act
        let result = queue.run_once();

        // Assert: the Pending job ran and left; the Running job is untouched
        // and, crucially, never runs a second time.
        assert!(result.is_ok(), "a Pending job exists, got {result:?}");
        assert_eq!(
            queue.len(),
            1,
            "exactly one job (the Pending one) must leave the queue"
        );
        assert!(matches!(queue.run_once(), Err(RunError::NoPendingJobs)));
        assert_eq!(queue.len(), 1, "the Running job must stay in the queue");
    }

    #[test]
    fn run_once_drains_every_pending_job_then_reports_no_pending_jobs() {
        // Arrange
        let mut queue = queue_with_pending(3, &["j1", "j2", "j3"]);

        // Act / Assert: one job per call, and the queue shrinks by exactly one
        // each time — never two jobs at once, never none.
        for round in 1..=3 {
            let result = queue.run_once();
            assert!(result.is_ok(), "round {round}: a Pending job is available");
            assert_eq!(
                queue.len(),
                3 - round,
                "round {round}: run_once must claim exactly one job"
            );
        }

        assert!(matches!(queue.run_once(), Err(RunError::NoPendingJobs)));
        assert!(queue.is_empty());
        assert_eq!(queue.len(), 0);
    }

    #[test]
    fn run_once_removed_job_is_not_claimed_again_after_a_new_enqueue() {
        // Arrange: run a job, then enqueue a fresh one.
        let mut queue = queue_with_pending(2, &["a"]);
        assert!(queue.run_once().is_ok());
        queue
            .enqueue(Job::new("b"))
            .expect("run_once freed the slot");

        // Act
        let claimed = queue.claim_next().expect("b is Pending and claimable");

        // Assert: the finished job did not survive anywhere in the queue, so
        // FIFO hands out the new job rather than a ghost of the old one.
        assert_eq!(claimed.name(), "b");
        assert_eq!(claimed.state(), JobState::Running);
        assert!(queue.is_empty());
    }

    // ---------------------------------------------------------------------
    // Contract shape — the published signatures and the error payload
    // ---------------------------------------------------------------------

    #[test]
    fn the_us5_methods_keep_the_documented_signatures() {
        // Compile-time: `claim_next` must take `&mut Queue` and hand out an
        // owned `Option<Job>` (not `&Job`, not `Result`), and `run_once` must
        // take `&mut Queue` and return `Result<(), RunError>`. A signature
        // change breaks these `const` items instead of silently passing.
        const CLAIM_NEXT: fn(&mut Queue) -> Option<Job> = Queue::claim_next;
        const RUN_ONCE: fn(&mut Queue) -> Result<(), RunError> = Queue::run_once;

        // Runtime: the queue is borrowed, not consumed, so the caller keeps it
        // across calls — which is what lets a worker loop call `run_once`.
        let mut queue = queue_with_pending(1, &["nightly-report"]);
        let claimed = CLAIM_NEXT(&mut queue).expect("a Pending job is available");
        assert_eq!(claimed.state(), JobState::Running);
        assert_eq!(
            queue.len(),
            0,
            "the queue outlived the claim and lost exactly one job"
        );
        assert!(
            matches!(RUN_ONCE(&mut queue), Err(RunError::NoPendingJobs)),
            "the same queue is still usable after the claim"
        );
    }

    #[test]
    fn run_error_is_exhaustively_matchable_from_the_crate_root() {
        // Compile-time: `RunError` is part of the published API (US-05 §2.1),
        // and the `queue` module is private, so callers of the crate can only
        // name it through a re-export at the crate root. Naming it as
        // `crate::RunError` here is the assertion.
        //
        // The `match` has no wildcard arm on purpose: adding, removing or
        // renaming a variant fails to compile (E0004) instead of passing.
        fn describes(error: crate::RunError) -> &'static str {
            match error {
                crate::RunError::NoPendingJobs => "no pending jobs",
                crate::RunError::JobFailed { .. } => "job failed",
            }
        }

        assert_eq!(
            describes(crate::RunError::NoPendingJobs),
            "no pending jobs",
            "the NoPendingJobs variant must exist under that name"
        );
    }

    #[test]
    fn job_failed_carries_the_failed_job_and_the_transition_error() {
        // D20: the caller gets both the job and the exact transition error.
        //
        // Scope limit (see the scope note): `run_once` cannot currently produce
        // this variant, because `claim_next` only hands out `Running` jobs and
        // `Running -> Done` always succeeds. So this test protects the
        // *payload contract* — a refactor that drops `job` or `error`, or
        // renames them, breaks it — and makes no claim about when `run_once`
        // returns it.
        let job = job_in(JobState::Running, "nightly-report");
        let transition = TransitionError::InvalidTransition {
            from: JobState::Pending,
            to: JobState::Done,
        };

        // Act
        let failure = RunError::JobFailed {
            job,
            error: transition.clone(),
        };

        // Assert: destructuring proves both fields are public and named as
        // documented; the payload keeps the job's identity and the exact error.
        let RunError::JobFailed { job, error } = failure else {
            panic!("the JobFailed variant must carry `job` and `error`");
        };
        assert_eq!(job.name(), "nightly-report");
        assert_eq!(job.state(), JobState::Running);
        assert_eq!(
            error, transition,
            "the transition error must reach the caller unchanged"
        );
    }

    #[test]
    fn run_error_debug_distinguishes_its_variants() {
        // `Debug` is what makes a failed `assert!` readable in a test log, so
        // it must render the payload rather than a constant. The exact shape is
        // deliberately not asserted — that would freeze the formatting.
        let no_jobs = format!("{:?}", RunError::NoPendingJobs);
        let failed_a = format!(
            "{:?}",
            RunError::JobFailed {
                job: job_in(JobState::Failed, "job-a"),
                error: TransitionError::InvalidTransition {
                    from: JobState::Failed,
                    to: JobState::Done,
                },
            }
        );
        let failed_b = format!(
            "{:?}",
            RunError::JobFailed {
                job: job_in(JobState::Failed, "job-b"),
                error: TransitionError::InvalidTransition {
                    from: JobState::Failed,
                    to: JobState::Done,
                },
            }
        );

        assert!(!no_jobs.is_empty(), "Debug output must not be empty");
        assert_ne!(
            no_jobs, failed_a,
            "Debug must distinguish NoPendingJobs from JobFailed"
        );
        assert_ne!(
            failed_a, failed_b,
            "Debug must render the failed job, not a constant"
        );
    }
}
