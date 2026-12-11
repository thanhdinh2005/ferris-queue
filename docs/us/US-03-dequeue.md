# US-03 — Lấy job ra khỏi queue theo FIFO

> Trạng thái: **spec sẵn sàng**. Prerequisite: commit US-2 trước (R6 — hiện US-2 chỉ tồn tại trong working tree).
> Phụ thuộc: US-2. Chặn: US-4 (transition cần lấy được job ra để đổi trạng thái).

---

## 1. Story & Acceptance Criteria

**Story.** Là người vận hành FerrisQueue, tôi muốn lấy job ra khỏi queue **theo đúng thứ tự đã đưa vào (FIFO)**, và biết rõ khi queue rỗng — để job được xử lý công bằng, không bị bỏ sót và không bị xử lý hai lần.

### AC

| # | Given | When | Then |
|---|---|---|---|
| AC1 | queue rỗng | `dequeue()` | `None`; `len()` vẫn `0`; không panic |
| AC2 | vừa enqueue `"a"` rồi `"b"` | `dequeue()` lần 1 | `Some(job)` với `name() == "a"`; `len() == 1` |
| AC3 | tiếp AC2 | `dequeue()` lần 2 | `Some(job)` với `name() == "b"`; `len() == 0` |
| AC4 | tiếp AC3 | `dequeue()` lần 3 | `None` (rỗng), không panic |
| AC5 | enqueue 5 job tên khác nhau `j1..j5` | `dequeue()` 5 lần | thứ tự trả ra đúng `j1, j2, j3, j4, j5` |
| AC6 | queue `capacity = 0` | `dequeue()` | `None`, `len() == 0` |
| AC7 | queue `capacity = 1` đang đầy | `dequeue()` rồi `enqueue(job)` | `dequeue` trả `Some`, và `enqueue` sau đó **thành công** (`len() == 1`) — slot được trả lại |
| AC8 | job tên unicode vừa enqueue | `dequeue()` | `name()` verbatim, `state()` vẫn `Pending` |
| AC9 | enqueue `"a"`, `"b"`; dequeue 1 lần; enqueue `"c"` | dequeue 2 lần tiếp | `"b"` rồi `"c"` — thứ tự FIFO không bị phá bởi enqueue xen kẽ |

> **Giới hạn quan sát — phải trung thực trong test:** FIFO chỉ kiểm chứng được khi **tên khác nhau**. Hai job cùng tên là không phân biệt được, vì `Job` chưa có `id` (QG-1). Đừng viết test dùng hai job trùng tên rồi giả vờ kiểm chứng được thứ tự.

---

## 2. Kiến trúc

### 2.1 Chữ ký dự kiến

```rust
impl Queue {
    pub fn dequeue(&mut self) -> Option<Job>;
}
```

Không thêm gì khác. **Không** `peek()`/`front()`/`iter()` (xem DG-5).

### 2.2 Ownership map

| Hàm | Nhận | Trả | Hệ quả |
|---|---|---|---|
| `dequeue(&mut self)` | **exclusive** borrow queue | `Option<Job>` — **owned** job (move ra khỏi queue) | Job rời khỏi queue thật sự; caller sở hữu nó; queue mất nó |

Đây là điểm khác biệt cốt lõi so với Java: `list.remove(0)` trả *reference* tới object vẫn nằm trên heap và vẫn có thể bị người khác giữ. Ở Rust, trả `&Job` đồng thời xoá job khỏi `VecDeque` là **không thể biểu diễn** — bạn không thể trả một borrow tới thứ vừa bị dời đi. Vì vậy `dequeue` **buộc** phải trả value owned. Đây là lý do kỹ thuật, không phải quy ước.

### 2.3 `Option` chứ không `Result` — quyết định kiến trúc của US này

| | `enqueue` (US-2) | `dequeue` (US-3) |
|---|---|---|
| Tình huống | queue **đầy** | queue **rỗng** |
| Có phải "sai" không? | **Có** — caller đang cố nhét job vào chỗ không có, và nó vừa **mất quyền sở hữu** job ⇒ phải được thông báo kèm cách lấy lại job | **Không** — "không còn job nào" là trạng thái **bình thường** của một queue đã xử lý xong việc |
| Kiểu đúng | `Result<(), QueueError>` | `Option<Job>` |

