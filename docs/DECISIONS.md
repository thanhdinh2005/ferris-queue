# DECISIONS — FerrisQueue

Nhật ký quyết định kỹ thuật. Mỗi quyết định ghi lại **cái gì**, **vì sao**, **đã loại gì**, và **cái giá phải trả**.

Quy tắc duy trì:
- Quyết định **không bị sửa** sau khi chốt. Khi thay đổi, thêm mục mới và ghi `Supersedes: Dx`.
- Quyết định có thể bị thách thức. Ghi lại disagreement thay vì làm phẳng nó (`AGENTS.md` §6.4).
- Người học là người quyết định cuối cùng về trade-off.

**Trạng thái:** `Accepted` = đang có hiệu lực · `Open` = có điểm mở chờ slice sau · `Superseded` = đã bị thay thế.

---

## D1 — Slice 1 không có field `id`

**Status:** Accepted · **Open point** · Slice 1

**Decision:** `Job` chỉ có hai field: `name: String` và `state: JobState`. Không có `id`.

**Context:** Slice 1 cần một model job đơn giản, đủ để slice 2 dựng `Queue` lên trên. Danh tính (identity) của job chưa có consumer nào: chưa có `dequeue`, chưa có persistence, chưa có log/trace.

**Alternatives considered:**

1. **Caller cấp id — `Job::new(id: JobId, name: &str)`.** Loại. Đổi chữ ký công khai ngay từ slice 1 trong khi chưa ai cần `id`; đồng thời đẩy quyết định "JobId là gì" (u64? Uuid? newtype?) lên trước khi có nhu cầu thật.
2. **Tự sinh id bên trong `new` bằng counter / `AtomicU64`.** Loại. Đưa shared mutable state vào một value được thiết kế thuần (pure value). `AtomicU64` khiến `Job` không còn dễ test độc lập, khiến mọi `Job::new` phụ thuộc thứ tự toàn cục, và đi ngược ràng buộc D7 (không concurrency primitive ở tuần 1).

**Reasoning:** Nguyên tắc "thêm khi có consumer". Không có consumer → thêm `id` bây giờ chỉ tạo ra một field không ai đọc, kèm một quyết định kiểu dữ liệu bị chốt sớm và khó đổi.

**Consequences & trade-offs:**

- ✅ Slice 1 giữ được tính value-type thuần, dễ test, không global state.
- ⚠️ **Điểm mở:** `Queue` (slice 2) phải chịu trách nhiệm định danh. Hai hướng khả dĩ: `Queue` cấp id khi `enqueue`, hoặc `Queue` dùng vị trí/thứ tự làm identity tạm. Chưa chốt.
- ⚠️ Nếu sau này cần trace job xuyên qua queue → worker → log, `id` sẽ phải thêm vào `Job` và mọi chỗ khởi tạo `Job` phải cập nhật. Đây là cái giá đã biết trước, chấp nhận ở giai đoạn học.

---

## D2 — `name` lưu bằng `String`, tham số là `&str`

**Status:** Accepted · Slice 1

**Decision:** Field `name: String`. Constructor `pub fn new(name: &str) -> Self`, thân dùng `String::from(name)`.

**Context:** `Job` phải tự sở hữu tên của nó. Nếu chỉ borrow, `Job` không thể sống lâu hơn nguồn — điều này phá vỡ chính use case của một job (job phải tồn tại độc lập trong queue, kể cả khi chuỗi nguồn đã bị drop).

**Alternatives considered:**

1. **`Box<str>`** — 16 byte (fat pointer `String` là 24 byte), bất biến, encode rất đúng ý "tên không bao giờ đổi". **Đã thử và bộ test pass.** Loại vì ở tuần đầu `String` đơn giản và dễ đọc hơn; `Box<str>` là tối ưu hoá chưa cần thiết (vi phạm `AGENTS.md` §4.1 "avoid premature optimization").
2. **`impl Into<String>`** — zero-copy khi caller đã có `String`, tránh một lần cấp phát. Loại vì: chữ ký trở thành generic, khó đọc hơn ở giai đoạn này; và nó buộc phải sửa ít nhất một test đang truyền `&str`. Đây là complexity đổi lấy micro-optimization.
3. **`&'a str` + lifetime trên struct** — zero allocation. Loại vì `'a` lan ra toàn bộ API (mọi chữ ký trả về `Job` đều phải mang `'a`), và `Job` bị ràng buộc sống ngắn hơn chuỗi nguồn — mâu thuẫn trực tiếp với requirement.

