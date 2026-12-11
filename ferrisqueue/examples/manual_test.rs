//! Manual test cho FerrisQueue — chạy bằng: `cargo run --example manual_test`
//!
//! File này **không** phải test tự động. Dùng để bạn quan sát hành vi,
//! debug, hoặc demo cho người khác.

use ferrisqueue::{Job, JobState, Queue, QueueError};

fn main() {
    println!("=== FerrisQueue Manual Test ===\n");

    // 1. Tạo job và kiểm tra state ban đầu
    println!("1. Tạo job:");
    let job = Job::new("send-welcome-email");
    println!("   name: {:?}", job.name());
    println!("   state: {:?}", job.state());
    assert_eq!(job.state(), JobState::Pending);
    println!("   ✓ Job ở trạng thái Pending\n");

    // 2. Job name giữ nguyên unicode, whitespace
    println!("2. Job name verbatim (unicode + whitespace):");
    let job2 = Job::new("  báo cáo đêm — 🦀  ");
    println!("   name: {:?}", job2.name());
    assert_eq!(job2.name(), "  báo cáo đêm — 🦀  ");
    println!("   ✓ Không trim, giữ nguyên unicode\n");

    // 3. Queue cơ bản
    println!("3. Queue cơ bản:");
    let mut queue = Queue::new(3);
    println!("   capacity: {}", queue.capacity());
    println!("   len: {}", queue.len());
    println!("   is_empty: {}", queue.is_empty());
    assert_eq!(queue.capacity(), 3);
    assert_eq!(queue.len(), 0);
    assert!(queue.is_empty());
    println!("   ✓ Queue mới rỗng, capacity = 3\n");

    // 4. Enqueue thành công
    println!("4. Enqueue 3 job (đầy capacity):");
    queue.enqueue(Job::new("job-1")).expect("job-1 accepted");
    queue.enqueue(Job::new("job-2")).expect("job-2 accepted");
    queue.enqueue(Job::new("job-3")).expect("job-3 accepted");
    println!("   len sau 3 enqueue: {}", queue.len());
    println!("   is_empty: {}", queue.is_empty());
    assert_eq!(queue.len(), 3);
    assert!(!queue.is_empty());
    println!("   ✓ Queue đầy\n");

    // 5. Enqueue khi đầy -> trả về job trong error
    println!("5. Enqueue khi đầy (job bị trả về):");
    let job_overflow = Job::new("job-4");
    let result = queue.enqueue(job_overflow);
    match result {
        Err(QueueError::Full { rejected }) => {
            println!("   Rejected job name: {:?}", rejected.name());
            println!("   Rejected job state: {:?}", rejected.state());
            assert_eq!(rejected.name(), "job-4");
            assert_eq!(rejected.state(), JobState::Pending);
            println!("   ✓ Job bị trả về nguyên vẹn, không mất dữ liệu");
        }
        Ok(()) => panic!("Queue đầy phải reject"),
    }
    println!("   len sau reject: {} (không đổi)", queue.len());
    assert_eq!(queue.len(), 3);
    println!();

    // 6. Capacity 0
    println!("6. Queue capacity = 0:");
    let mut zero_queue = Queue::new(0);
    let result = zero_queue.enqueue(Job::new("nowhere"));
    match result {
        Err(QueueError::Full { rejected }) => {
            println!("   Rejected job name: {:?}", rejected.name());
            assert_eq!(rejected.name(), "nowhere");
            println!("   ✓ Capacity 0 hợp lệ, reject mọi job");
        }
        Ok(()) => panic!("Capacity 0 phải reject"),
    }
    println!();

    // 7. Debug output
    println!("7. Debug output:");
    let mut q = Queue::new(2);
    println!("   Empty queue: {:?}", q);
    q.enqueue(Job::new("hello")).ok();
    println!("   With 1 job:  {:?}", q);
    println!("   ✓ Debug hoạt động, phân biệt empty vs non-empty\n");

    // 8. Hai queue độc lập
    println!("8. Hai queue độc lập:");
    let mut q1 = Queue::new(1);
    q1.enqueue(Job::new("q1-job")).ok();
    let mut q2 = Queue::new(1);
    q2.enqueue(Job::new("q2-job")).ok();
    println!("   q1 len: {}", q1.len());
    println!("   q2 len: {}", q2.len());
    assert_eq!(q1.len(), 1);
    assert_eq!(q2.len(), 1);
    println!("   ✓ Queue độc lập, không chia sẻ state\n");

    println!("=== Tất cả manual test pass ===");
}