Quy tắc nhớ: **`Option` = "có thể không có"; `Result` = "có thể thất bại, và caller cần biết vì sao".** Nếu bạn thấy mình muốn thêm `QueueError::Empty`, hãy tự hỏi: caller sẽ *làm gì khác đi* khi biết variant đó? Nếu câu trả lời là "không gì cả, chỉ return", thì đó là `Option`.

### 2.4 Vị trí đặt invariant

`jobs.len() <= capacity` vẫn đúng: `dequeue` chỉ làm `len()` **giảm**. Không có đường nào làm `len()` tăng ngoài `enqueue`. Ghi chú: từ US này trở đi có **hai** cửa mutate queue (`enqueue` tăng, `dequeue` giảm) — nếu sau này thêm resize/pause thì invariant phải được rà lại **cả hai**.

### 2.5 Module layout (QG-4) — Step 0 tuỳ chọn

`src/lib.rs` hiện **565 dòng** (production ~75, còn lại là test), vượt ngưỡng ~250 dòng đã ghi ở QG-4. Đề xuất tách trước khi thêm `dequeue`:

```
src/
  lib.rs      -> mod job; mod queue; pub use job::{Job, JobState}; pub use queue::{Queue, QueueError};
  job.rs      -> Job, JobState, impl Job + mod tests (US-1)
  queue.rs    -> Queue, QueueError, impl Queue + mod tests (US-2)
tests/        -> (để dành US-5: integration test qua public API)
```

Giá trị học tập: `mod` + `pub use` (re-export để API công khai không đổi), `pub` vs `pub(crate)`, và **test đặt cùng module** để vẫn truy cập được field private. Đây là refactor thuần cơ học — nếu làm, phải làm **xong và xanh** trước khi viết `dequeue`, không trộn hai việc trong một bước.

---

## 3. Khái niệm Rust xuất hiện lần đầu

| Khái niệm | Vì sao ở US này | Tra |
|---|---|---|
| `Option<T>` dùng thật | Lần đầu bạn phải trả về "có thể không có" thay vì "lỗi" | TRPL ch.6.1 |
| Move **ra khỏi** collection | `pop_front` trao ownership cho caller; khác `remove(0)` kiểu Java | `std::collections::VecDeque::pop_front` |
| `&mut self` trả value owned | Borrow kết thúc khi hàm return; value trả ra độc lập với queue | TRPL ch.4.2 |
| `if let` / `match` trên `Option` / `?` | Cách rút job ra mà không `unwrap()` | TRPL ch.6.3, 9.2 |

---

## 4. Instruction — 3 hướng triển khai

| Hướng | Chữ ký | Được | Mất |
|---|---|---|---|
| **O1** | `dequeue(&mut self) -> Option<Job>` | Đúng bản chất: rỗng là trạng thái, không phải lỗi; caller dùng `if let`/`while let` rất tự nhiên khi US-5 chạy vòng lặp | Caller **có thể** bỏ qua `None` — nhưng `Option` là `#[must_use]`, compiler cảnh báo nếu lờ đi |
| **O2** | `dequeue(&mut self) -> Result<Job, QueueError>` thêm `QueueError::Empty` | Caller buộc phải xử lý | Trộn "không có gì" với "thất bại"; `QueueError` giờ có variant không mang `Job` ⇒ `PartialEq`/`match` ở test phức tạp hơn; US-5 sẽ phải viết `while let Ok(job)` — sai ngữ nghĩa |
| **O3** | `dequeue(&mut self) -> Option<&Job>` | Không cần move | **Không thể** — không trả được borrow tới phần tử vừa bị xoá khỏi collection. Compiler sẽ buộc bạn đổi sang owned |

**Recommendation: O1.** O3 là hướng sai về mặt kỹ thuật nhưng **đáng thử 5 phút** để tự thấy vì sao compiler từ chối — đó là bài học trực tiếp nhất về "borrow không thể sống lâu hơn dữ liệu".

