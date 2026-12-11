# SESSION_LOG — FerrisQueue

---

## Phiên #1 — Slice 1: `Job` value + `JobState`

**Thời gian:** 2026-12-10 (chiều) → 2026-12-11 00:41 (Asia/Saigon)
**Loại phiên:** Phiên thử nghiệm phối hợp 5 agent. Không phải phiên solo.
**Kết quả cuối:** ✅ Slice 1 accepted — 8/8 test pass, clippy sạch, không finding blocking.

### Mục tiêu phiên

1. Chốt mental model `Job` là value type tự sở hữu dữ liệu, không mang lifetime.
2. Dựng slice 1 end-to-end qua đúng workflow reverse-TDD: test trước, người học implement, AI review.
3. Kiểm chứng quy trình phối hợp nhiều agent có giữ được vai trò học tập hay không (AI **không** viết production code).

### Phân vai — ai làm gì **[C]** (theo phân công trong phiên)

| Agent | Vai trò | Đã làm |
|---|---|---|
| `lead` | Điều phối, giữ vai trò sư phạm | Chốt phạm vi slice 1; viết **skeleton** `lib.rs` (enum, struct, chữ ký method, rỗng thân); chạy `cargo test` để xác nhận baseline; để lại scaffolding tạm (xem F3/F4) |
| `learning-mentor` | Mental model | Giải thích value type vs object reference; ownership trong struct (`String` vs `&str`); vì sao `Job` phải sở hữu `String`; enum thay `bool` flag |
| `test-engineer` | Viết + vá test | Viết 8 test behavior-level; vá test 5 (empty name, F1) và nửa tautology của test 8 (F6) sau review |
| `code-reviewer` | Review độc lập, **không sửa gì** | Review toàn bộ `lib.rs` + bộ test; đưa 6 finding F1–F6; đưa 3 câu hỏi kiểm tra hiểu biết |
| `project-archivist` | Quản lý trạng thái (bạn) | Ghi 3 file tài liệu tại checkpoint; đối chiếu trạng thái repo với mô tả của `lead` |
| **Người học** | **Implement production code** | **Tự viết toàn bộ thân hàm** `new` / `name` / `state`, chọn kiểu dữ liệu, xử lý compiler error |

**Điểm quan trọng về quy trình:** production code do người học viết. `lead` chỉ dựng skeleton có chữ ký, `test-engineer` chỉ viết test. Ranh giới này được giữ đúng theo `AGENTS.md` §5.3.

### Việc đã làm

1. **Chốt phạm vi slice 1** — chỉ `Job` + `JobState`, chưa có `Queue`, chưa có state transition.
2. **Skeleton** — `lead` dựng `pub enum JobState`, `pub struct Job`, 3 chữ ký method.
3. **Test-first** — `test-engineer` viết 8 test từ requirement, không từ implementation giả định.
4. **Người học implement** — tự viết thân 3 method; đây là slice Rust đầu tiên tự viết.
5. **Review độc lập** — `code-reviewer` review, ra 6 finding.
6. **Vá** — `test-engineer` vá F1 và F6; `lead` dọn scaffolding F3/F4.
7. **Xác nhận** — `cargo test` 8/8 pass (xác nhận độc lập 2 lần trong phiên, và lần thứ 3 bởi archivist tại checkpoint).

### Phát hiện quan trọng

- **Ownership đúng ở chỗ khó nhất.** `Job` sở hữu `String`; `name(&self) -> &str` trả borrow gắn với `&self`, nên `Job` sống lâu hơn `String` nguồn (test `a_job_outlives_the_string_it_was_built_from` chứng minh điều này). Đây là điểm mà người mới thường sai bằng cách dùng `&'a str`.
- **Không có dấu hiệu "Java/C# reflex".** Không có `get_name()`, không `.clone()` phòng thủ, field private ngay từ đầu.
- **Field private là quyết định đón đầu**, không phải thói quen: slice 2 sẽ thêm state transition, field private cho phép đổi internal representation mà không phá API.
- **Test như acceptance contract, không phải minh hoạ.** Test 8 dùng `match` không wildcard arm → thêm/bớt/đổi tên biến thể là **lỗi compile** (`E0004`), không phải fail âm thầm.
- **`Copy: Clone` là supertrait** — người học gặp `E0507` khi thử `state(&self) -> JobState` mà chưa `Copy`, từ đó hiểu *vì sao* phải derive `Clone` cùng `Copy` chứ không phải derive cho đủ bộ.

### Vấn đề gặp

1. **`E0382` (use of moved value)** — lúc đầu truyền `String` vào `Job::new` rồi dùng lại sau. Giải bằng cách đổi chữ ký sang `&str` + deref coercion.
2. **`E0507` (cannot move out of `&self`)** — `state()` trả field từ `&self`. Giải bằng `Copy` (D5), sau khi hiểu vì sao đây là lựa chọn có trade-off chứ không phải mẹo.
3. **`lead` để lại scaffolding rác** trong `lib.rs` (F3, F4) — đã dọn.
4. **Test 8 nửa tautology** (F6) — chỉ assert `PartialEq` trên enum mà không chứng minh 4 trạng thái thật sự phân biệt. Đã vá bằng `assert_ne!` pairwise.
5. **Thiếu test empty-name** (F1) — requirement "tên rỗng hợp lệ" chưa được khoá. Đã vá.

### Learning progress — kiến thức người học đã tiếp cận

Ghi nhận **đã được giới thiệu và có thực hành trong phiên**, không phải đã thành thạo.

