# US-05 — run_once / claim_next (Queue tự lấy job kế tiếp và chạy một lượt)

> Trạng thái: **spec sẵn sàng, chưa bắt đầu**. Decision gate (§7) phải chốt trước khi `test-engineer` viết test.
> Phụ thuộc: US-1 (Job/JobState), US-3 (dequeue), US-4 (start/complete/fail).
> Chặn: US-6 (Display cho debug) — nhưng có thể song song.

---

## 1. Story & Acceptance Criteria

**Story.** Là người vận hành FerrisQueue, tôi muốn queue **tự lấy job kế tiếp, đánh dấu Running, và trả về job đó** — để một worker có thể thực thi job đó mà không cần tự gọi `dequeue` + `start` riêng rẽ, và để queue đảm bảo atomicity giữa "lấy job" và "đánh dấu đang chạy".

### AC

| # | Given | When | Then |
|---|---|---|---|
| AC1 | queue rỗng | `run_once()` hoặc `claim_next()` | `None`, queue không đổi |
| AC2 | queue có job `Pending` | `run_once()` | `Some(job)` với `state() == Running`, `len()` giảm 1 (job bị lấy ra khỏi queue) |
| AC3 | queue có job `Pending`, capacity đầy | `run_once()` | `Some(job)` với `state() == Running`, slot được giải phóng (có thể `enqueue` ngay) |
| AC4 | queue có job `Pending` rồi `Running` | `run_once()` | `Some(job)` với `state() == Running` (lấy job *tiếp theo* Pending, không lấy job đang Running) |
| AC5 | `claim_next()` được gọi | tương tự `run_once()` | `Some(job)` với `state() == Running`, job bị **move ra khỏi queue** (caller sở hữu job) |
| AC6 | `run_once()` thực thi xong | caller gọi `job.complete()` hoặc `job.fail()` | Job chuyển `Done`/`Failed` — queue không can thiệp thêm |
| AC7 | queue có job `Pending` + job `Running` + job `Pending` | `run_once()` lần 1 | Trả job `Pending` thứ 2 (FIFO trên các job Pending) |
| AC8 | `run_once()` gọi liên tục cho đến hết | vòng lặp | Trả từng job `Pending` theo FIFO, cuối cùng `None` |

> **Ghi chú quan trọng:** `run_once()` = `dequeue()` + `start()` **atomic**. `claim_next()` = chỉ `dequeue()` + `start()` nhưng **trả job owned** cho caller (caller quyết định khi nào complete/fail). Hai hàm có ngữ nghĩa khác nhau — chọn một hoặc cả hai tùy decision gate.

---

## 2. Kiến trúc

### 2.1 Types & chữ ký dự kiến

```rust
impl Queue {
    /// Lấy job Pending kế tiếp, đánh dấu Running, trả về job owned.
    /// Job bị lấy ra khỏi queue. Queue len giảm 1.
    pub fn claim_next(&mut self) -> Option<Job>;

    /// Tương tự claim_next nhưng caller **không** nhận job — queue tự chạy job đến cuối (complete/fail).
    /// Dùng cho worker đơn giản không cần logic retry.
    pub fn run_once(&mut self) -> Result<(), RunError>;
}

#[derive(Debug, Clone, PartialEq)]
pub enum RunError {
    NoPendingJobs,
    JobFailed { job: Job, error: TransitionError }, // job chuyển Failed, trả về cho caller
}
```

### 2.2 Ownership map

| Hàm | Nhận | Trả | Hệ quả |
|---|---|---|---|
| `claim_next(&mut self)` | `&mut Queue` | `Option<Job>` (owned) | Job move ra khỏi queue, caller sở hữu |
| `run_once(&mut self)` | `&mut Queue` | `Result<(), RunError>` | Job chạy trong queue, không trả về |

### 2.3 Invariant

- `claim_next`: chỉ lấy job `Pending`, chuyển `Running`, **move ra khỏi queue** ⇒ `len()` giảm 1
- `run_once`: job chạy trong queue, `len()` **không đổi** (job vẫn ở trong queue ở trạng thái `Running`/`Done`/`Failed` — trừ khi queue có policy loại job `Done`/`Failed`)

### 2.4 Module layout

- Method thêm vào `impl Queue` trong `queue.rs`
- `RunError` trong `queue.rs` (gần `QueueError`)
- Test trong `queue.rs` module mới `run_once_tests`

---

## 3. Khái niệm Rust xuất hiện lần đầu

| Khái niệm | Vì sao ở US này | Tra |
|---|---|---|
| Closure / `FnOnce` callback | `run_once` có thể nhận closure để thực thi job (nếu chọn thiết kế callback) | TRPL ch.13 |
| `Option` chaining / `and_then` | Xử lý chuỗi `dequeue` → `start` một cách ngắn gọn | TRPL ch.6.3 |
| Error enum với payload `Job` | `RunError::JobFailed { job }` trả job failed về caller | Giống `QueueError::Full` |
| Atomicity logic (không phải atomic type) | `claim_next` = dequeue + start không bị ngắt giữa chừng | — |

---

## 4. Instruction — 3 hướng triển khai

### Decision gate: chọn API nào (hoặc cả hai)

