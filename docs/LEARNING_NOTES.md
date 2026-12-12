# Learning Notes — FerrisQueue Core Concepts

> Ghi chép từ 4 câu hỏi kiểm tra hiểu biết (learning-mentor) — phiên 2026-12-11/12.
> Mục đích: ghi lại mental model đã nắm vững để tra cứu sau này.

---

## 1. Struct Move — Value Semantics

### Câu hỏi
> Nếu `Job` được move vào queue, phần dữ liệu tên job trên heap có bị nhân đôi không? Vì sao?

### Trả lời (đã xác nhận)
**Không tạo mới.** Khi `enqueue(job)` nhận `job` by value:
- `Job` (inline: ptr + len + cap của `String` + `JobState`) được **bitwise copy** vào stack frame hàm
- Dữ liệu text trên **heap không bị copy** — `String` chỉ chứa con trỏ, move chỉ copy con trỏ đó
- Biến gốc bị **invalidate** (compiler cấm dùng tiếp), không phải bị hủy dữ liệu

### Mental model
```
Trước move:           Sau move:
┌─────────┐           ┌─────────┐
│ job     │  move     │ queue   │
│ name ───┼──────────►│ name ───┼──► cùng heap "hello"
└─────────┘           └─────────┘
  (invalid)           (owner mới)
```

### Điểm then chốt
- Move = **shallow copy** (copy ptr/len/cap) + **invalidate nguồn**
- Heap data **không bao giờ** bị nhân đôi trừ khi `.clone()` tường minh
- Đây khác Java: `Job b = a` ở Java copy reference, cả hai cùng trỏ 1 object; Rust move chuyển ownership

---

## 2. String Ownership — Tại Sao Job Sở Hữu String

### Câu hỏi
> Vì sao `Job` sở hữu `String` là lựa chọn đúng cho queue có thể giữ job lâu hơn scope tạo ra nó?

### Trả lời (đã xác nhận)
`Job { name: String }` **sở hữu** text → khi `Job` move vào queue, `String` move cùng (shallow move: copy ptr/len/cap, không copy heap).

Nếu dùng `Job { name: &str }`:
- `Job` sẽ mang lifetime `'a` → `Job<'a>`
- Queue sẽ bị ràng buộc sống **ngắn hơn** dữ liệu gốc
- Không phù hợp cho job queue chạy nền (job phải sống độc lập với nơi tạo ra nó)

### Quy tắc chọn
| Cần gì | Chọn |
|---|---|
| Dữ liệu sống độc lập, có thể outlive scope tạo | `String` (owning) |
| Zero-copy, dữ liệu gốc sống lâu hơn consumer | `&str` (borrow) + lifetime |
| Cần mutation, sở hữu độc lập | `String` hoặc `Box<str>` |

---

## 3. Enum Copy Trait Bound — Lan Truyền Theo Payload

### Câu hỏi
> Nếu `JobState` thêm `Retrying { attempt: u32 }`, thì `state()` sẽ bị ảnh hưởng như thế nào?

### Trả lời (đã sửa sau khi verify)
**Không ảnh hưởng.** `Retrying { attempt: u32 }` **vẫn `Copy`** vì `u32: Copy`.

**Quy tắc chính xác:**
- Enum `Copy` ⇔ **TẤT CẢ** variant đều `Copy`
- Variant `Copy` ⇔ **TẤT CẢ** field của variant đó đều `Copy`

### Bảng ranh giới

| Payload thêm | `Copy`? | `JobState` còn `Copy`? | `state()` compile? |
|---|---|---|---|
| `Retrying { attempt: u32 }` | ✅ | ✅ | ✅ |
| `Retrying { attempt: u64 }` | ✅ | ✅ | ✅ |
| `Failed { reason: String }` | ❌ | ❌ | ❌ (E0507) |
| `Failed { reason: Box<str> }` | ❌ | ❌ | ❌ |
| `Cancelled { at: Instant }` | ✅ | ✅ | ✅ |

**Ranh giới:** payload có **owning pointer** (`String`, `Vec`, `Box`, `Arc`...) → variant mất `Copy` → enum mất `Copy`. Payload chỉ chứa **primitive/giá trị `Copy`** (`u32`, `i64`, `bool`, `Instant`...) → vẫn `Copy`.

### Hệ quả cho API
- `JobState` hiện tại `Copy` → `state(&self) -> JobState` trả **bản copy giá trị**
- Nếu thêm payload owning (`String`) → mất `Copy` → phải đổi API:
  ```rust
  // Option 1: Trả reference
  pub fn state(&self) -> &JobState { &self.state }
  
  // Option 2: Clone (nếu derive Clone)
  pub fn state(&self) -> JobState { self.state.clone() }
  ```

---

## 4. Borrow Checker — Exclusive vs Shared Access

### Câu hỏi
> Tại sao `queue.len()` gọi được trước `queue.enqueue(...)` trong cùng biểu thức, nhưng `let n = queue.jobs.first(); queue.enqueue(...)` thì không?

### Trả lời (đã xác nhận)

**Case 1: `queue.len()` + `queue.enqueue(...)` — ✅ OK**
```
queue.len()        → nhận &self, trả usize (Copy)
                     borrow kết thúc NGAY tại chỗ (không giữ reference)
queue.enqueue(...) → nhận &mut self, không xung đột
```

**Case 2: `let n = queue.jobs.first(); queue.enqueue(...)` — ❌ LỖI**
```
queue.jobs.first() → trả Option<&Job> (shared reference VÀO BÊN TRONG queue)
                     borrow kéo dài TRONG BIẾN n
queue.enqueue(...) → cần &mut self (exclusive)
                     → XUNG ĐỘT: shared reference n còn sống khi đòi exclusive
```

### Quy tắc cốt lõi
| Return type | Borrow kéo dài? | Gọi `&mut self` sau được? |
|---|---|---|
| `Copy` type (`usize`, `bool`, `JobState`...) | ❌ Không — hết hạn ngay | ✅ |
| Reference (`&T`, `&mut T`, `Option<&T>`) | ✅ Có — sống theo biến | ❌ |

### Visual
```
len() call:         first() call:
&Queue ──────► usize           &Queue ──────► &Job (giữ trong n)
    │                            │
    └─ borrow hết hạn ngay       └─ borrow SỐNG qua enqueue()
                                   → conflict với &mut self
```

### Áp dụng vào code
- `len()`, `capacity()`, `is_empty()` trả `Copy` type → có thể chain trước `enqueue`
- `peek()`, `front()` (nếu có) trả `&Job` → **không thể** gọi `enqueue` ngay sau khi đang giữ kết quả

---

## Tổng kết Mental Model

```
OWNERSHIP FLOW trong FerrisQueue:

Job::new("name")
    │
    ▼ (String::from → own text)
Job { name: String, state: Pending }
    │
    ▼ (move vào queue)
queue.enqueue(job)  ──► Err(Full { rejected: job })  ──► caller nhận lại ownership
    │
    ▼ (push_back)
VecDeque<Job> (queue sở hữu job)
    │
    ▼ (pop_front)
queue.dequeue() ──► Option<Job> ──► caller sở hữu job
```

**3 quy tắc vàng:**
1. **Move = shallow copy + invalidate nguồn** — heap không copy
2. **Owning type (`String`, `Vec`...) move theo owner** — không cần lifetime
3. **Borrow checker: `Copy` return = borrow chết ngay; reference return = borrow sống theo biến**

---

*Cập nhật: 2026-12-12 — sau khi hoàn thành US-1, US-2, US-3*