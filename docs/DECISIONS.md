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

**Evidence bổ sung (2026-12-11, US-2) [A]:** nguyên tắc "test có failure mode thật" đã được kiểm chứng bằng **mutation testing** trên bản copy của crate (không đụng source): mỗi mutant dưới đây đều **bị test giết**, tức bộ test thật sự có khả năng phát hiện sai lệch.

| Mutant | Số test giết |
|---|---|
| `enqueue`: `len() >= capacity` → `len() > capacity` (off-by-one) | 6 |
| `len()` trả `self.jobs.capacity()` thay vì `self.jobs.len()` | 5 |
| Bỏ hẳn phần kiểm tra capacity | 6 |
| `new()` bỏ qua tham số `capacity` | 6+ |
| `impl Debug` viết tay, không in `jobs` | 1 (test mới của F3) |

Hai mutant **sống có chủ đích**, và lý do chúng sống chính là nội dung của mục này:

1. **Trả `Job::new(rejected.name())` (dựng lại) thay vì trả job gốc.** Sống, vì `Job` không có `id` nên "cùng giá trị" và "cùng instance" là **quan sát được y hệt nhau** từ ngoài. Đây không phải test yếu; đây là **chân trời quan sát** của API hiện tại (D1/D11, risk R7).
2. **`push_front` thay `push_back`.** Sống, vì thứ tự FIFO **chưa quan sát được** khi chưa có `dequeue` (US-3). Test chỉ đếm, không đọc vị trí.

**Bài học:** một mutant sống có thể là (a) test yếu, hoặc (b) **equivalent mutant** — code khác nhưng hành vi quan sát được giống hệt. Trường hợp "push trước rồi kiểm tra, nếu vượt thì `pop_back` undo" là loại (b): nghe như bug (vi phạm invariant tạm thời) nhưng với single-threaded, không panic, giá trị quan sát được trùng khớp với "kiểm tra trước". Test ràng buộc **behavior**, không ràng buộc **cấu trúc code** — đó là ranh giới đúng, không phải thiếu sót.

---

## D9 — Queue đầy thì **trả job về trong error** (E2)

**Status:** Accepted · US-2

**Decision:** `pub enum QueueError { Full { rejected: Job } }`. Khi `enqueue` từ chối, `Job` được move vào biến thể lỗi và trả về cho caller.

**Context:** `enqueue(&mut self, job: Job)` nhận `job` **by move**. Khi queue đầy, hàm đã sở hữu job; nếu error không mang nó ra thì job bị **drop** ở cuối hàm. Vế thứ hai của story US-2 là "job không bị mất trong im lặng", nên đây không phải chi tiết kỹ thuật mà là một phần của yêu cầu.

**Alternatives considered:**

1. **E1 — `QueueError::Full { capacity: usize }` (error không mang job).** Loại. Job bị drop ngay trong nhánh `Err`; API **hợp pháp hoá** việc mất dữ liệu, và không có lỗi compile nào cảnh báo. Đổi lại E1 gọn hơn: `QueueError` derive được `PartialEq`/`Eq`/`Copy` vì chỉ chứa `usize`, test viết `assert_eq!` ngắn hơn.
2. **E3 — `enqueue(&mut self, job: &Job)` + clone bên trong.** Loại. Trái D6: `Job` cố ý **không** `Clone` vì job có identity, clone job là tạo job thứ hai. Để E3 chạy được sẽ phải thêm `#[derive(Clone)]` **chỉ để lách borrow checker** — đúng kiểu quyết định derive theo phản xạ mà D6 ngăn.

**Reasoning:** Hai lớp bảo vệ thay vì một. (a) *Type-level:* giá trị của `Job` chỉ có thể rời `enqueue` bằng cách nằm trong `Err`, nên "làm mất job" không diễn đạt được trong type system. (b) *Lint-level:* `Result` có `#[must_use]`, nên bỏ qua `Result` mà không `let _ =` là warning. Tiền lệ trong `std`: `mpsc::SendError<T>` cũng mang value về cho caller với đúng lý do này.

**Consequences & trade-offs:**

