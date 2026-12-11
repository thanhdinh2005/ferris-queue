# US-02 — Enqueue job vào queue có sức chứa

> Trạng thái: **spec sẵn sàng, chưa bắt đầu**. Decision gate (§7) phải chốt trước khi `test-engineer` viết test.
> Phụ thuộc: US-1 (accepted). Chặn: US-3 (dequeue cần `Queue` tồn tại).

---

## 1. Story & Acceptance Criteria

**Story.** Là người vận hành FerrisQueue, tôi muốn đưa job vào một queue **có giới hạn sức chứa**, và được báo rõ khi queue đầy — để job không bị mất trong im lặng và hệ thống không bị ép nhận quá tải.

### AC (Given/When/Then, kiểm chứng được)

| # | Given | When | Then |
|---|---|---|---|
| AC1 | queue mới với `capacity = 3` | đọc `len()` / `is_empty()` | `0` / `true` |
| AC2 | queue còn chỗ | `enqueue(job)` | `Ok(())`, `len()` tăng đúng 1 |
| AC3 | queue đã đầy | `enqueue(job)` | `Err(_)`, **`len()` không đổi** (không partial success) |
| AC4 | `capacity = 0` | `enqueue(job)` | `Err(_)`, `len() == 0` |
| AC5 | `capacity = 1` | `enqueue` lần 1 rồi lần 2 | lần 1 `Ok`, lần 2 `Err` |
| AC6 | queue đầy và đã từ chối 1 lần | `enqueue` tiếp | vẫn `Err`, `len()` vẫn `== capacity` (queue không bị hỏng) |
| AC7 | — | bị từ chối | **job không bị drop im lặng** — chỉ kiểm chứng được nếu chọn **E2** (§4). Với **E1**, AC này trở thành hợp đồng bằng lời: caller chịu trách nhiệm giữ job |
| AC8 | bất kỳ `Queue` | `derive(Debug)` | in được ra message khi assert fail |

> **Giới hạn quan sát — phải trung thực trong test:** ở US-2, API chỉ cho quan sát `len()`, `is_empty()`, `capacity()`. **Không thể** kiểm chứng "đúng job nào đang nằm trong queue" cho tới khi US-3 có `dequeue()`. Đừng viết test giả vờ kiểm chứng được điều đó (không thêm `iter()` chỉ để test dễ viết — đó là scope creep).

---

## 2. Kiến trúc

### 2.1 Types & chữ ký dự kiến

```rust
pub struct Queue {
    // fields PRIVATE — bắt buộc, để invariant không bị phá từ ngoài
    // jobs: VecDeque<Job>,
    // capacity: usize,
}

pub enum QueueError {
    // hình dạng phụ thuộc lựa chọn E1/E2 (§4)
}

impl Queue {
    pub fn new(capacity: usize) -> Self;
    pub fn capacity(&self) -> usize;
    pub fn len(&self) -> usize;
    pub fn is_empty(&self) -> bool;
    pub fn enqueue(&mut self, job: Job) -> Result<(), QueueError>;
}
```

### 2.2 Ownership map

| Hàm | Nhận | Trả | Hệ quả |
|---|---|---|---|
| `new(capacity)` | `usize` (`Copy`) | `Queue` owned | Caller sở hữu queue |
| `capacity/len/is_empty(&self)` | **shared** borrow | `usize`/`bool` (`Copy`) | Nhiều nơi đọc cùng lúc được; không ai sửa được |
| `enqueue(&mut self, job: Job)` | **exclusive** borrow queue + **move** job | `Result<(), QueueError>` | Caller **mất** `job`; không ai khác giữ `&Queue` trong lúc gọi |

Điểm cốt lõi: `enqueue` là chỗ duy nhất **nhận ownership** của `Job` từ bên ngoài. Nếu không trả lại được khi từ chối, dữ liệu biến mất — xem §4.

### 2.3 Vị trí đặt invariant

Invariant: **`jobs.len() <= capacity`**.

