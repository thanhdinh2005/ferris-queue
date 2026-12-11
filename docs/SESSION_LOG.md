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

---

## Phiên #2 — US-2: `Queue` + `enqueue` + `QueueError`

**Thời gian:** 2026-12-11 (Asia/Saigon), tiếp nối phiên #1.
**Loại phiên:** Tiếp tục phối hợp đa agent; người học vẫn là người viết production code.
**Kết quả cuối:** ✅ **US-2 accepted** — 21/21 test pass, clippy sạch, `fmt --check` sạch, review độc lập **0 blocking**, 6 finding đều mức **Low**.

### Mục tiêu phiên

1. Đóng các việc treo của phiên #1 (P1 `Debug`, P2 `fmt`, P5 commit) để có baseline sạch.
2. Chốt **decision gate** của US-2 trước khi đóng băng chữ ký bằng test (E1/E2/E3, `capacity = 0`, phạm vi accessor).
3. Dựng US-2 end-to-end: test trước → người học implement → review độc lập → acceptance.

### Đầu phiên — đóng nợ phiên #1 **[C]**

| Việc | Bằng chứng |
|---|---|
| P1 — `#[derive(Debug)]` cho `Job` | `lib.rs:17` **[C]** |
| P2 — `cargo fmt` | `cargo fmt --check` sạch (exit 0) **[C]** |
| P5 — commit slice 1 | `06ed434 feat: Job model and state enum (slice 1)`, 10 file / 1004 dòng, gồm `ferrisqueue/` + `docs/` **[C]** |

⇒ Đóng **R1** (crate chưa commit), **R5** (docs staged rỗng), **R2** (fmt drift), **R3** (`Job` thiếu `Debug`); F2/F5 của US-1 đã xử lý.

### Việc đã làm

1. **Chốt decision gate của US-2** (`docs/us/US-02-enqueue.md` §7): DG-1 → **E2**, DG-2 → `capacity = 0` hợp lệ, DG-3 → chỉ `len`/`is_empty`/`capacity`.
2. **`test-engineer` viết 13 test** từ AC1–AC8, không từ implementation giả định. Test chỉ quan sát `len()`/`is_empty()`/`capacity()` — nhóm có ghi rõ **scope note** về cái không quan sát được.
3. **`learning-mentor`** giải thích `&mut self` (exclusive borrow), `Result` vs exception/panic, custom error enum.
4. **Người học implement** toàn bộ thân hàm: `new`, `capacity`, `len`, `is_empty`, `enqueue`.
5. **Verify:** `cargo test` 21 passed; `cargo clippy --all-targets` sạch; `cargo fmt --check` sạch.
6. **`code-reviewer`** review độc lập → 6 finding, tất cả Low, **không blocking**; xác nhận invariant đúng ở capacity `0`, `1`, `usize::MAX`, gọi lặp.
7. **Vá:** F1 (module doc "Slice 1") do `lead`; F2 (comment AC7 hứa quá về identity) + F3 (+2 test rẻ) do `test-engineer`. Còn mở: **F1b** (doc `# Errors` cho `enqueue`), **F5** (dòng trống giữa method). **F4** deferred sang US-3.
8. **Mutation testing** trên bản copy của crate để kiểm chứng chất lượng bộ test (**[A]** — bản copy đã xoá, không có artifact trong repo).

### Phân vai agent

| Agent | Đã làm |
|---|---|
| `lead` | Chốt phạm vi, cập nhật module doc (F1), điều phối, chạy verify |
| `test-engineer` | 13 test US-2 + vá F2/F3 (+2 test) |
| `learning-mentor` | `&mut self`, `Result` vs panic, custom error enum |
| `code-reviewer` | Review độc lập, 6 finding Low, 0 blocking; xác nhận invariant |
| `project-archivist` | Ghi D9–D11, cập nhật 5 tài liệu, đối chiếu repo với mô tả của `lead` |
| **Người học** | **Tự implement toàn bộ production code**; tự sửa 2 bug của mình |

### Phát hiện quan trọng