- ✅ Job không bao giờ bị mất im lặng; caller giữ được giá trị để retry hoặc log.
- ⚠️ **`QueueError` không `PartialEq` được**, vì `Job` không `PartialEq` (D6) và derive lan theo payload. Test buộc phải dùng `matches!(&result, Err(QueueError::Full { .. }))` hoặc `match` — đây là hệ quả của D6, **không** phải lỗi của người implement. Muốn `assert_eq!` trên error sẽ phải làm `Job: PartialEq`, tức supersede D6.
- ⚠️ Error enum giờ chứa **domain type**, không chỉ dữ liệu nguyên thuỷ. Hệ quả: `QueueError` không `Copy`, kích thước ~`size_of::<Job>()`, và mỗi lần trả lỗi là một lần move `String` — không cấp phát thêm, nhưng error không còn "rẻ".
- ✅ Dùng **named field** `rejected` thay vì tuple variant: pattern `Full { .. }` trong test vẫn sống nếu sau này thêm field (ví dụ `capacity`) mà không phá call site.
- ⚠️ `Debug` vẫn khả dụng (`Queue`, `QueueError`, `Job` đều `Debug`), nên message lỗi trong test đọc được — đây là điều US-2 cần, và là lý do P1 (thêm `Debug` cho `Job`) phải xong trước.

---

## D10 — `capacity == 0` là cấu hình hợp lệ

**Status:** Accepted · US-2

**Decision:** `Queue::new(0)` tạo queue **hợp lệ**; queue đó từ chối mọi `enqueue`, không panic, không special-case trong code. Khoá bằng test `zero_capacity_queue_rejects_every_enqueue_and_stays_empty` và `job_rejected_by_a_zero_capacity_queue_is_also_handed_back`.

**Context:** Boundary `0` luôn là chỗ dễ sinh bug off-by-one, và cũng là chỗ hay bị "sửa" bằng cách cấm hẳn. Cần một quyết định tường minh thay vì để nó rơi ra từ implementation.

**Alternatives considered:**

1. **`new(capacity: NonZeroUsize) -> Self`.** Loại. "Make illegal states unrepresentable" áp dụng **đúng chỗ** về mặt lý thuyết, nhưng nó đổi chữ ký công khai và buộc caller xử lý `Option`/`Result` ở mọi chỗ khởi tạo — trong khi chưa có yêu cầu nào nói queue 0 chỗ là vô nghĩa.
2. **`new(capacity: usize) -> Result<Self, QueueConfigError>`, reject `0`.** Loại cùng lý do, cộng thêm: biến một cấu hình **dùng được** (và tự đúng theo guard hiện tại) thành lỗi khởi tạo, tức thêm một error type chỉ để cấm một giá trị không gây hại.
3. **`assert!(capacity > 0)` / panic.** Loại: panic cho một input mà caller hợp pháp có thể truyền; trái `AGENTS.md` §4.3 (phân biệt expected failure với programming error).

**Reasoning:** Guard `self.len() >= self.capacity()` đã đúng với `0` **mà không cần một dòng code riêng** — `0 >= 0` là `true` nên mọi `enqueue` vào nhánh `Err`. Một cấu hình không cần nhánh đặc biệt thì không nên bị cấm: cấm nó là thêm code, thêm error type, và thêm một trạng thái mà test phải mô tả. Guard dùng `>=` chứ không dùng `len() + 1 > capacity` cũng có chủ đích: **không có phép cộng** nên không tồn tại lớp lỗi overflow ở `usize::MAX`.

**Consequences & trade-offs:**

- ✅ Không có special-case, không panic, không thêm error type. Invariant `len <= capacity` đúng ở biên `0`.
- ✅ Code không có phép cộng trên `usize` ⇒ loại bỏ cả lớp bug overflow, kể cả khi `capacity == usize::MAX`.
- ⚠️ Caller có thể vô tình tạo một queue "chết" (mọi `enqueue` trả `Err`, mọi job bị trả lại). Đây là **trách nhiệm của caller**, cùng loại với D4 (tên rỗng hợp lệ): storage/queue không áp policy, policy thuộc layer trên.
- ⚠️ Nếu sau này có yêu cầu "queue phải nhận được ít nhất 1 job", quyết định này bị **supersede** bằng `NonZeroUsize` — và lúc đó phải sửa `new` + mọi call site. Ghi lại làm điểm mở có ý thức.

---

## D11 — Accessor của US-2 chỉ gồm `len`, `is_empty`, `capacity`

**Status:** Accepted · US-2

