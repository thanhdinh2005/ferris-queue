# US-04 — State Transition (start / complete / fail)

> Trạng thái: **spec sẵn sàng, chưa bắt đầu**. Decision gate (§7) phải chốt trước khi `test-engineer` viết test.
> Phụ thuộc: US-1 (Job/JobState), US-3 (dequeue trả Job owned). Chặn: US-5 (run_once cần transition).

---

## 1. Story & Acceptance Criteria

**Story.** Là người vận hành FerrisQueue, tôi muốn **đánh dấu vòng đời job** (bắt đầu chạy, hoàn thành, thất bại) và được **từ chối các chuyển trạng thái không hợp lệ** — để trạng thái job luôn phản ánh đúng thực tế và không bao giờ vào trạng thái vô nghĩa.

### AC

| # | Given | When | Then |
|---|---|---|---|
| AC1 | job mới (`Pending`) | `start()` | `Ok(())`, `state() == Running` |
| AC2 | job đang `Running` | `complete()` | `Ok(())`, `state() == Done` |
| AC3 | job đang `Running` | `fail()` | `Ok(())`, `state() == Failed` |
| AC4 | job `Pending` | `complete()` hoặc `fail()` | `Err(TransitionError::InvalidTransition)` — không được bỏ qua `Running` |
| AC5 | job `Done` | `start()` / `complete()` / `fail()` | `Err(TransitionError::InvalidTransition)` — trạng thái terminal không thể chuyển |
| AC6 | job `Failed` | `start()` / `complete()` / `fail()` | `Err(TransitionError::InvalidTransition)` — trạng thái terminal không thể chuyển |
| AC7 | job `Running` | `start()` | `Err(TransitionError::InvalidTransition)` — đã chạy không thể chạy lại |
| AC8 | job `Pending` | `start()` → `fail()` | `Ok(())`, `state() == Failed` (cho phép Running → Failed) |
| AC9 | job `Pending` | `start()` → `complete()` | `Ok(())`, `state() == Done` |
| AC10 | — | transition hợp lệ | `state()` trả trạng thái mới, **job giữ nguyên `name()`** |

> **Giới hạn quan sát:** transition chỉ quan sát được qua `state()` và `name()`. `Job` chưa có `id` (QG-1). Đừng thêm `id` ở US này — US-5 sẽ quy định nếu cần.

---

## 2. Kiến trúc

### 2.1 Types & chữ ký dự kiến

```rust
// Trong job.rs (mở rộng Job)
pub enum TransitionError {
    InvalidTransition { from: JobState, to: JobState },
}

impl Job {
    pub fn start(&mut self) -> Result<(), TransitionError>;
    pub fn complete(&mut self) -> Result<(), TransitionError>;
    pub fn fail(&mut self) -> Result<(), TransitionError>;
}
```

### 2.2 Ownership map

| Hàm | Nhận | Trả | Hệ quả |
|---|---|---|---|
| `start(&mut self)` | exclusive borrow `Job` | `Result<(), TransitionError>` | Mutate state in-place, caller giữ ownership |
| `complete(&mut self)` | exclusive borrow `Job` | `Result<(), TransitionError>` | Mutate state in-place |
| `fail(&mut self)` | exclusive borrow `Job` | `Result<(), TransitionError>` | Mutate state in-place |

- `&mut self` đúng: transition **thay đổi** state nội bộ
- Không move `Job` — caller giữ ownership, chỉ mutate

### 2.3 State machine (invariant)

```
Pending ──start()──► Running ──complete()──► Done (terminal)
                      │
                      └──fail()──► Failed (terminal)

Terminal states: Done, Failed — KHÔNG có transition ra ngoài
Invalid transitions: mọi thứ không trong sơ đồ trên
```

Invariant: **state luôn là một trong 4 variant hợp lệ, và transition chỉ được theo mũi tên.**

### 2.4 Error taxonomy

`TransitionError` là **domain error enum**:

```rust
#[derive(Debug, Clone, PartialEq)]
pub enum TransitionError {
    InvalidTransition { from: JobState, to: JobState },
}
```

- Payload chứa `from` và `to` để caller/log biết chính xác cái gì sai
- `PartialEq` để test `assert_eq!` được (khác `QueueError` chứa `Job` không `PartialEq`)
- `Display` + `std::error::Error` để **US-6** — đừng làm trước

### 2.5 Module layout

- `TransitionError` định nghĩa trong **`job.rs`** (gần `JobState` và `Job`)
- Method `start/complete/fail` trong `impl Job` (trong `job.rs`)
- Test trong `job.rs` module `tests` (US-1) hoặc module mới `transition_tests`

---

## 3. Khái niệm Rust xuất hiện lần đầu

