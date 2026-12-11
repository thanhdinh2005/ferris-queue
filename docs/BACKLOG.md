# BACKLOG — FerrisQueue

> Đơn vị công việc là **User Story (US)**, không phải "slice kỹ thuật".
> Slice là cách AI chia việc; US là đơn vị giá trị mà người vận hành hệ thống quan tâm.
> Mỗi US có spec riêng trong `docs/us/` khi bắt đầu.

---

## 1. Cách dùng tài liệu này

| Bước | Việc | Ai |
|---|---|---|
| 1 | Chọn US kế tiếp (theo thứ tự dưới đây trừ khi có lý do đổi) | Người học |
| 2 | Tạo `docs/us/US-xx-<slug>.md` từ template §4 | `lead` |
| 3 | Chốt **decision gate** của US (kiến trúc) | Người học |
| 4 | Viết test từ AC | `test-engineer` |
| 5 | Đưa skeleton + trade-off (2–3 hướng) | `lead` |
| 6 | Implement production code | **Người học** |
| 7 | Chạy `cargo test`, báo output thật | `lead` |
| 8 | Review độc lập | `code-reviewer` |
| 9 | Ghi state + quyết định | `project-archivist` |

**Luật:** 1 US = 1 phiên = 1 commit. Không bắt đầu US mới khi US hiện tại chưa **Accepted**.

> **Trạng thái tuân thủ (2026-12-11):** US-2 đã **Accepted** (review + test xanh) nhưng **chưa commit** — `HEAD` vẫn là slice 1. Đây là ngoại lệ đang mở (risk R6 trong `PROJECT_STATE.md`) và phải đóng **trước** khi mở US-3.

---

## 2. Milestone & User Story

### Milestone 1 — Job model & Queue mechanics

| US | Story (rút gọn) | Deliverable | Khái niệm mới | Trạng thái |
|---|---|---|---|---|
| **US-1** | Tạo job có tên, trạng thái ban đầu `Pending` | `Job`, `JobState` | value vs reference, move, enum vs `bool` flags | ✅ **Accepted** (2026-12-11, 8 test) |
| **US-2** | Đưa job vào queue có sức chứa; queue đầy thì **báo lỗi, không mất job** | `Queue`, `enqueue`, `QueueError` | `&mut self`, `Result`, custom error enum, invariant | ✅ **Accepted** (2026-12-11, 13 test; 0 blocking) |
| **US-3** | Lấy job ra theo **FIFO**; biết khi queue rỗng | `dequeue`, `len`, `is_empty` | `Option` vs `Result`, move khỏi collection | ⬜ **Spec đang được soạn** |
| **US-4** | Đánh dấu job **start / complete / fail**; từ chối chuyển trạng thái sai | `start`, `complete`, `fail`, `TransitionError` | state machine, `match` exhaustive, error taxonomy | ⬜ Chưa có spec |

### Milestone 2 — Điều khiển vòng đời

| US | Story (rút gọn) | Deliverable | Khái niệm mới | Trạng thái |
|---|---|---|---|---|
| **US-5** | Queue **tự lấy job kế tiếp và chạy một lượt** (chưa cần thread) | `run_once` / `claim_next` | borrow splitting, owned vs borrowed return | ⬜ |
| **US-6** | **Quan sát** queue qua text để debug | `impl Display`, `Debug` | `trait Display`, `impl Trait for Type` | ⬜ |

### Later — chưa lên lịch (cố ý)

| Ý tưởng | Vì sao defer |
|---|---|
| Retry policy (`attempts`, `max_attempts`) | Cần US-4 xong mới có ý nghĩa |
| Priority queue | Cần `Ord`/`PartialOrd`; thay đổi `Queue` internals — làm sau khi FIFO ổn định |
| Worker thread + `Arc<Mutex<Queue>>` | Che lấp bài học ownership; chỉ có nghĩa sau khi ownership đã chắc |
| Persistence / serialization | Cần dependency ngoài — trái D7 hiện hành |
| `Job` id / cancellation | Chưa US nào **cần** tham chiếu job từ ngoài queue. Nhưng từ US-2, giới hạn quan sát identity đã có bằng chứng (R7) ⇒ đây là ứng viên **xét trước US-3**, không phải phát minh id trước story |

---

## 3. Câu hỏi treo toàn project

| # | Câu hỏi | Trạng thái | Ai chốt |
|---|---|---|---|
| QG-1 | Ai sở hữu định danh job? | ⚠️ **Xét lại trước US-3.** Phiên #1 ghi "chưa cần"; sau US-2 đã có **bằng chứng quan sát được**: bộ test không phân biệt được "job gốc" với "job dựng lại giống hệt" (risk R7; mutation testing xác nhận mutant dựng lại job **sống**) | Người học |
| QG-2 | Validation tên job nằm ở đâu? | Deferred — `Job::new` infallible (D3/D4); nếu cần thì thuộc `Queue::enqueue` | Người học |
| QG-3 | `jenkins`-style (queue điều khiển trạng thái) hay channel-style (job tự chạy)? | **US-5 sẽ tự trả lời** | Người học |
| QG-4 | Khi nào tách `src/job.rs` / `src/queue.rs`? | 🔴 **Ngưỡng đã bị vượt:** `lib.rs` = 565 dòng > ~250. Đề xuất tách làm **bước 0 của US-3** (thuần cơ học, không đổi hành vi) | `lead` đề xuất, người học quyết |

---

## 4. Template spec US

```
# US-xx — <tên>

## 1. Story & Acceptance Criteria
   (Given/When/Then, kiểm chứng được, gồm edge case)

## 2. Kiến trúc
   - Types & chữ ký dự kiến
   - Ownership map: ai sở hữu gì, cái gì được move, cái gì borrow
   - Error taxonomy
   - Vị trí đặt invariant
   - Module layout

## 3. Khái niệm Rust xuất hiện lần đầu
   (kèm chỗ tra cứu — không giảng lại cái đã học)

## 4. Instruction — 2–3 hướng triển khai + trade-off
   (người học chọn; không có code thân hàm)

## 5. Definition of Done
   (không chỉ "test xanh": hiểu + giải thích được + docs + commit)

## 6. Out of scope
```

---

## 5. Definition of Ready / Done

**Ready** (một US chỉ được bắt đầu khi):
- Story nêu được *giá trị* cho người vận hành, không phải tên hàm.
- AC kiểm chứng được bằng test, không phải "hoạt động đúng".
- **Decision gate** của US đã chốt (kiến trúc) — nếu chưa, test sẽ đóng băng một lựa chọn mà người học chưa chọn.
- Out of scope đã ghi.

**Done** (US chỉ được coi là Accepted khi **tất cả** đúng):
- [ ] Toàn bộ AC có test, `cargo test` xanh (output thật, không suy đoán).
- [ ] `cargo clippy --all-targets` sạch, `cargo fmt --check` sạch.
- [ ] Không có `unwrap()`/`expect()` trên production path; không thêm dependency (D7).
- [ ] Không derive theo phản xạ (mỗi derive mới phải giải thích được).
- [ ] **Người học giải thích được bằng lời** ownership của từng hàm mới — không chỉ "nó chạy".
- [ ] Quyết định kiến trúc của US đã ghi vào `DECISIONS.md`.
- [ ] `project-archivist` đã cập nhật `PROJECT_STATE.md` + `SESSION_LOG.md`.
- [ ] Đã commit.