| Hướng | API | Được | Mất |
|---|---|---|---|
| **R1** | Chỉ `claim_next(&mut self) -> Option<Job>` | Đơn giản nhất; caller tự quyết định complete/fail/retry; phù hợp worker pool | Caller phải tự viết logic loop |
| **R2** | Chỉ `run_once(&mut self) -> Result<(), RunError>` | Đơn giản cho caller; queue tự quản lý vòng đời job | Ít linh hoạt (không retry, không inspect job trước khi chạy) |
| **R3** | Cả hai: `claim_next` + `run_once` (wrapper gọi `claim_next` + `complete`/`fail`) | Linh hoạt nhất; `run_once` dùng `claim_next` nội bộ | Phức tạp hơn một chút |

**Recommendation: R3** — `claim_next` là primitive, `run_once` là convenience. `run_once` thực hiện: `claim_next()` → nếu có job thì `job.complete()` (hoặc `fail` nếu panic) → trả kết quả.

### Skeleton cho R3

```rust
impl Queue {
    pub fn claim_next(&mut self) -> Option<Job> {
        // TODO: pop_front Pending, start(), return Some(job)
        // Nếu không có Pending job nào -> None
    }

    pub fn run_once(&mut self) -> Result<(), RunError> {
        // TODO: match claim_next() {
        //   Some(mut job) => job.complete().map_err(|e| RunError::JobFailed { job, error: e }),
        //   None => Err(RunError::NoPendingJobs),
        // }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum RunError {
    NoPendingJobs,
    JobFailed { job: Job, error: TransitionError },
}
```

### Hint ladder

1. **Kẹt ở "chỉ lấy Pending"**: dùng `iter_mut()` hoặc `iter()` tìm vị trí job `Pending` đầu tiên, sau đó `remove(index)` để lấy owned job. Hoặc dùng `drain_filter` (unstable) — không khuyến khích. Cách ổn: loop qua index, tìm `Pending`, `swap_remove` hoặc `remove`.
2. **Kẹt ở `start()` sau khi dequeue**: `let mut job = queue.jobs.remove(i); job.start()?; Ok(job)` — `start()` cần `&mut Job`, job đã owned nên OK.
3. **Kẹt ở `run_once` error handling**: `claim_next()` trả `Option<Job>`. Dùng `match` hoặc `ok_or(RunError::NoPendingJobs)`.
4. **Kẹt ở borrow checker**: `claim_next` cần `&mut self` vì mutate queue. Nếu dùng `iter()` trước rồi `remove()`, có thể bị `E0502` (borrow sống quá). Giải pháp: thu thập index trước, rồi `remove(index)`.

---

## 5. Definition of Done

- [ ] AC1–AC8 có test, `cargo test` xanh (45 + test mới)
- [ ] `cargo clippy --all-targets` sạch, `cargo fmt --check` sạch
- [ ] Không `unwrap()`/`expect()` trên production path
- [ ] `RunError` có `Debug, Clone, PartialEq`; giải thích được vì sao không `Copy`
- [ ] **Giải thích được**: tại sao `claim_next` trả `Option<Job>` owned, không phải `&Job` hay `Result`
- [ ] Quyết định R1/R2/R3 ghi vào `DECISIONS.md` (D18)
- [ ] Commit

---

## 6. Out of scope

- Retry policy (US sau)
- Priority queue
- Thread pool / `Arc<Mutex<Queue>>` / async
- `Display` cho `RunError` (US-6)

---

## 7. Decision gate — ĐÃ CHỐT (2026-12-22)

| # | Câu hỏi | **Quyết định** | Hệ quả |
|---|---|---|---|
| **DG-10** | Cung cấp API nào? | **R3** — `claim_next` primitive + `run_once` convenience | Linh hoạt nhất; `run_once` dùng `claim_next` nội bộ. Ghi là **D18** |
| **DG-11** | `run_once` có nhận closure callback? | **Không** — auto-complete | Giữ đơn giản; caller dùng `claim_next` nếu cần logic phức tạp. Ghi là **D19** |
| **DG-12** | `RunError::JobFailed` payload `TransitionError`? | **Có** | Caller biết chính xác lý do fail. Ghi là **D20** |

## 8. Clarifications (2026-12-22) — Bổ sung sau khi test-engineer phát hiện

| # | Vấn đề | **Quyết định** | Lý do |
|---|---|---|---|
| **C1** | `run_once` có làm `len()` giảm không? | **Có** — `run_once = claim_next() + complete()` ⇒ job rời queue ở cả success (Done bị drop) và failure (trả trong `JobFailed`). | D18/D20 + `Job: !Clone` (D6) ⇒ `JobFailed { job }` chỉ khả thi khi job đã move ra queue. §2.3 coi là text tiền-decision-gate. |
| **C2** | `RunError` derive gì? | Chỉ **`Debug`** (không `Clone`/`PartialEq`). | `RunError::JobFailed` chứa `Job`; `Job` cố ý không `Clone`/`PartialEq` (D6). Derive `Clone`/`PartialEq` sẽ không compile trừ khi supersede D6. |
| **C3** | `lib.rs` export `RunError`? | **Có** — thêm `RunError` vào `pub use queue::{...}`. | Cần cho crate root exhaustive match test. |
| **C4** | `JobFailed` có reachable qua public API không? | **Không** trong slice này. | `claim_next` chỉ trả job `Running`; `Running → Done` luôn thành công (US-4). Test `JobFailed` chỉ ở mức **contract shape** (payload `job` + `error`, Debug). Reachability thực tế thuộc US sau (closure executor). |

---

## 8. Ghi chú: QG-1 (Job id) và US-5

US-5 **không thêm `id`** cho `Job`. `claim_next` trả `Job` owned — caller đã có ownership, không cần `id` để tham chiếu. `id` chỉ cần khi phải *tìm* job trong queue từ bên ngoài (cancel, query) — chưa có story đòi.