| Khái niệm | Vì sao ở US này | Tra |
|---|---|---|
| State machine bằng `match` exhaustive | Compiler bắt xử lý hết variant; thêm variant mới = compile error tại mọi `match` | TRPL ch.6.2, ch.18 |
| `&mut self` mutate in-place | Không move ownership, chỉ sửa state — khác `enqueue`/`dequeue` | TRPL ch.4.2 |
| Error enum payload có data (`from`, `to`) | Domain error mang ngữ cảnh, không chỉ "sai" | TRPL ch.9.3 |
| `PartialEq` trên error enum | Test `assert_eq!(err, TransitionError::InvalidTransition { ... })` | TRPL ch.5.2 |

---

## 4. Instruction — 3 hướng triển khai

### Decision gate: `TransitionError` payload

| Hướng | Payload | Được | Mất |
|---|---|---|---|
| **T1** | `InvalidTransition { from: JobState, to: JobState }` | Chi tiết, test `assert_eq!` được, log đầy đủ | Payload lớn hơn (2 `JobState`) |
| **T2** | `InvalidTransition { from: JobState }` (to ngầm hiểu từ method) | Nhẹ hơn | Mất thông tin `to` trong error — caller khó log đầy đủ |
| **T3** | `InvalidTransition` (rỗng) | Nhẹ nhất | **Mất ngữ cảnh** — caller không biết từ đâu sang đâu; test yếu |

**Recommendation: T1** — payload đầy đủ, `PartialEq` được, test `assert_eq!` gọn.

### Skeleton (chữ ký, không thân hàm)

Trong `job.rs`:

```rust
#[derive(Debug, Clone, PartialEq)]
pub enum TransitionError {
    InvalidTransition { from: JobState, to: JobState },
}

impl Job {
    pub fn start(&mut self) -> Result<(), TransitionError>;
    pub fn complete(&mut self) -> Result<(), TransitionError>;
    pub fn fail(&mut self) -> Result<(), TransitionError>;
}
```

### Hint ladder (chỉ mở khi kẹt)

1. **Kẹt ở `match` exhaustive**: viết `match self.state { Pending => ..., Running => ..., Done => ..., Failed => ... }` — compiler báo nếu thiếu variant. Đừng dùng `_` wildcard nếu muốn compile-time safety.
2. **Kẹt ở `Result` return**: nhớ `Ok(())` khi thành công, `Err(TransitionError::InvalidTransition { from, to })` khi sai. `from = self.state` (trước khi đổi), `to` = trạng thái đích.
3. **Kẹt ở `&mut self`**: method nhận `&mut self` vì nó **mutate** `self.state`. Nếu nhận `&self` thì không gán được `self.state = ...`.
4. **Kẹt ở test `assert_eq!` trên error**: cần `TransitionError: PartialEq` (derive). `JobState` đã `PartialEq`.

---

## 5. Definition of Done

- [ ] AC1–AC10 có test, `cargo test` xanh (30 + test mới)
- [ ] `cargo clippy --all-targets` sạch, `cargo fmt --check` sạch
- [ ] Không `unwrap()`/`expect()` trên production path
- [ ] `TransitionError` có `Debug, Clone, PartialEq`; giải thích được vì sao không cần `Copy`
- [ ] **Giải thích được**: tại sao `start/complete/fail` nhận `&mut self` chứ không move `Job`
- [ ] Quyết định T1 ghi vào `DECISIONS.md` (D15)
- [ ] Commit

---

## 6. Out of scope

`id` cho Job (QG-1), retry policy, priority, `Display`/`Error` trait cho `TransitionError` (US-6), thread/`Arc`/`Mutex`.

---

## 7. Decision gate — ĐÃ CHỐT (2026-12-15)

| # | Câu hỏi | **Quyết định** | Hệ quả |
|---|---|---|---|
| **DG-7** | `TransitionError` payload? | **T1** — `InvalidTransition { from: JobState, to: JobState }` | Đầy đủ ngữ cảnh, `PartialEq` được, test `assert_eq!` gọn. Ghi là **D15** |
| **DG-8** | Nơi định nghĩa `TransitionError`? | **`job.rs`** — domain của `Job`, gần `JobState`. Ghi là **D16** |
| **DG-9** | Test đặt ở đâu? | **Module mới `transition_tests` trong `job.rs`** — tách biệt US-1. Ghi là **D17** |

---

## 8. Ghi chú: QG-1 (Job id) và US-4

US-4 **không thêm `id`** cho `Job`. Lý do:
- Transition chỉ cần `&mut self` trên `Job` — caller đã có ownership qua `dequeue()` hoặc tạo mới
- `id` chỉ cần khi phải tham chiếu job **từ ngoài** (cancel, query, update tại chỗ) — US-5/6 sẽ quy định nếu cần
- Giữ `Job` đơn giản, không phát minh field trước khi có story đòi