- **Invariant sống ở đúng một cửa.** `jobs.len() <= capacity` chỉ có thể bị phá bởi `enqueue`; `dequeue` (US-3) sẽ mở cửa thứ hai làm `len()` **giảm** ⇒ phải rà lại invariant lúc đó. Field private là điều kiện cần: nếu `jobs` là `pub`, invariant có thể bị phá từ ngoài và không test nào bảo vệ được.
- **Guard `len() >= capacity` không có phép cộng** ⇒ loại bỏ cả lớp bug overflow ở `usize::MAX`. Dùng `len() + 1 > capacity` sẽ thêm một chỗ có thể sai.
- **"Không mất job im lặng" được chặn hai lớp:** type-level (`Job` chỉ có thể rời hàm khi nằm trong `Err`) và lint-level (`Result` có `#[must_use]`).
- **`capacity()` phải là method, không thể là field `pub`** — field `pub` cho phép gán và phá invariant ở cửa thứ hai.
- **Giới hạn quan sát identity (mở, xem R7):** bộ test chứng minh được job trở về với **giá trị** nguyên vẹn, nhưng **không** phân biệt được "job gốc" với "job dựng lại giống hệt" — vì `Job` không có `id` (D1) và `QueueError` không `PartialEq` được (D9/D6). Đóng gap này cần `id`, tức QG-1.
- **Bài học mutation testing — phân biệt test yếu với equivalent mutant:** lead từng dặn "push trước rồi kiểm tra là bug"; mutant push→check→`pop_back` undo **sống** vì hành vi quan sát được giống hệt "kiểm tra trước". Đó là **equivalent mutant**, không phải bug. Kết luận: test ràng buộc **behavior**, không ràng buộc **cấu trúc code**.
- Hai mutant sống **có chủ đích** (dựng lại `Job` từ `name()`; `push_front` thay `push_back`) chính là **bằng chứng định lượng** cho R7 và cho việc FIFO chưa quan sát được tới US-3.

### Vấn đề gặp

Hai lỗi người học **tự tìm ra và tự sửa** (**[A]** — theo báo cáo của `lead`, không có artifact lỗi trong repo):

1. **Nhầm `Queue::len()` với `VecDeque::capacity()`** — do field private `capacity` trùng tên method `VecDeque::capacity()` (**F4**, footgun có thật, không phải giả định). Sửa thành `self.jobs.len()`. Đây là lý do F4 được defer nhưng **không** bị bỏ: field sẽ đổi tên thành `max_jobs` ở US-3.
2. **`is_empty()` viết thành `match self.jobs.is_empty() { true => true, false => false }`** — thói quen từ ngôn ngữ khác (viết tường minh mọi nhánh). Sửa thành trả thẳng `self.jobs.is_empty()`. Bài học: `bool` đã là `bool`, `match` ở đây chỉ thêm chỗ sai.

Ngoài ra: module doc còn nói "Slice 1" sau khi đã thêm `Queue` (**F1**, đã sửa); comment test AC7 hứa "identity" trong khi test chỉ quan sát được name + state (**F2**, đã sửa thành scope limit tường minh).

### Learning progress — bổ sung so với phiên #1

Phiên #1 ghi "chưa chạm tới: `&mut self`, error types kiểu enum, …"; phiên #2 đã chạm các mục sau (mức **đã thực hành**, chưa thành thạo):

**Ownership & borrowing**

- **`&mut self` = exclusive borrow**: khi đang `enqueue`, **không tồn tại** `&Queue` nào khác. Khác biệt cốt lõi với Java/C# (nhiều tham chiếu cùng object).
- **Ownership mang value ra ngoài qua `Err`**: đưa `job` vào biến thể lỗi chính là move nó ra khỏi hàm; chỉ **một** trong hai nhánh `Ok`/`Err` được giữ `job`.
- Vì sao `enqueue` cần `&mut self` còn 3 accessor chỉ cần `&self`.

**Error handling**

- `Result<T, E>` cho **recoverable failure** — queue đầy là chuyện bình thường, không phải bug ⇒ không `panic!`.
- **Custom error enum** thay `String`: caller `match`/`matches!` được, không so sánh chuỗi.
- **`#[must_use]`** trên `Result` — bỏ qua kết quả là warning, không phải im lặng.
- Named field (`Full { rejected }`) + pattern `{ .. }` để tiến hoá error mà không phá call site.

**Collections**

- **`VecDeque` vs `Vec`**: `pop_front` là `O(1)` ở `VecDeque`; chọn `VecDeque` **bây giờ** để US-3 dùng được. `VecDeque::new()` ≠ `with_capacity(n)`.

**Design**

- **Invariant + single choke point**: bất biến chỉ có giá trị khi chỉ có **một** chỗ phá được nó.
- **Accessor chỉ để test = scope creep** (D11); observability phải đến từ nhu cầu domain.
- **Method vs field `pub`**: cùng dữ liệu, nhưng method không cho ghi ⇒ không phá invariant.

**Testing**

- `matches!` khi error **không** `PartialEq` được — và hiểu **vì sao** (derive lan theo payload, D6).
- **Mutation testing** như công cụ đo chất lượng test; phân biệt mutant bị giết / sống / equivalent.
- Test **không** được giả vờ quan sát điều API không cho quan sát (scope note).