**Ownership & borrowing**

- value type vs object reference (khác biệt với Java/C# reference semantics).
- move semantics và `E0382` (use of moved value).
- ownership trong struct: `String` vs `&str` — vì sao field cần sở hữu.
- deref coercion `&String → &str`.
- lifetime elision: `fn name(&self) -> &str` — output borrow gắn với `&self`.
- hệ quả của `&'a str` trên struct: lan lifetime ra toàn bộ API.

**Type system & expressiveness**

- `enum` thay cho cờ `bool` — *make illegal states unrepresentable*.
- `match` exhaustive và `E0004` — exhaustive match như hàng rào compile-time.

**Traits**

- `Copy: Clone` là supertrait — derive `Clone` là bắt buộc kèm `Copy`, không phải thói quen.
- `E0507` (cannot move out of `&self`) và vai trò của `Copy`.
- derive **có chủ đích** thay vì theo phản xạ.

**Testing**

- test behavior-level vs test tautology: test phải có failure mode thật.

**Chưa chạm tới (để slice sau):** generics, trait objects, `&mut self` / interior mutation, error types kiểu `enum` + `impl std::error::Error`, lifetimes tường minh trên function signature, concurrency.

### Quyết định đã chốt

Xem `docs/DECISIONS.md`. Tóm tắt 8 quyết định:

| ID | Nội dung ngắn |
|---|---|
| D1 | Slice 1 **không có field `id`** — `Queue` sẽ lo định danh |
| D2 | `name` lưu bằng `String`, `new(name: &str)` — không `Box<str>`, không `Into<String>`, không `&'a str` |
| D3 | `Job::new` **infallible**, không trả `Result` |
| D4 | Tên rỗng `""` hợp lệ, lưu verbatim, không trim/normalize |
| D5 | Derive trên `JobState`: `Debug, Clone, Copy, PartialEq` — `Copy` có trade-off |
| D6 | `Job` **cố ý không** derive `Clone`, `PartialEq` |
| D7 | Ràng buộc tuần 1: chỉ std, không async, không shared-ownership, không `unwrap()` production |
| D8 | Bộ test là acceptance contract; behavior-level; `match` exhaustive làm hàng rào compile-time |

### Review outcome

- **Không có finding Critical / High. Không blocking. Slice 1 accepted.**
- 6 finding: F1 (Medium, thiếu test empty-name → **đã vá**), F2 (Low, `Job` thiếu `Debug` → **mở**), F3+F4 (Low, scaffolding rác → **đã dọn**), F5 (Low, `cargo fmt --check` drift → **mở**), F6 (Low, test 8 nửa tautology → **đã vá**).
- Điểm mạnh reviewer ghi nhận: ownership đúng ở chỗ khó nhất, không getter `get_name()`, không clone phòng thủ, field private.

> **[A]** Nội dung chi tiết F1–F6 lấy từ báo cáo của `lead`; không có artifact review nào trong repo. Tại checkpoint, archivist đã **kiểm chứng trực tiếp** F2 (không có derive trên `Job`, `lib.rs:10`) và F5 (drift thật, 3 vị trí).

### Việc chưa xong

| # | Việc | Ai |
|---|---|---|
| 1 | Thêm `#[derive(Debug)]` cho `Job` (F2) | Người học |
| 2 | Chạy `cargo fmt` (F5) | Người học |
| 3 | Trả lời 3 câu hỏi kiểm tra hiểu biết của `code-reviewer` | Người học |
| 4 | Commit `ferrisqueue/` — crate hiện **chưa có lịch sử git** | Người học |
| 5 | Slice 2: `Queue` + `enqueue` + `QueueError::Full` | Phiên sau |

3 câu hỏi của `code-reviewer` (chưa có câu trả lời):

1. Lifetime elision hoạt động thế nào trên `fn name(&self) -> &str` — output borrow gắn với cái gì?
2. Vì sao chọn `&'a str` cho field sẽ lan lifetime ra toàn bộ API thay vì chỉ một method?
3. Nếu `JobState::Failed` cần mang dữ liệu (ví dụ `reason: String`), thiết kế hiện tại phải đổi ở đâu và đánh đổi là gì?

### Next action

1. Người học: thêm `#[derive(Debug)]` cho `Job` → `cargo fmt` → `cargo test` + `cargo fmt --check` để tự xác nhận.
2. Người học: commit slice 1 + `docs/` (đóng rủi ro "crate chưa từng được commit").
3. Phiên sau: slice 2 — `test-engineer` viết test cho `Queue`/`QueueError::Full` trước, `learning-mentor` giải thích `&mut self` và borrow rules cho mutation, người học implement.

### Ghi chú cho phiên sau

- **Trạng thái repo tại checkpoint:** `?? ferrisqueue/`, `?? AGENTS.md`, `?? .idea/`, `.gitignore` ở `AM`, `docs/*.md` đã có nội dung nhưng **chưa re-stage**. Đừng giả định "đã commit" chỉ vì docs nói slice 1 accepted.
- **Baseline để so sánh:** 148 dòng, 8 test. Nếu con số khác ở phiên sau thì có thay đổi chưa được ghi nhận vào log này.
- **Điểm cần khai thác:** D1 (không có `id`) là quyết định mở có chủ đích. Slice 2 **phải** trả lời câu hỏi định danh job — đây là cơ hội học tốt về entity vs value.
- **Đừng tự commit.** Rủi ro R1 có thật nhưng git history là của người học.