**Reasoning:** Ưu tiên rõ ràng và dễ đọc ở tuần 1 hơn micro-optimization. `String` là kiểu người học đã hiểu; nó thể hiện đúng ownership model mà slice 1 muốn dạy.

**Consequences & trade-offs:**

- ✅ `Job` tự sở hữu dữ liệu, **không mang lifetime parameter** — API sạch.
- ✅ Caller truyền được cả `&String` (nhờ deref coercion `&String → &str`) và `&str` literal.
- ⚠️ Mỗi `Job::new` cấp phát một `String` (heap allocation). Với job scheduler học tập thì không đáng kể; với hàng triệu job thì `Box<str>` hoặc `Arc<str>` sẽ tốt hơn — ghi lại làm điểm mở.
- ⚠️ `Box<str>` vẫn là lựa chọn hợp lệ về mặt kỹ thuật; quyết định chọn `String` là **thẩm mỹ + sư phạm**, không phải vì `Box<str>` sai.

---

## D3 — `Job::new` infallible, không trả `Result`

**Status:** Accepted · **Open point** · Slice 1

**Decision:** `pub fn new(name: &str) -> Self`. Không có `Result`, không có `Option`.

**Context:** Ở slice 1 không có invariant nào cần kiểm tra. Tên rỗng hợp lệ (D4), tên không trim, không normalize, unicode giữ nguyên.

**Alternatives considered:**

1. **`new(name: &str) -> Result<Self, JobError>`** — loại, vì chưa có điều kiện lỗi nào để báo. `Result` với một error type không bao giờ được trả về là noise: caller phải xử lý một nhánh không tồn tại.
2. **`new(name: &str) -> Option<Self>`** — loại cùng lý do; và `Option` còn mất ngữ nghĩa "vì sao thất bại".

**Reasoning:** `AGENTS.md` §4.3: `Result<T, E>` dành cho **recoverable failure thật**. Khi chưa có failure mode thật, chữ ký infallible là chữ ký trung thực nhất. Thêm `Result` "để sau này cần" là speculative generality.

**Consequences & trade-offs:**

- ✅ Chữ ký đơn giản; test không phải unwrap; API không hứa điều nó không làm.
- ⚠️ **Điểm mở:** nếu sau này cần validation (ví dụ: tên không được rỗng, hoặc giới hạn độ dài), ràng buộc đó nên đặt ở **biên `Queue::enqueue`** — nơi đã có `QueueError` — chứ không phải trong `Job::new`. Lý do: `Job` là value thuần; `Queue` mới là nơi có policy. Nhưng đây là quyết định của slice 2, chưa chốt.
- ⚠️ Nếu validation buộc phải nằm trong `Job::new` (ví dụ invariant "không có job nào tên rỗng tồn tại"), thì D3 và D4 sẽ bị **supersede** — đó là lý do D4 được khoá bằng test.

---

## D4 — Tên rỗng `""` là hợp lệ, lưu verbatim; không trim, không normalize

**Status:** Accepted · Slice 1

**Decision:** `Job::new("")` thành công. Tên được lưu **nguyên văn**: không `.trim()`, không lowercase, không Unicode normalize. Khoá bằng test `job_accepts_and_keeps_an_empty_name` và `job_name_is_kept_verbatim_without_trimming`.

**Context:** Requirement không nói tên phải non-empty. Repo là learning project, không có consumer nào phụ thuộc vào việc tên phải "có nghĩa". Đồng thời, `trim()` và normalize là những transform **âm thầm** — chúng phá nguyên tắc "cái tôi đưa vào là cái tôi đọc ra".

**Alternatives considered:**

1. **Reject tên rỗng** — loại ở slice 1, vì chưa có yêu cầu và sẽ buộc `new` phải fallible (mâu thuẫn D3).
2. **Trim tự động** — loại: transform ẩn, làm test `job_name_is_kept_verbatim_without_trimming` không thể tồn tại, và khiến hành vi phụ thuộc vào input một cách không quan sát được từ chữ ký.
3. **Normalize Unicode (NFC)** — loại: cần dependency hoặc code phức tạp, vi phạm D7, và chưa có use case.

**Reasoning:** "Không làm gì" là một quyết định, và ở đây nó là quyết định đúng: storage layer giữ nguyên dữ liệu, policy (nếu có) thuộc layer khác.