- Chỉ `enqueue` được làm `len()` tăng ⇒ chỉ một cửa duy nhất phải kiểm tra. Kiểm tra **trước** khi push, không phải sau.
- Field private là điều kiện cần: nếu `jobs` là `pub`, invariant có thể bị phá từ bất kỳ đâu và không test nào bảo vệ được.
- Ở US-3 sẽ có thêm cửa thứ hai (`dequeue` làm `len()` giảm) — lúc đó invariant phải được rà lại. Ghi nhận trước để không quên.

### 2.4 Error taxonomy

`QueueError` là **domain type**, không phải `String`. Lý do: caller phải phân biệt được "đầy" với lỗi khác trong tương lai bằng `match`/`matches!`, không bằng so sánh chuỗi. Hướng đầy đủ (impl `Display` + `std::error::Error`) để **US-6** — đừng làm trước.

### 2.5 Module layout

Giữ trong `src/lib.rs` (ước tính ~200 dòng sau US-2). Tách `src/job.rs` + `src/queue.rs` khi `lib.rs` > ~250 dòng hoặc khi vào US-5 — không tách sớm.

---

## 3. Khái niệm Rust xuất hiện lần đầu

| Khái niệm | Vì sao quan trọng ở US này | Tra |
|---|---|---|
| `&mut self` — exclusive borrow | Java/C#: nhiều tham chiếu cùng object, ai cũng sửa được. Rust: khi đang `enqueue`, **không tồn tại** `&Queue` nào khác. Đây là nguồn gốc phần lớn lỗi `E0499`/`E0502` sắp gặp | TRPL ch.4.2 |
| `Result<T, E>` cho failure recoverable | Queue đầy là **chuyện bình thường**, không phải bug ⇒ không `panic!` | TRPL ch.9.1–9.2 |
| Custom error enum | `E` là type của bạn, không phải `String`. Dùng `enum` để caller `match` được | TRPL ch.6.1, 9.3 |
| Invariant & single choke point | Bất biến chỉ có giá trị khi chỉ có **một** chỗ có thể phá nó | — |
| `VecDeque` vs `Vec` | `pop_front` là `O(1)` ở `VecDeque`, `O(n)` ở `Vec`. Chỉ *quyết định* bây giờ, *dùng* ở US-3 | `std::collections::VecDeque` |
| `matches!` trong test | Cần khi `QueueError` không `PartialEq` được (xem E2) | `std::matches` |
| Derive lan theo payload | `QueueError` chỉ `PartialEq` được nếu mọi field trong nó cũng `PartialEq`. `Job` **cố ý không** `PartialEq` (D6) | — |

---

## 4. Instruction — 3 hướng triển khai

### Quyết định trung tâm

`enqueue(&mut self, job: Job)` **move** job vào. Khi queue đầy, job đã thuộc về hàm. Nếu `QueueError` không mang nó ra, job bị **drop** — caller không lấy lại được, và không có lỗi compile nào cảnh báo.

| Hướng | Chữ ký | Được | Mất | Derive khả dụng |
|---|---|---|---|---|
| **E1** | `enqueue(&mut self, job: Job) -> Result<(), QueueError>` với `QueueError::Full { capacity: usize }` | Đơn giản nhất; `QueueError` derive `Debug + PartialEq` được (chỉ chứa `usize`); test viết `assert_eq!` gọn | **Job bị drop khi đầy.** API hợp pháp hoá việc mất dữ liệu | `Debug`, `PartialEq`, `Eq`, `Copy` |
| **E2** | `QueueError::Full { rejected: Job }` | Không mất gì; có tiền lệ std: `mpsc::SendError<T>` mang value về cho caller | `QueueError` **không** `PartialEq` được (vì `Job` không `PartialEq` theo D6) ⇒ test phải `matches!`; error enum giờ chứa domain type | chỉ `Debug` |
| **E3** | `enqueue(&mut self, job: &Job)` + clone bên trong | Caller giữ job | Clone vô tội vạ — trái D6; `Job` cố ý không `Clone`, bạn sẽ phải thêm derive chỉ để lách | — |