**Decision:** `Queue` công khai đúng 5 method ở US-2: `new`, `capacity`, `len`, `is_empty`, `enqueue`. **Không** `iter()`, `peek()`, `dequeue()`. Khoá bằng việc bộ test chỉ dùng 5 method đó (không test nào cần thêm accessor để quan sát).

**Context:** Bộ test muốn kiểm "job nào đang nằm trong queue" sẽ rất tự nhiên khi thêm `iter()`. Nhưng API công khai là hợp đồng **vĩnh viễn hơn** test: thêm một accessor chỉ để test dễ viết là thêm bề mặt API cho một nhu cầu không tồn tại ngoài test.

**Alternatives considered:**

1. **Thêm `iter(&self) -> impl Iterator<Item = &Job>`.** Loại. (a) Scope creep: không AC nào của US-2 cần nó. (b) Nó khiến test có thể assert **nội dung và thứ tự** queue — tức test bám vào internal representation, đúng thứ D8 §"behavior-level" muốn tránh. (c) `impl Trait` trong return position và borrow của iterator là chủ đề của slice sau, không nên xuất hiện như một tiện ích test.
2. **Thêm `peek(&self) -> Option<&Job>`.** Loại. `peek` chỉ có nghĩa cùng lúc với `dequeue` (US-3); thêm trước là đoán trước thiết kế của US-3.
3. **Thêm `dequeue` ở US-2 "cho tiện".** Loại. Đó là toàn bộ nội dung US-3, và nó mở cửa thứ hai làm `len()` giảm — cần một lượt rà invariant riêng (§2.3 của spec).

**Reasoning:** Observability phải đến từ API mà **domain** cần, không phải từ nhu cầu của test. `capacity()` là method chứ không phải field `pub` vì field `pub` cho phép gán `queue.capacity = ...` và phá invariant ở một cửa thứ hai; method chỉ đọc nên không thể phá gì.

**Consequences & trade-offs:**

- ✅ API nhỏ, không có accessor "chỉ để test"; test chỉ quan sát **số lượng**, nên đổi internal representation (`VecDeque` → `Vec`, thêm field, đổi tên field) **không phá test nào** — đây là điều kiện để F4 (rename `capacity` → `max_jobs`) là việc rẻ ở US-3.
- ⚠️ **Giới hạn quan sát là gap thật, không phải bỏ sót:** bộ test chứng minh được *bao nhiêu* job trong queue và *job có được trả về nguyên vẹn giá trị*, nhưng **không** chứng minh được *đúng instance đó* đang nằm trong queue (xem risk R7 trong `PROJECT_STATE.md`).
- ⚠️ Nhu cầu `iter()`/`Display` có thật sẽ xuất hiện ở **US-6** — lúc đó có consumer thật, và quyết định thêm sẽ có lý do khác hẳn "test dễ hơn".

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
| D9 | Queue đầy **trả job về** trong error (E2) | Accepted | D6 (⇒ không `PartialEq`), US-3 |
| D10 | `capacity == 0` hợp lệ | Accepted | D4 (cùng triết lý "không áp policy"), D3 |
| D11 | Accessor chỉ `len`/`is_empty`/`capacity` | Accepted | D8 (behavior-level), US-3, US-6 |

**Open points còn mở sau US-2:**

| # | Điểm mở | Liên quan | Ai chốt / khi nào |
|---|---|---|---|
| 1 | **Định danh job** — bộ test US-2 không phân biệt được "job gốc" với "job dựng lại giống hệt" | D1, D6, D9, D11 | Người học — **nên xét lại trước US-3** |
| 2 | Vị trí validation tên job | D3, D4 | Người học — chưa có yêu cầu |
| 3 | Đổi tên field private `capacity` → `max_jobs` (footgun: trùng tên `VecDeque::capacity()`) | D11, review F4 | Người học — dự kiến US-3 |
| 4 | Tách `src/job.rs` + `src/queue.rs` (ngưỡng ~250 dòng đã bị vượt: **565** dòng) | QG-4 | `lead` đề xuất, người học quyết |

Điểm 1 **không** chặn US-2 (đã accepted) nhưng sẽ chặn giá trị của test US-3: `dequeue()` trả `Option<Job>` sẽ hỏi đúng câu hỏi "job nào" mà hiện chưa trả lời được.