**Consequences & trade-offs:**

- ✅ Hành vi dễ đoán, dễ test, không có magic.
- ⚠️ Người dùng API có thể vô tình tạo job tên rỗng hoặc tên có khoảng trắng thừa. Đây là **trách nhiệm của caller**, không phải của `Job`.
- 🔒 **Test khoá hành vi:** nếu slice sau ai đó thêm `trim()` hoặc validation vào `Job::new`, test sẽ fail ngay và buộc phải ra quyết định có ý thức thay vì regression âm thầm. Đây là mục đích chính của 2 test verbatim.

---

## D5 — Derive trên `JobState`: `Debug, Clone, Copy, PartialEq`

**Status:** Accepted · **Open point** · Slice 1

**Decision:** `#[derive(Debug, Clone, Copy, PartialEq)]` trên `pub enum JobState`.

**Context:** `state(&self) -> JobState` cần trả field `state` từ sau `&self`. Không có `Copy`, đây là move out of shared reference → **`E0507`**. Ngoài ra test cần `PartialEq` để so sánh, và `Debug` để message `assert_eq!`/`assert_ne!` có nghĩa.

**Alternatives considered:**

1. **Chỉ `Debug, Clone, PartialEq`, trả `JobState` bằng `.clone()`** — loại: thêm noise, và `JobState` là enum nhỏ, unit-only, không có dữ liệu heap → `Copy` là đúng bản chất.
2. **Trả `&JobState`** — loại: rò rỉ internal representation, buộc caller giữ borrow của `Job` chỉ để đọc một giá trị 1 byte.
3. **Chỉ derive `PartialEq`** — không đủ: thiếu `Debug` làm test message vô dụng; thiếu `Copy` gây `E0507`.

**Reasoning:** Hai điểm kỹ thuật cần hiểu rõ, không phải mẹo:

- **`Copy: Clone` là supertrait.** Không thể derive `Copy` mà bỏ `Clone` — compiler bắt buộc. Đây là lý do `Clone` có mặt, **không** phải vì "derive cho đủ bộ".
- **`Copy` cho phép đọc field sau `&self`** vì bản copy là implicit và rẻ (enum unit-only, 1 byte). Nếu không `Copy`, `self.state` trong `fn state(&self)` là một move từ borrowed context.

**Consequences & trade-offs:**

- ✅ `state()` trả by value, không borrow, không clone tường minh.
- ⚠️ **`Copy` khoá hình dạng enum.** `Copy` chỉ hợp lệ khi mọi biến thể đều `Copy`. Nếu slice 4 cần `Failed { reason: String }`, enum mất `Copy` → `fn state(&self) -> JobState` không còn compile → phải đổi return type (`&JobState` hoặc tách method riêng) và sửa mọi call site.
- ✅ **Hướng thay thế đã xác định trước:** tách dữ liệu lỗi ra thành field riêng của `Job` (ví dụ `failure_reason: Option<String>`), giữ `JobState` là unit-only enum. Đây là lý do field private (xem D6) có giá trị — đổi internal representation không phá API.
- ⚠️ Trade-off này **được chấp nhận có ý thức**, không phải bỏ sót. Ghi lại làm điểm mở cho slice 4.

---

## D6 — `Job` cố ý **không** derive `Clone`, `PartialEq`

**Status:** Accepted · Slice 1

**Decision:** `pub struct Job` không có derive nào. Riêng `Debug` bị hoãn có chủ đích (finding F2, người học sẽ thêm) — vì `Queue` ở slice 2 cần `Debug` để derive được `Debug` của chính nó.

**Context:** `Job` là **entity mang danh tính**, sẽ nằm trong `Queue`. Trong domain này, hai job trùng tên **không phải** cùng một job.

**Alternatives considered:**

1. **`#[derive(Clone)]`** — loại. Khuyến khích nhân bản danh tính. Với người có nền Java/C#, `Clone` là cái nút dễ bấm nhất khi gặp borrow-checker error, và nó thường là **sai**: một job bị clone là hai job, và queue sẽ chứa một trong hai mà không ai biết cái nào là "thật".
2. **`#[derive(PartialEq)]`** — loại. Hai `Job` cùng `name` và cùng `state` tại hai thời điểm khác nhau sẽ được coi là bằng nhau. Điều này phá vỡ ngữ nghĩa identity: `job_a == job_b` trả `true` không có nghĩa chúng là cùng một job.
3. **`#[derive(Clone, PartialEq)]` đầy đủ "cho tiện"** — loại, cùng lý do trên.

