# PROJECT_STATE — FerrisQueue

> Cập nhật lần cuối: **2026-12-11 00:41 (Asia/Saigon)**, phiên #1 — checkpoint cuối phiên.
> Mọi mục trong tài liệu này được đối chiếu với repository thật, không suy đoán từ hội thoại.
> Ký hiệu: **[C]** = confirmed (đã kiểm chứng bằng lệnh trên repo), **[A]** = assumption (chưa kiểm chứng được), **[?]** = unresolved question.

---

## 1. Project overview

**FerrisQueue** — Job Scheduler & Task Execution Engine viết bằng Rust, đồng thời là môi trường học tập có chủ đích.

Hai mục tiêu song song (theo `AGENTS.md` §1):

1. Xây dựng một job scheduler hoạt động được và maintainable.
2. Phát triển năng lực độc lập thiết kế / implement / debug / đánh giá phần mềm bằng Rust.

- Gốc repo: `/home/thanh-dinh/Documents/Rust/ferris-queue`
- Crate: `ferrisqueue/` — `edition = "2024"`, `[dependencies]` **rỗng** (chỉ `std`) **[C]**
- Toolchain: `cargo 1.100.1` / `rustc 1.100.1` **[C]**
- Người học: nền Java/C# mức khá, Rust vài ngày. Đây là **slice Rust đầu tiên tự viết** (không phải code mẫu).
- Nhịp: 1–2h/ngày.

---

## 2. Current milestone

**Milestone 1 — Job model & Queue mechanics.**
Trạng thái: slice 1 **accepted**; slice 2 **chưa bắt đầu**.

| Slice | Nội dung | Trạng thái |
|---|---|---|
| 1 | `Job` value + `JobState` enum | ✅ Accepted (8/8 test pass, clippy sạch) **[C]** |
| 2 | `Queue` + `enqueue(&mut self, Job) -> Result<(), QueueError>` + `QueueError::Full` | ⬜ Chưa bắt đầu |
| 3 | `dequeue() -> Option<Job>` | ⬜ Chưa bắt đầu |
| 4 | State transition (`Pending → Running → Done/Failed`) | ⬜ Chưa bắt đầu |

---

## 3. Verification snapshot **[C]**

Chạy tại thời điểm checkpoint, `PATH` có `~/.cargo/bin`:

| Lệnh | Kết quả |
|---|---|
| `cargo test` | **8 passed, 0 failed, 0 ignored**, 0 doc-test |
| `cargo clippy --all-targets` | sạch, **0 warning** |
| `cargo fmt --check` | ❌ **drift** — 3 vị trí: `JobState` enum, `Job` struct, thân `Job::new` |
| `wc -l ferrisqueue/src/lib.rs` | **148** dòng |

> Lưu ý vận hành: shell không login không có `cargo` trên `PATH`; cần `export PATH="$HOME/.cargo/bin:$PATH"`.

---

## 4. Completed features

### Slice 1 — `Job` value (accepted)

`ferrisqueue/src/lib.rs:1-24`

- `pub enum JobState { Pending, Running, Done, Failed }` với `#[derive(Debug, Clone, Copy, PartialEq)]`.
- `pub struct Job { name: String, state: JobState }` — **cả hai field private**.
- `impl Job`:
  - `pub fn new(name: &str) -> Self`
  - `pub fn name(&self) -> &str` (trả `self.name.as_str()`)
  - `pub fn state(&self) -> JobState` (trả bản copy)
- 8 test behavior-level trong `#[cfg(test)] mod tests` (`lib.rs:26-148`).

**8 test đã pass [C]:**

1. `new_job_starts_in_pending_state`
2. `new_job_exposes_the_name_it_was_created_with`
3. `job_name_preserves_unicode_text`
4. `job_name_is_kept_verbatim_without_trimming`
5. `job_accepts_and_keeps_an_empty_name`
6. `a_job_outlives_the_string_it_was_built_from`
7. `separately_created_jobs_keep_their_own_name_and_state`
8. `job_state_exposes_exactly_the_four_required_variants`

**Review độc lập (`code-reviewer`):** không có finding Critical/High, **không blocking**. Slice 1 accepted. 6 finding, 4 đã vá (F1, F3, F4, F6), 2 còn mở (F2, F5). Điểm mạnh được ghi nhận: ownership đúng ở chỗ khó nhất, không có getter kiểu `get_name()`, không clone phòng thủ, field private.

> **Assumption [A]:** nội dung chi tiết của 6 finding lấy từ báo cáo của `lead` trong phiên, không có file review artifact nào trong repo để đối chiếu lại. F2 và F5 thì **đã kiểm chứng trực tiếp** trên code hiện tại (xem §7).

---

## 5. In progress

**Không có.** Không có thay đổi source code nào đang dở dang tại thời điểm checkpoint.

---

## 6. Pending tasks

Thứ tự theo giá trị:

| # | Việc | Ai làm | Ghi chú |
|---|---|---|---|
| P1 | Thêm `#[derive(Debug)]` cho `Job` (finding **F2**) | Người học | Cần **trước** slice 2 để `Queue` derive được `Debug` |
| P2 | Chạy `cargo fmt` một lần trước commit (finding **F5**) | Người học | Drift đã xác nhận; không sửa tay từng dòng |
| P3 | Trả lời 3 câu hỏi kiểm tra hiểu biết của `code-reviewer` | Người học | (a) lifetime elision trên `name()`; (b) vì sao `&'a str` sẽ lan lifetime; (c) đánh đổi khi `Failed` cần mang dữ liệu |
| P4 | **Slice 2:** `Queue { .. }` + `enqueue(&mut self, Job) -> Result<(), QueueError>` + `QueueError::Full` | Người học implement, `test-engineer` viết test trước | Theo workflow reverse-TDD |
| P5 | Commit `ferrisqueue/` vào git | Người học | Xem rủi ro R1 — **không** để agent tự commit |

---

## 7. Known issues & risks

### R1 — 🔴 Crate chưa từng được commit (rủi ro cao nhất)

`git status` → `?? ferrisqueue/` **[C]**. Toàn bộ slice 1 (`lib.rs` 148 dòng + `Cargo.toml`) **không có lịch sử git**. `git log` chỉ có `cec9d7b Initial commit` và commit đó **không chứa** crate **[C]**.

Kèm theo cũng untracked: `AGENTS.md`, `.idea/`. `.gitignore` đang ở trạng thái `AM` (staged + có sửa đổi chưa stage) **[C]**.

→ Nếu ổ đĩa hỏng hoặc ai đó `rm -rf`, slice 1 mất trắng. Đây là việc người học cần xử lý sớm, không phải agent.

### R2 — `cargo fmt --check` drift (F5, Low) **[C]**

3 vị trí cần format lại. Không phải lỗi logic, nhưng sẽ làm CI/pre-commit fail sau này.

### R3 — `Job` thiếu `Debug` (F2, Low) **[C]**

`lib.rs:10` không có derive nào trên `Job`. Hệ quả trực tiếp: `Queue` (slice 2) không thể `#[derive(Debug)]` nếu chứa `Job`, và `assert_eq!` trên `Job` sẽ không in được giá trị khi fail.

### R4 — `Copy` trên `JobState` khoá hình dạng enum (D5)

Nếu slice 4 cần `Failed` mang `reason: String`, phải bỏ `Copy` và đổi return type của `state()`. Hướng thay thế: tách dữ liệu lỗi thành field riêng của `Job`. Đây là **điểm mở có chủ đích**, không phải bug.

### R5 — `docs/*.md` đang staged ở trạng thái rỗng

Trước checkpoint, cả 3 file `docs/*.md` là 0 byte và đã `git add` (`A`) **[C]**. Sau checkpoint chúng đã có nội dung nhưng **chưa** được stage lại — cần `git add` trước commit.

---

## 8. Technical constraints (tuần 1, D7)

- Chỉ `std`. Không thêm dependency nào.
- Không `async`, không runtime bất đồng bộ.
- Không `Arc` / `Rc` / `Mutex` / `RefCell`.
- Không `unwrap()` / `expect()` trên production path (trong test thì được).
- Nếu thấy cần những thứ trên ở giai đoạn này → đó là dấu hiệu **thiết kế ownership chưa rõ**, không phải thiếu công cụ.

Nguyên tắc: nếu một abstraction chưa giải thích được *vì sao cần*, thì chưa được thêm.

---

## 9. Unresolved questions **[?]**

1. **Ai sở hữu định danh job?** Slice 1 cố ý không có field `id` (D1). `Queue` ở slice 2 sẽ phải quyết: caller cấp id, hay `Queue` tự sinh? Chưa chốt.
2. **Validation tên job nằm ở đâu?** Hiện `Job::new` infallible và tên rỗng hợp lệ (D3, D4). Nếu sau này cần reject input, ràng buộc đó thuộc `Queue::enqueue` với `QueueError` — nhưng chưa có yêu cầu nào bắt buộc.
3. **`jenkins`-style hay channel-style queue?** Chưa bàn tới. Ảnh hưởng trực tiếp slice 3.

---

## 10. Next recommended action

> **Người học: bật một terminal trong `ferrisqueue/`, thêm `#[derive(Debug)]` cho `Job`, chạy `cargo fmt`, rồi `cargo test` + `cargo fmt --check` để tự xác nhận cả hai đều xanh. Sau đó commit slice 1 (kèm `docs/`) trước khi bắt đầu slice 2.**

Lý do thứ tự này: F2 và F5 đều là việc 5 phút, nhưng F2 là **điều kiện tiên quyết kỹ thuật** của `Queue` derive `Debug`, và R1 (chưa commit) nên được đóng lại trước khi thêm code mới — để slice 2 có baseline sạch mà quay về nếu cần.

Sau đó: `test-engineer` viết test cho `Queue` + `QueueError::Full`, `learning-mentor` giải thích `&mut self` và vì sao `enqueue` cần mutable borrow, rồi người học implement.

---

## 11. Cách kiểm chứng lại nhanh

```bash
export PATH="$HOME/.cargo/bin:$PATH"
cd ferrisqueue
cargo test                  # mong đợi: 8 passed (sau slice 2 sẽ tăng)
cargo clippy --all-targets  # mong đợi: sạch
cargo fmt --check           # mong đợi: không output (hiện đang drift)
git status                  # mong đợi: ferrisqueue/ tracked sau khi commit
```