**Recommendation của tôi: E2**, vì vế thứ hai của story là "không mất job trong im lặng" — E1 làm câu đó thành sai ngay ở tầng API. Nhưng E1 là lựa chọn hợp lý nếu bạn chấp nhận contract "caller tự chuẩn bị trước khi gọi" và ghi rõ vào `DECISIONS.md`. E3 thì nên loại.

### Skeleton cho hướng E2 (chữ ký, không có thân hàm)

```rust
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
    pub fn new(capacity: usize) -> Self;
    pub fn capacity(&self) -> usize;
    pub fn len(&self) -> usize;
    pub fn is_empty(&self) -> bool;
    pub fn enqueue(&mut self, job: Job) -> Result<(), QueueError>;
}
```

### Hint ladder (chỉ mở khi kẹt)

1. **Kẹt ở khung:** viết `new` + ba accessor trước, chạy `cargo test` để thấy AC1 xanh. Chưa viết `enqueue`. Mục tiêu là tách "dựng được queue" khỏi "thêm được job".
2. **Kẹt ở kiểm tra capacity:** so sánh `self.jobs.len()` với `self.capacity` **trước** khi push. Nghĩ xem nên dùng `len() < capacity` hay `len() + 1 <= capacity`, và cái nào có thể overflow.
3. **Kẹt ở "làm sao trả job về":** mọi thứ trong `Result::Err(e)` là **owned** — nếu `e` chứa `job`, chính việc đưa `job` vào `e` là move nó ra khỏi hàm. Nếu compiler báo đã move, hãy vẽ ra đường đi của `job` trong hai nhánh `Ok`/`Err`.
4. **Kẹt ở `PartialEq` khi chọn E2:** đó không phải lỗi bạn gây ra — đó là hệ quả của D6. Dùng `matches!(result, Err(QueueError::Full { .. }))`.

---

## 5. Definition of Done

Áp dụng §5 của `BACKLOG.md`, cộng thêm đặc thù US-2:

- [ ] Cả AC1–AC8 có test tương ứng (hoặc có lý do bằng lời vì sao không test được).
- [ ] Trả lời được: **vì sao `enqueue` cần `&mut self`** mà ba accessor chỉ cần `&self`?
- [ ] Trả lời được: **vì sao `QueueError` là enum, không phải `String`?**
- [ ] Trả lời được: invariant `len <= capacity` được giữ ở **đúng một chỗ** nào, và điều gì sẽ phá nó nếu field `jobs` là `pub`?
- [ ] Không thêm `iter()`, `peek()`, `dequeue()` — chưa tới lượt (xem §6).

---

## 6. Out of scope

`dequeue`, `peek`, `iter`, priority, `id`, validation tên job, `Display`, `std::error::Error`, thread/`Arc`/`Mutex`, persistence. Mỗi thứ đều có US riêng hoặc nằm trong *Later*.

---

## 7. Decision gate — chốt trước khi viết test

Test sẽ **đóng băng** chữ ký, nên 3 điểm sau phải chốt trước:

| # | Câu hỏi | Lựa chọn | Đề xuất |
|---|---|---|---|
| DG-1 | Khi queue đầy, job có được trả về không? | **E1** (drop) / **E2** (trả về trong error) / **E3** (clone) | **E2** |
| DG-2 | `capacity = 0` có hợp lệ? | Cho phép (queue từ chối mọi job) / Từ chối qua `Result` / `NonZeroUsize` | **Cho phép**, đơn giản và test được (AC4). `NonZeroUsize` là "make illegal states unrepresentable" áp dụng đúng chỗ — nhưng nó đổi chữ ký `new` thành `Result`, để dành khi có lý do thực tế |
| DG-3 | Accessor nào thuộc US-2? | `len` + `is_empty` + `capacity` / chỉ `len` / thêm `iter` | **Ba cái đầu**; `iter()` chưa cần |

Sau khi chốt: cập nhật bảng này, ghi quyết định vào `DECISIONS.md` (D9, D10, …), rồi mới giao `test-engineer`.