### Skeleton (chữ ký, không có thân hàm)

```rust
impl Queue {
    pub fn dequeue(&mut self) -> Option<Job>;
}
```

### Hint ladder (chỉ mở khi kẹt)

1. **Kẹt ở "lấy phần tử đầu"**: `VecDeque` có sẵn method trả `Option` đúng thứ bạn cần — đọc danh sách method của `VecDeque`, chú ý cái nào *xoá* và cái nào chỉ *nhìn*.
2. **Kẹt vì tự kiểm tra rỗng trước**: nếu bạn viết `if self.jobs.is_empty() { return None; }` rồi mới lấy — hãy hỏi method bạn vừa tìm được đã trả `Option` chưa. Nếu rồi thì nhánh `is_empty` là dư thừa (và tạo hai nguồn sự thật).
3. **Kẹt vì cố trả `&Job`**: thử viết, đọc lỗi borrow, rồi tự kết luận. Đừng lách bằng `clone()` (D6 không cho `Job: Clone` — và đó là chủ đích).

---

## 5. Definition of Done

Áp dụng §5 `BACKLOG.md`, cộng thêm:

- [ ] AC1–AC9 có test; AC nào không kiểm chứng được thì ghi lý do.
- [ ] Trả lời được: **vì sao `dequeue` trả `Option` còn `enqueue` trả `Result`?** (không phải "vì nó tiện")
- [ ] Trả lời được: **vì sao không thể trả `&Job`?**
- [ ] Không thêm `peek()`/`front()`/`iter()`.
- [ ] Nếu làm Step 0 (tách module): `cargo test` phải **xanh trước và sau** khi tách, cùng số test.
- [ ] Commit.

---

## 6. Out of scope

`peek`/`front`, `iter`, priority, `id`, state transition (`start/complete/fail` — US-4), `Display` (US-6), thread/`Arc`/`Mutex`.

---

## 7. Decision gate — chốt trước khi `test-engineer` viết test

### ĐÃ CHỐT — 2026-12-11

| # | Câu hỏi | **Quyết định** | Hệ quả |
|---|---|---|---|
| **DG-4** | Kiểu trả của `dequeue`? | **O1 — `Option<Job>`** | Không thêm `QueueError::Empty`; US-5 sẽ dùng `while let Some(job)` tự nhiên. Ghi là **D12** |
| **DG-5** | Có thêm `front()`/`peek()`? | **Không** | Đúng D11: accessor chỉ thêm khi có story đòi. Ghi là **D13** |
| **DG-6** | Step 0 tách module? | **Có** — `src/job.rs` + `src/queue.rs` trước khi thêm `dequeue` | Refactor thuần cơ học; `cargo test` phải **21 passed trước và sau**, không đổi số test. Ghi là **D14** |

**Trạng thái:** Step 0 (tách module) do người học thực hiện; tests US-3 sẽ được viết **sau khi** tách xong, đặt trong `src/queue.rs`.

---

## 8. Ghi chú: một bất đồng đã được giải quyết (AGENTS.md §6.4)

`project-archivist` đề xuất **chặn US-3 cho tới khi chốt QG-1 (`id`)**, lý do: bộ test không phân biệt được job gốc với job dựng lại (mutation M4 ở US-2). Tôi **không đồng ý chặn**, và lý do đáng ghi lại:

- Ở US-3, thứ tự FIFO kiểm chứng được **qua tên** (`"a"`, `"b"`, `"c"`) — không cần `id`.
- `id` chỉ trở nên cần khi phải tham chiếu tới một job **còn nằm trong queue** và không phân biệt được bằng nội dung: cancel theo id, cập nhật trạng thái tại chỗ, hoặc test hai job **trùng tên**. Chưa US nào trong milestone 1–2 cần điều đó.
- Trì hoãn `id` vẫn đúng tinh thần D1: không phát minh định danh trước khi có story đòi.

Nếu đến US-4/US-5 bạn thấy mình cần `id`, đó là thời điểm mở QG-1 — và lúc đó nên mở **vì có bằng chứng**, không vì phòng xa.
