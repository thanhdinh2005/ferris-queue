# PROJECT_STATE — FerrisQueue

> Cập nhật lần cuối: **2026-12-11 12:30 (Asia/Saigon)**, phiên #2 — checkpoint sau khi **US-2 accepted**.
> Mọi mục trong tài liệu này được đối chiếu với repository thật, không suy đoán từ hội thoại.
> Ký hiệu: **[C]** = confirmed (đã kiểm chứng bằng lệnh trên repo) · **[A]** = assumption (chưa kiểm chứng được) · **[?]** = unresolved question.
> Từ phiên #2, đơn vị công việc là **US** (User Story). Các mục cũ gọi là "slice": **slice 1 = US-1**, **slice 2 = US-2**.

---

## 1. Project overview

**FerrisQueue** — Job Scheduler & Task Execution Engine viết bằng Rust, đồng thời là môi trường học tập có chủ đích.

Hai mục tiêu song song (theo `AGENTS.md` §1):

1. Xây dựng một job scheduler hoạt động được và maintainable.
2. Phát triển năng lực độc lập thiết kế / implement / debug / đánh giá phần mềm bằng Rust.

- Gốc repo: `/home/thanh-dinh/Documents/Rust/ferris-queue`
- Crate: `ferrisqueue/` — `edition = "2024"`, `[dependencies]` **rỗng** (chỉ `std`) **[C]**
- Toolchain: `rustc 1.100.1` / `cargo 1.100.1` **[C]**
- Người học: nền Java/C# mức khá, Rust vài ngày. Nhịp 1–2h/ngày.
- **Crate đã có lịch sử git** từ `06ed434 feat: Job model and state enum (slice 1)` **[C]** — rủi ro "mất trắng" của phiên #1 đã đóng (xem §7).

---

## 2. Current milestone

**Milestone 1 — Job model & Queue mechanics.**

| US | Nội dung | Trạng thái |
|---|---|---|
| **US-1** | `Job` value + `JobState` enum | ✅ **Accepted** (8 test) **[C]** |
| **US-2** | `Queue` + `enqueue` + `QueueError::Full` | ✅ **Accepted** (13 test; review: 0 blocking) **[C]** |
| **US-3** | `dequeue() -> Option<Job>` | ⬜ Spec đang được soạn |
| **US-4** | State transition (`Pending → Running → Done/Failed`) | ⬜ Chưa có spec |

Tổng: **21 test pass**. Milestone 1 hoàn thành 2/4 US.

---

## 3. Verification snapshot **[C]**

Chạy tại thời điểm checkpoint (2026-12-11 12:30), `PATH` có `~/.cargo/bin`:

| Lệnh | Kết quả |
|---|---|
| `cargo test` | **21 passed, 0 failed, 0 ignored**, 0 doc-test (8 US-1 + 13 US-2) |
| `cargo clippy --all-targets` | sạch, **0 warning** |
| `cargo fmt --check` | sạch (exit 0, không output) |
| `wc -l ferrisqueue/src/lib.rs` | **565** dòng — production **75** dòng (dòng 1–75), test **489** dòng (dòng 77–565) |

> Lưu ý vận hành: shell không login không có `cargo` trên `PATH`; cần `export PATH="$HOME/.cargo/bin:$PATH"`.
> So với phiên #1: 148 dòng / 8 test đã thành 565 dòng / 21 test. **Không** có thay đổi source nào ngoài `lib.rs`.

---

## 4. Completed features

### US-1 — `Job` value (accepted)

`ferrisqueue/src/lib.rs:9-38`

- `pub enum JobState { Pending, Running, Done, Failed }` với `#[derive(Debug, Clone, Copy, PartialEq)]`.
- `pub struct Job { name: String, state: JobState }` — field private, `#[derive(Debug)]`.
- `impl Job`: `new(&str) -> Self`, `name(&self) -> &str`, `state(&self) -> JobState`.
- 8 test behavior-level trong `mod tests` (`lib.rs:77-199`).