**Reasoning:** Đây là quyết định **"không làm gì cả" có chủ đích**. Việc thiếu một derive là một tuyên bố về domain: `Job` có identity, không phải một bag of values. Trong Rust, derive là opt-in nên "không derive" là trạng thái mặc định — nghĩa là không cần viết gì để bảo vệ quan điểm này, chỉ cần **không** viết.

**Consequences & trade-offs:**

- ✅ Không thể vô tình nhân bản job.
- ✅ Không thể so sánh hai job khác identity bằng `==`.
- ⚠️ Test hiện tại **không** so sánh `Job` với `Job` — chúng so sánh `job.name()`, `job.state()` ở mức field. Đây là thiết kế test đúng: test không phụ thuộc vào việc `Job: PartialEq`.
- ⚠️ `Queue` (slice 2) sẽ cần suy nghĩ về cách định danh job khi `Job` không so sánh được — điều này **liên kết trực tiếp với D1** (không có `id`). Hai điểm mở này phải được giải cùng nhau.
- ⚠️ `assert_eq!(job1, job2)` trong test tương lai sẽ không compile. Đó là **hành vi mong muốn**, không phải hạn chế cần workaround.

---

## D7 — Ràng buộc công nghệ của tuần 1

**Status:** Accepted · Tuần 1

**Decision:** Trong tuần đầu:

- Chỉ `std`. **Không** external dependency (`[dependencies]` rỗng).
- **Không** `async` / không async runtime.
- **Không** `Arc`, `Rc`, `Mutex`, `RefCell`.
- **Không** `unwrap()` / `expect()` trên production path (trong `#[cfg(test)]` thì được phép).

**Context:** Người học có nền Java/C# mức khá, Rust vài ngày. Những primitive trên đều là **lối thoát hợp lệ** khỏi bài toán ownership — nhưng dùng chúng trước khi hiểu ownership sẽ biến chúng thành công cụ trốn tránh, và tạo ra thói quen khó sửa.

**Alternatives considered:**

1. **Cho phép `Arc<Mutex<...>>` ngay từ slice 1** — loại. Sẽ khiến người học "giải" mọi borrow error bằng cách bọc trong `Mutex`, học được cú pháp nhưng không học được ownership.
2. **Cho phép crate tiện ích (serde, anyhow, uuid)** — loại ở tuần 1. `uuid` đặc biệt nguy hiểm vì nó **giải sẵn** câu hỏi D1 (định danh job) — đúng câu hỏi mà người học cần tự trả lời.

**Reasoning:** `AGENTS.md` §4.2 nói rõ: không introduce `Rc`/`Arc`/`RefCell`/`Mutex` để work around một ownership design chưa hiểu. Quy tắc vận hành:

> Nếu ở giai đoạn này bạn thấy **cần** những thứ trên, đó là dấu hiệu **thiết kế ownership chưa rõ** — không phải thiếu công cụ.

**Consequences & trade-offs:**

- ✅ Bài toán bị giới hạn đúng mức, buộc phải hiểu borrow/move/lifetime.
- ⚠️ Có thể khiến một số thiết kế trở nên bất khả thi tạm thời (ví dụ shared queue giữa nhiều worker). Đó là **mục đích**, không phải hạn chế — những bài toán đó thuộc slice sau khi concurrency được dạy có chủ đích.
- ⚠️ Ràng buộc này là **của tuần 1**, không phải vĩnh viễn (`AGENTS.md` §8: đừng coi quyết định ban đầu là vĩnh cửu). Khi concurrency được dạy, D7 sẽ được supersede bằng một quyết định mới có lý do riêng cho từng primitive.

---

## D8 — Bộ test là acceptance contract của slice

**Status:** Accepted · Slice 1

**Decision:** 8 test là **hợp đồng nghiệm thu** của slice 1, không phải minh hoạ. Test được viết ở mức **behavior**, và một số test mang ràng buộc **compile-time**.

**Context:** Workflow là AI-assisted reverse TDD (`AGENTS.md` §5.3): AI viết test, người học implement. Trong mô hình này, test là **specification thực thi được** — chất lượng test quyết định chất lượng spec.

**Test design principles đã áp dụng:**