**Chưa chạm (để sau):** generics, trait objects (`impl Trait`), `Display` + `std::error::Error` (US-6), lifetime tường minh trên signature, `Option` vs `Result` (US-3), borrow splitting (US-5), concurrency.

### Quyết định đã chốt

| ID | Nội dung ngắn |
|---|---|
| **D9** | Queue đầy **trả job về** trong `QueueError::Full { rejected: Job }` (E2). Loại E1 (drop im lặng) và E3 (`&Job` + clone, trái D6). Hệ quả: `QueueError` **không** `PartialEq` được ⇒ test dùng `matches!`. Tiền lệ std: `mpsc::SendError<T>` |
| **D10** | `capacity == 0` **hợp lệ** — từ chối mọi job, không panic, không special-case. Loại `NonZeroUsize` (buộc `new` fallible) và reject trong `new` |
| **D11** | Accessor US-2 chỉ `len`/`is_empty`/`capacity`; **không** `iter()`/`peek()`/`dequeue()`. `iter()` chỉ để test dễ hơn = scope creep; `dequeue` thuộc US-3 |

D8 được bổ sung **evidence mutation testing** (không sửa nội dung cũ).

### Review outcome

- **Không có finding Critical/High. 0 blocking. US-2 accepted.**
- 6 finding, tất cả **Low**: F1 (module doc) đã sửa; F1b (doc `# Errors`) **mở** — bài tập viết contract bằng lời; F2 (comment AC7) đã sửa; F3 (+2 test) đã sửa; F4 (`capacity` trùng tên) **deferred US-3**; F5 (dòng trống) **mở**, nit; F6 (`DECISIONS.md` thiếu D9–D11) **đã ghi** trong phiên này.

> **Cảnh báo đánh số:** finding được đánh số **lại từ F1 cho mỗi lần review**. F1–F6 của phiên #1 **không** liên quan gì tới F1–F6 của phiên #2 (ví dụ F1 phiên #1 = thiếu test empty-name, F1 phiên #2 = module doc lỗi thời). Khi trích dẫn, luôn ghi kèm phiên/US.

### Việc chưa xong

| # | Việc | Ai |
|---|---|---|
| 1 | **Commit US-2** — `lib.rs` + `docs/` đang ở working tree, `HEAD` vẫn là slice 1 (R6) | Người học |
| 2 | Doc `# Errors` cho `enqueue` (F1b) | Người học |
| 3 | Dòng trống giữa các method trong `impl Queue` (F5) | Người học |
| 4 | Đổi `capacity` → `max_jobs` (F4) | Người học, ở US-3 |
| 5 | Chốt QG-1 (identity) **trước** US-3 | Người học |
| 6 | Tách `src/job.rs` + `src/queue.rs` (QG-4, 565 dòng > ngưỡng 250) | `lead` đề xuất, người học quyết |
| 7 | 3 câu hỏi hiểu biết của `code-reviewer` từ phiên #1 — **vẫn chưa trả lời** | Người học |

### Next action

1. Người học: `git add` + commit US-2 (đóng R6, tạo baseline 565 dòng / 21 test).
2. Người học: chốt QG-1 — "US-3 có cần phân biệt *job nào*, hay chỉ cần *một* job?" Nếu cần ⇒ quyết `Job` có `id` (supersede D1); nếu không ⇒ ghi giới hạn bằng văn bản và chấp nhận.
3. Phiên sau: US-3 — **bước 0 là tách module** (thuần cơ học), rồi `test-engineer` viết test `dequeue` FIFO, `learning-mentor` giải thích `Option` vs `Result` và move khỏi collection.

### Ghi chú cho phiên sau

- **Baseline mới:** `lib.rs` **565 dòng** (production 75), **21 test** (8 US-1 + 13 US-2), clippy + fmt sạch **[C]**.
- **Đừng tin docs cũ về git:** `PROJECT_STATE.md` phiên #1 nói "R1 — crate chưa từng được commit"; điều đó **không còn đúng** từ `06ed434`. Luôn chạy `git status` trước khi kết luận.
- **Acceptance chỉ nằm trong working tree:** US-2 accepted về review, nhưng `HEAD` = slice 1. Nếu thấy `lib.rs` 565 dòng mà `git status` sạch thì **có ai đó đã commit** — cập nhật lại dòng này.
- **`AGENTS.md` vẫn untracked** — nếu muốn luật dự án đi cùng lịch sử git thì cần `git add`.
- **Điểm cần khai thác:** R7/QG-1 là cơ hội học tốt nhất còn lại của milestone 1 — "entity vs value" giờ có **bằng chứng quan sát được**, không còn là câu hỏi lý thuyết (mutation testing đã chứng minh test không phân biệt được instance).