Tên 8 test (đầy đủ trong `SESSION_LOG.md` phiên #1): `new_job_starts_in_pending_state`, `new_job_exposes_the_name_it_was_created_with`, `job_name_preserves_unicode_text`, `job_name_is_kept_verbatim_without_trimming`, `job_accepts_and_keeps_an_empty_name`, `a_job_outlives_the_string_it_was_built_from`, `separately_created_jobs_keep_their_own_name_and_state`, `job_state_exposes_exactly_the_four_required_variants`.

**Review độc lập (`code-reviewer`):** không finding Critical/High, không blocking. 6 finding; tại checkpoint phiên #2 cả 6 đã đóng (F1 vá test, F2 `Debug` đã thêm, F3/F4 dọn scaffolding, F5 `cargo fmt` sạch, F6 vá test tautology). *Số F ở đây là của phiên #1 — US-2 có bộ F-numbering riêng, xem mục US-2 §4.*

### US-2 — `Queue` có sức chứa + `enqueue` (accepted 2026-12-11)

`ferrisqueue/src/lib.rs:40-75` (production), `lib.rs:201-565` (test, `mod queue_tests`)

- `pub struct Queue { jobs: VecDeque<Job>, capacity: usize }`, `#[derive(Debug)]`, **cả hai field private**.
- `pub enum QueueError { Full { rejected: Job } }`, `#[derive(Debug)]` — không `PartialEq` (xem D9).
- `impl Queue`: `new(capacity: usize) -> Self` (dùng `VecDeque::new()`, **không** `with_capacity`), `capacity(&self) -> usize`, `len(&self) -> usize`, `is_empty(&self) -> bool`, `enqueue(&mut self, job: Job) -> Result<(), QueueError>`.
- Guard: `if self.len() >= self.capacity()` → `Err(QueueError::Full { rejected: job })`, ngược lại `push_back(job)` + `Ok(())`. **Không có phép cộng** trên `usize` ⇒ không có lớp lỗi overflow.
- Module doc (`lib.rs:1-5`) đã mô tả US-1 + US-2 (thay cho "Slice 1").

**13 test US-2 [C]:** `new_queue_is_empty_and_reports_the_declared_capacity`, `capacity_is_reported_verbatim_for_every_declared_value`, `enqueue_with_spare_capacity_succeeds_and_grows_len_by_one`, `every_successful_enqueue_grows_len_by_exactly_one`, `enqueue_into_a_full_queue_is_rejected_without_changing_len`, `zero_capacity_queue_rejects_every_enqueue_and_stays_empty`, `single_slot_queue_accepts_one_job_and_rejects_the_next`, `queue_that_rejected_a_job_keeps_rejecting_and_stays_at_capacity`, `rejected_job_is_handed_back_intact_in_the_error`, `job_rejected_by_a_zero_capacity_queue_is_also_handed_back`, `queue_renders_through_the_debug_trait`, `debug_output_reflects_the_queue_contents`, `queues_with_the_same_capacity_do_not_share_state`.

**Review độc lập (`code-reviewer`):** **0 blocking issue**, 6 finding — tất cả mức **Low**. Xác nhận thêm: invariant `jobs.len() <= capacity` giữ đúng ở **một** cửa duy nhất, đúng với capacity `0`, `1`, `usize::MAX` và khi gọi lặp; `&mut self` dùng đúng; không clone / không `&Job` / không borrow sống quá move; `Result` + `#[must_use]` chặn "mất job im lặng" ở hai lớp; `capacity()` phải là method, field `pub` sẽ phá invariant.

Trạng thái 6 finding:

| # | Sev | Nội dung | Trạng thái |
|---|---|---|---|
| F1 | Low | Module doc còn nói "Slice 1" | ✅ Đã sửa (`lib.rs:1-5`) **[C]** |
| F1b | Low | `enqueue` thiếu doc `# Errors` nêu contract "job được trả về" | ⬜ **Mở** — người học tự viết |
| F2 | Low | Comment AC7 hứa "identity" trong khi chỉ quan sát được name + state | ✅ Đã sửa (`lib.rs:485-487` nói rõ scope limit) **[C]** |
| F3 | Low | Thiếu 2 test rẻ: `Debug` rỗng ≠ có job; hai `Queue` độc lập | ✅ Đã sửa → `debug_output_reflects_the_queue_contents`, `queues_with_the_same_capacity_do_not_share_state` **[C]** |
| F4 | Low | Field private `capacity` trùng tên `VecDeque::capacity()` — footgun **đã gây bug thật** | ⬜ **Deferred sang US-3** (đổi `max_jobs`) |
| F5 | Low | `impl Queue` thiếu dòng trống giữa các method | ⬜ **Mở** — nit, tuỳ người học **[C]** (`lib.rs:51-75`) |
| F6 | Low | `DECISIONS.md` thiếu D9–D11 | ✅ Đã ghi (D9, D10, D11) |

---

## 5. In progress

**Không có việc implement nào đang dở.** US-2 code đã hoàn chỉnh và xanh.

⚠️ Nhưng **US-2 chưa được commit** — xem risk **R6**.

---

## 6. Pending tasks

Thứ tự theo giá trị:

| # | Việc | Ai làm | Ghi chú |
|---|---|---|---|
| P6 | **Commit US-2** (`lib.rs` + `docs/`) | Người học | R6. Không để agent tự commit |
| P7 | Doc `# Errors` cho `enqueue` (F1b) | Người học | Bài tập diễn đạt contract bằng lời |
| P8 | Dòng trống giữa các method trong `impl Queue` (F5) | Người học | Nit |
| P9 | Đổi tên field `capacity` → `max_jobs` | Người học, ở US-3 | F4. Rẻ vì field private, test không phụ thuộc |
| P10 | **US-3:** `dequeue() -> Option<Job>` + FIFO | `test-engineer` viết test trước | Spec đang soạn. Trước đó cần: tách module (QG-4) và quyết QG-1 |
| P3 | Trả lời 3 câu hỏi kiểm tra hiểu biết của `code-reviewer` (từ phiên #1) | Người học | Vẫn mở — xem `SESSION_LOG.md` phiên #1 |

---

## 7. Known issues & risks

### Đã đóng trong phiên #2

| ID | Rủi ro cũ | Cách đóng |
|---|---|---|
| R1 | Crate chưa từng được commit | ✅ Đóng — `06ed434` chứa `ferrisqueue/` + `docs/` (10 file, 1004 dòng) **[C]** |
| R2 | `cargo fmt --check` drift | ✅ Đóng — hiện sạch (exit 0) **[C]** |
| R3 | `Job` thiếu `Debug` | ✅ Đóng — `#[derive(Debug)]` tại `lib.rs:17` **[C]** |
| R5 | `docs/*.md` staged rỗng, chưa re-stage | ✅ Đóng — cả 5 file `docs/` đã tracked và có nội dung trong `06ed434` **[C]** |

### R4 — `Copy` trên `JobState` khoá hình dạng enum (D5) · 🟡 còn đúng **[C]**

Vẫn `#[derive(Debug, Clone, Copy, PartialEq)]` (`lib.rs:9`). Nếu US-4 cần `Failed { reason: String }` → mất `Copy` → `fn state(&self) -> JobState` không còn compile, phải đổi return type. Hướng thay thế đã ghi ở D5. Điểm mở có chủ đích, không phải bug.

### R6 — 🟠 US-2 chưa được commit, trong khi đã accepted

`git status` → ` M ferrisqueue/src/lib.rs` (+408/−3) và ` M docs/us/US-02-enqueue.md` **[C]**. Nghĩa là **acceptance của US-2 chỉ tồn tại trong working tree**: `HEAD` vẫn là slice 1 (160 dòng, 8 test). `BACKLOG.md` §5 yêu cầu "Đã commit" là một điều kiện Done — điều kiện này **chưa** đạt.

Ngoài ra `?? AGENTS.md` vẫn untracked (đã untracked từ phiên #1) **[C]**, và `.editorconfig` / `.gitignore` đang có sửa đổi chưa commit.

→ Việc của người học, và nên làm **trước** khi bắt đầu US-3 để baseline còn quay về được.

### R7 — 🟠 Giới hạn quan sát identity: test không phân biệt được "job gốc" vs "job dựng lại"

Bộ test US-2 chỉ chứng minh được **giá trị** của job sống sót qua lần bị từ chối (`name()`, `state()`), **không** chứng minh được *đúng instance đó* đang nằm trong queue **[C]** (`lib.rs:465-499` tự ghi rõ).

Nguyên nhân: `Job` không có `id` (D1), `enqueue` nhận `job` **by move** (caller mất handle), `QueueError` không `PartialEq` (D9) ⇒ không còn kênh nào để so identity; `ptr::eq` cũng không dùng được. Đã xác nhận bằng mutation testing: mutant "dựng lại job từ `name()` thay vì trả job gốc" **sống** (**[A]**, chạy trên bản copy đã xoá).

Đây không phải test yếu cần vá ngay — đây là **chân trời quan sát** của API hiện tại. Nó chặn giá trị của test US-3 (`dequeue` trả `Option<Job>` sẽ hỏi "job nào"), nên QG-1 cần được xét **trước** US-3.

---

## 8. Technical constraints (tuần 1, D7)

- Chỉ `std`. Không thêm dependency nào. **[C]** `[dependencies]` vẫn rỗng.
- Không `async`, không runtime bất đồng bộ.
- Không `Arc` / `Rc` / `Mutex` / `RefCell`.
- Không `unwrap()` / `expect()` trên production path (trong test thì được). **[C]** production code hiện không có `unwrap`/`expect`.
- Nếu thấy cần những thứ trên ở giai đoạn này → đó là dấu hiệu **thiết kế ownership chưa rõ**, không phải thiếu công cụ.

Nguyên tắc: nếu một abstraction chưa giải thích được *vì sao cần*, thì chưa được thêm.

---

## 9. Unresolved questions **[?]**

1. **QG-1 — Ai sở hữu định danh job?** *Đã đổi trạng thái:* phiên #1 ghi "chưa cần". Sau US-2, R7 cho thấy **đã có nhu cầu quan sát thật** (test không phân biệt được instance). Nên xét lại **trước US-3**, vì `dequeue` sẽ hỏi đúng câu "job nào". Chưa chốt.
2. **QG-2 — Validation tên job nằm ở đâu?** Vẫn deferred: `Job::new` infallible (D3/D4); nếu cần thì thuộc `Queue::enqueue` với `QueueError`. Chưa có yêu cầu.
3. **QG-3 — `jenkins`-style hay channel-style?** Chưa bàn tới; US-5 sẽ tự trả lời. Ảnh hưởng US-3.
4. **QG-4 — Tách `src/job.rs` + `src/queue.rs`?** **Ngưỡng ~250 dòng đã bị vượt** (565 dòng **[C]**). Đề xuất: tách thành bước đầu US-3 (thuần cơ học, không đổi hành vi, không đổi chữ ký công khai). `lead` đề xuất, người học quyết.

---

## 10. Next recommended action

> **Người học: `git add` + commit US-2 trước (đóng R6), rồi chốt QG-1 — cụ thể là trả lời: "US-3 có cần phân biệt *job nào* hay chỉ cần *một* job?" Nếu cần, đó là lúc quyết `Job` có `id` (supersede D1) hoặc chấp nhận giới hạn bằng văn bản. Sau đó mới mở US-3, với bước 0 là tách `src/job.rs` + `src/queue.rs`.**

Lý do thứ tự:

1. **Commit trước** — acceptance chỉ nằm trong working tree (R6); nếu US-3 làm hỏng gì thì mất baseline sạch để so.
2. **QG-1 trước US-3** — `dequeue` là API đầu tiên trả job ra ngoài; trả lời "job nào" muộn hơn sẽ phải sửa cả test lẫn `Job` cùng lúc (D1 + D6 + D9 liên quan nhau).
3. **Module split trước khi thêm code** — 565 dòng, gấp đôi ngưỡng QG-4; tách khi còn ít thay đổi rẻ hơn nhiều so với tách sau khi thêm `dequeue`.

Việc nhỏ làm kèm (không chặn): doc `# Errors` cho `enqueue` (F1b), dòng trống trong `impl Queue` (F5), đổi `capacity` → `max_jobs` (F4, tự nhiên rơi vào US-3).

---

## 11. Cách kiểm chứng lại nhanh

```bash
export PATH="$HOME/.cargo/bin:$PATH"
cd ferrisqueue
cargo test                  # mong đợi: 21 passed (US-1: 8, US-2: 13)
cargo clippy --all-targets  # mong đợi: sạch
cargo fmt --check           # mong đợi: không output
wc -l src/lib.rs            # mong đợi: 565 (production ~75)
git status                  # mong đợi sau commit US-2: sạch, trừ AGENTS.md
```