1. **Behavior-level, không assert internal representation.** Test đọc qua `name()` / `state()`, không đụng vào field. Hệ quả trực tiếp: đổi `String` → `Box<str>` (D2) **không phá test nào** — điều này đã được kiểm chứng khi cân nhắc D2.
2. **Compile-time fence.** Test `job_state_exposes_exactly_the_four_required_variants` dùng `match` liệt kê đủ 4 biến thể, **không có wildcard arm** → thêm/bớt/đổi tên biến thể là **lỗi compile `E0004`**, không phải fail âm thầm. Kèm `const _: fn(JobState) = is_named_exhaustively;` để neo hàm vào thời điểm biên dịch (tránh dead-code warning và đảm bảo nó thực sự được kiểm).
3. **Runtime half thật sự có ý nghĩa.** Nửa runtime dùng `assert_ne!` **pairwise** trên `[Pending, Running, Done, Failed]` để chứng minh 4 trạng thái phân biệt thật qua `PartialEq` — không chỉ lặp lại định nghĩa enum.
4. **Edge case là test riêng, không phải comment.** Unicode, verbatim/không trim, tên rỗng, job sống lâu hơn `String` nguồn — mỗi cái một test.
5. **Test khoá quyết định.** `job_accepts_and_keeps_an_empty_name` tồn tại để **bảo vệ D4** khỏi regression âm thầm.

**Alternatives considered:**

1. **Test assert trực tiếp field** — loại: coupling với implementation, và như đã nói, sẽ phá khi đổi `String` → `Box<str>`.
2. **Test 8 chỉ assert `PartialEq` derive hoạt động (bản gốc)** — loại sau review (finding F6): nửa tautology, không chứng minh điều gì về domain.
3. **`match` có wildcard `_ => {}`** — loại: wildcard làm mất toàn bộ giá trị bảo vệ của exhaustive match. Đây chính là điều test muốn tránh.

**Reasoning:** Một test chỉ có giá trị khi nó **có thể fail vì lý do đúng**. Test tautology (luôn pass bất kể implementation) là chi phí bảo trì không mang lại bảo vệ. Ưu tiên test có "failure mode" rõ ràng, kể cả khi failure mode đó là compile error.

**Consequences & trade-offs:**

- ✅ Bộ test đóng vai specification: người học implement tới khi xanh = đã thoả requirement.
- ✅ Thêm biến thể vào `JobState` mà quên xử lý → **không build được**, không phải phát hiện muộn lúc runtime.
- ⚠️ Test compile-time không cho biết "cái gì sai" rõ như runtime assertion — người học phải đọc `E0004` và hiểu đó là **tín hiệu thiết kế**, không phải lỗi cú pháp.
- ⚠️ Bộ test là **proposal**, không phải specification bất khả xâm phạm (`AGENTS.md` §5.3 Test Ownership). Người học phải hiểu mỗi test kiểm gì và vì sao kỳ vọng đó đúng. Không được sửa test để implementation sai pass — nhưng có quyền thách thức test nếu assumption của test sai requirement.
- ⚠️ Test 6 (`a_job_outlives_the_string_it_was_built_from`) là **hàng rào compile-time chống lại D2 alternative 3** (`&'a str` + lifetime). Nếu ai đó đổi sang `Job<'a>`, pattern `let job = { let owned_name = String::from(..); Job::new(&owned_name) };` **không compile** — `error[E0597]: 'owned_name' does not live long enough`. Điều này đã được **kiểm chứng thực nghiệm** tại checkpoint (probe riêng, không đụng vào source của crate), nên đây là bảo vệ thật chứ không phải bảo vệ tưởng tượng.

---

## Bảng tra nhanh

| ID | Quyết định | Status | Liên quan |
|---|---|---|---|
| D1 | Không có field `id` | Accepted, **open point** | D6, slice 2 |
| D2 | `String` + `&str` | Accepted | D4, D8 |
| D3 | `new` infallible | Accepted, **open point** | D4, slice 2 (`QueueError`) |
| D4 | Tên rỗng hợp lệ, verbatim | Accepted | D3, D8 |
| D5 | `Debug, Clone, Copy, PartialEq` trên `JobState` | Accepted, **open point** | slice 4 (`Failed` dữ liệu) |
| D6 | `Job` không `Clone`/`PartialEq` | Accepted | D1 |
| D7 | Ràng buộc tuần 1 | Accepted | toàn bộ |
| D8 | Test là acceptance contract | Accepted | D2, D4 |

**Open points cần giải ở slice 2:** định danh job (D1 + D6) và vị trí validation (D3).
