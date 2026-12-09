# Else Rewrite — Plan 3: Requests Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Requests end to end, as specified in spec §7 and drawn in the approved demo. This covers opening, the thread, status, assignment, handover, delivery, approval, revision, cancel and auto-approval. It also covers uploaded files, in-app notifications and opt-in web push.

**Architecture:**
- **Domain rules** live in `src/domain/requests.rs` as pure functions, tested without a database:
  - who may handle, who is on the requester side;
  - which status change is allowed;
  - who receives a notification.
- **Routes:** one module per resource (`requests`, `files`, `notifications`, `push`, `settings`). Each write runs in one transaction with `idempotency::run`, its audit row and its notification rows.
- **Files** are stored content-addressed under `DATA_DIR/files/<first 2 hex>/<sha256>`. The type is sniffed from the bytes. An upload is staged first and attached to a request item when the message, request or delivery is saved.
- **Push** is decoupled from the request transaction:
  - Notification rows carry `pushed_at`.
  - A background worker sends unpushed rows to the user's subscriptions and marks them.
  - The worker is woken after each write and also runs every 30 s.
  - The worker sends through a `PushSender` trait, so tests use a fake.
- **Frontend:** the React pages port the demo's `P.requests`, `P.request`, `P.files`, the client page's Talepler and Dosyalar tabs, and the Settings notification card.

**Tech Stack:**
- Same as Plan 2.
- New crates:
  - `infer` 0.19, for magic-byte sniffing.
  - `web-push-native` 0.4, for RFC 8291 payload encryption and the VAPID header.
  - `p256` 0.13 with features `ecdsa` and `pkcs8`, for the VAPID key pair.
  - `reqwest` 0.12 with `default-features = false` and features `rustls-tls` and `http2`, to deliver pushes.
- New axum feature: `multipart`.
- No new npm packages.

**Spec:** `docs/superpowers/specs/2026-12-08-else-rewrite-design.md` (§3 files and VAPID, §4, §7, §9 settings, §11, §13). Design: `docs/design/demo.html`. Issue: #7.

## Global Constraints

- **Request numbers:** they start at 1000 and grow by one: `MAX(number) + 1` inside the write transaction. Imported legacy numbers keep their values.
- **Targets:** `dev` means the software team, which is all admins. `partner` may name only a partner who is on a non-ended service of that client and whose status is `invited` or `active`.
- **Vocabularies.** Use these values exactly:
  - Types `bug|change|new|ads|question` (Hata, Değişiklik, Yeni iş, Reklam, Soru).
  - Priorities `normal|urgent` (Normal, Acil).
  - Statuses `new|review|working|info|approval|done|cancelled`, labelled with the demo's `RS` map.
- **Visibility (spec §4)** is enforced in SQL `WHERE`. A request the actor cannot see returns 404.
  - Admins see every request.
  - Partners see the requests of the clients visible to them (`clients_where`).
  - Clients see only their own firm's requests.
- **Handler:** an admin, or the partner named on a `partner` request.
- **Requester side:** any client user of the request's firm, or the request's opener.
- **Closed requests:** a `done` or `cancelled` request accepts no write. The server answers 409 `request_closed`.
- **Files:**
  - At most 25 MB (26 214 400 bytes) per file.
  - Allowed: PNG, JPEG, WebP, GIF, PDF, DOCX, XLSX, PPTX, TXT, CSV, ZIP, MP4, MOV, WebM and SVG.
  - The type comes from the content. A mismatched extension is rejected.
  - Every download is sent with `Content-Disposition: attachment`, `X-Content-Type-Options: nosniff` and `Content-Security-Policy: default-src 'none'; sandbox`.
- **Notifications** are sent on these events: new request, new message, delivery, approval, revision and assignment.
  - Clients are notified only about their own firm's requests.
  - Partners are notified about their clients' requests.
  - Admins are notified about `dev` requests, and about requests assigned to them.
  - The actor never notifies themself. Disabled users get nothing.
  - **No email is ever sent for these events.** The only email stays the login code.
- **Push payloads** carry only the request number, an event code and a URL path: never a title, a message or a file name.
- **Auto-approval:** after N days in `approval` with no answer, the request becomes `done`. N is the `auto_approve_days` setting (default 7, 1–90), and admins can change it.
- **Existing rules carry over:** every write sends `request_id`, every write is audited in the same transaction, and view-as rejects every write.
- **Audit:** audit rows never contain free text or file content: only action, entity and id.
- **System thread lines** store an event as JSON in `request_items.body`, for example `{"e":"status","s":"working"}`. The UI renders them in the user's language.
- **UI conventions:** the copy is Turkish and comes from the demo, through `web/src/i18n/tr.ts`. Fonts are Jost and Cormorant Garamond. Icons are Font Awesome free-solid only.
- **Tests** use synthetic data only.

## Review Focus

1. **A user reaches another firm's file by its id.** A client of firm B asks for `/api/files/{id}` of a firm A file, or a partner asks for a file of a client they do not see. Expected: 404 and no bytes. Test: `file_of_other_firm_is_404` (Task 2).
2. **A file whose extension lies.** A PNG named `invoice.pdf`, an executable named `notes.txt`, or an SVG with a `<script>`. Expected:
   - The first two get 422 `file_type_mismatch` / `file_type_not_allowed`.
   - The SVG is accepted and downloads as an attachment under the sandbox CSP.
   - Test: `sniffing_rejects_lies_and_svg_downloads_as_attachment` (Task 2).
3. **A late answer meets a closed request.** The opener approves after auto-approval already closed it, or two admins deliver at the same moment. Expected: 409 `request_closed` / `not_in_approval`, never 500. Running the auto-approve job twice adds one system line. Tests: `approve_after_auto_approval_is_409` and `auto_approve_is_idempotent` (Task 6).
4. **Attaching a staged file that is not yours.** A staged file of another user or another client, or one already attached. Expected: 422 `file_invalid`, and nothing is written. Test: `foreign_or_reused_staged_file_is_422` (Task 4).
5. **Push to a dead endpoint.** A push service answers 404 or 410. Expected: the subscription is deleted, the notification is marked pushed, and other users' pushes still go out. Test: `gone_subscription_is_removed` (Task 7).

---

## File Structure

**Backend**
- `migrations/0004_requests.sql`. It adds:
  - `notifications.pushed_at` and `files.staged_by`;
  - indexes `files_item`, `files_sha`, `requests_status` and `push_subscriptions_user`;
  - the settings row `auto_approve_days = '7'`.

  (Task 1)
- `src/domain/requests.rs`: enums, `can_handle`, `requester_side`, `status_change_allowed`, `recipients` (Task 1).
- `src/domain/visibility.rs`: adds `requests_where` and `files_where` (Task 1).
- `src/files.rs`: `sniff`, `store`, `path_of` (Task 2).
- `src/routes/files.rs`: upload, download and list (Task 2).
- `src/notify.rs`: `notify(tx, event, request_id, actor_id)` inserts notification rows and returns the recipients (Task 3).
- `src/routes/notifications.rs` (Task 3).
- `src/routes/requests.rs` (Tasks 4–5).
- `src/routes/settings.rs` (Task 6).
- `src/push.rs`: VAPID keys, `PushSender`, `WebPushSender`, `drain` (Task 7).
- `src/routes/push.rs` (Task 7).
- `src/jobs.rs`: auto-approval (Task 6) and the push worker (Task 7).
- Tests: `tests/requests_domain.rs`, `tests/files.rs`, `tests/notifications.rs`, `tests/requests.rs`, `tests/requests_flow.rs`, `tests/auto_approve.rs`, `tests/push.rs`. `tests/support/mod.rs` gains `insert_request`, `upload` and `FakePush`.

**Frontend**
- `web/src/api/requests.ts`: types, hooks, `uploadFile` (Task 8).
- `web/src/ui/FileChips.tsx`, `web/src/ui/FilePicker.tsx` (Task 8).
- `web/src/pages/requests/{RequestsPage,NewRequestDialog}.tsx` (Task 8).
- `web/src/pages/requests/{RequestPage,Thread,DeliverDialog,ReviseDialog,TransferDialog}.tsx` (Task 9).
- `web/src/pages/files/{FilesTable,FilesPage}.tsx`, the client page tabs, the nav count, the Settings notification card and `web/public/sw.js` (Task 10).
- `web/tests/e2e/requests.spec.ts` (Task 11).

---

### Task 1: Schema, request rules and visibility

**Files:**
- Create: `migrations/0004_requests.sql`, `src/domain/requests.rs`, `tests/requests_domain.rs`
- Modify: `src/db/migrate.rs` (register version 4), `src/domain/mod.rs`, `src/domain/visibility.rs`, `tests/db.rs` (expect versions `[1, 2, 3, 4]`)

**Interfaces:**
- Produces:
  - Enums, all serde `snake_case`, each with `as_str()`:
    - `pub enum Status { New, Review, Working, Info, Approval, Done, Cancelled }`
    - `Target { Dev, Partner }`
    - `ReqType { Bug, Change, New, Ads, Question }`
    - `Priority { Normal, Urgent }`
    - `Event { Created, Message, Delivered, Approved, Revision, Assigned }`
  - `pub struct ReqFacts { pub client_id: String, pub opened_by: Option<String>, pub target: Target, pub partner_id: Option<String>, pub assignee_id: Option<String>, pub status: Status }`
  - `pub fn can_handle(actor: &Actor, r: &ReqFacts) -> bool`: true for an admin, or for the partner named on a `partner` request.
  - `pub fn requester_side(actor: &Actor, r: &ReqFacts) -> bool`: true for a client user of `r.client_id`, or for the opener.
  - `pub fn status_change_allowed(from: Status, to: Status) -> bool`. A handler may set `new|review|working|info` from any of `new|review|working|info`. Every other pair is false.
  - `pub fn is_closed(s: Status) -> bool` (`done|cancelled`).
  - `pub struct Candidate { pub user_id: String, pub role: Role, pub client_id: Option<String>, pub sees_client: bool }`
  - `pub fn recipients(event: Event, r: &ReqFacts, candidates: &[Candidate], actor_id: &str) -> Vec<String>`. It returns sorted, distinct ids:
    - client users of `r.client_id`;
    - partners with `sees_client`;
    - every admin when `target = dev`, and the assignee when they are an admin.
    - `Assigned` goes to the assignee only.
    - The actor is never included.
  - `visibility::requests_where(scope) -> &'static str` (alias `r`). Partner: `EXISTS` on the `clients_where` partner condition for `r.client_id`. Client: `r.client_id = :scope`.
  - `visibility::files_where(scope) -> &'static str` (alias `f`): the same rules applied to `f.client_id`.

- [ ] **Step 1: Write the failing tests in `tests/requests_domain.rs`**

```rust
#[test]
fn handler_and_requester_side() {
    let r = facts(Target::Partner, Some("p1"), Some("c-user"));
    assert!(can_handle(&admin("a1"), &r));
    assert!(can_handle(&partner("p1"), &r));
    assert!(!can_handle(&partner("p2"), &r));
    assert!(requester_side(&client("u9", "C"), &r), "any user of the firm");
    assert!(requester_side(&partner("c-user"), &facts(Target::Dev, None, Some("c-user"))), "the opener");
    assert!(!requester_side(&admin("a1"), &r));
}

#[test]
fn status_changes_follow_the_flow() {
    use Status::*;
    assert!(status_change_allowed(New, Info));
    assert!(status_change_allowed(Info, Working));
    for to in [Approval, Done, Cancelled] { assert!(!status_change_allowed(Working, to)); }
    for from in [Approval, Done, Cancelled] { assert!(!status_change_allowed(from, Working)); }
}

#[test]
fn recipients_follow_section_7() {
    let r = facts(Target::Dev, None, Some("cu1"));
    let c = candidates(); // cu1, cu2 (client C), cx (client X), p1 sees C, p2 does not, a1, a2 admins, d1 disabled excluded upstream
    assert_eq!(recipients(Event::Message, &r, &c, "cu1"), ["a1", "a2", "cu2", "p1"]);
    let r = ReqFacts { target: Target::Partner, partner_id: Some("p1".into()), assignee_id: Some("p1".into()), ..r };
    assert_eq!(recipients(Event::Delivered, &r, &c, "p1"), ["cu1", "cu2"]);
    let r = ReqFacts { target: Target::Dev, partner_id: None, assignee_id: Some("a2".into()), ..r };
    assert_eq!(recipients(Event::Assigned, &r, &c, "a1"), ["a2"]);
}
```

- [ ] **Step 2: Run** `.superpowers/tools/cargo.sh "test --test requests_domain"`. Expected: FAIL (module missing).
- [ ] **Step 3: Write `0004_requests.sql`, `requests.rs` and the two visibility helpers.** The migration's SQL:
  - `ALTER TABLE notifications ADD COLUMN pushed_at TEXT;`
  - `ALTER TABLE files ADD COLUMN staged_by TEXT REFERENCES users(id);` A non-null value with a null `request_item_id` means the file is staged.
  - The four indexes.
  - `INSERT OR IGNORE INTO settings(key, value) VALUES ('auto_approve_days', '7');`
- [ ] **Step 4: Run** the full Rust check. Expected: PASS, and `tests/db.rs` sees 4 versions.
- [ ] **Step 5: Commit** `feat(requests): schema, request rules, recipients and visibility` with `Refs #7`.

---

### Task 2: Files: sniff, store, upload, download, list

**Files:**
- Create: `src/files.rs`, `src/routes/files.rs`, `tests/files.rs`
- Modify: `Cargo.toml` (`infer`, axum feature `multipart`), `src/lib.rs`, `src/routes/mod.rs`, `src/app.rs`, `src/jobs.rs` (hourly purge), `tests/support/mod.rs` (`pub async fn upload(t, cookie, csrf, client_id, name, bytes) -> (u16, Value)`)

**Interfaces:**
- Consumes: `files_where` (Task 1).
- Produces:
  - `pub const MAX_FILE: usize = 26_214_400;`
  - `pub enum Kind { Png, Jpeg, Webp, Gif, Pdf, Docx, Xlsx, Pptx, Txt, Csv, Zip, Mp4, Mov, Webm, Svg }` with `mime()` and `extensions()`.
  - `pub fn sniff(name: &str, bytes: &[u8]) -> Result<Kind, FileError>`. The function works as follows:
    - Binary kinds come from `infer`, which also tells DOCX, XLSX and PPTX apart from ZIP.
    - Text kinds need valid UTF-8 with no NUL byte:
      - SVG: the text, with whitespace and an optional `<?xml …?>` prolog stripped, starts with `<svg`.
      - CSV: the extension is `.csv`.
      - TXT: anything else.
    - The name's extension must be one of `kind.extensions()`. Otherwise the result is `FileError::Mismatch`.
    - A kind outside the list is `FileError::NotAllowed`.
  - `pub fn store(data_dir: &Path, bytes: &[u8]) -> io::Result<String>`. It writes `files/<sha[..2]>/<sha>` through a temp file and a rename, and returns the sha256 hex. If the file already exists, it does not write it again.
  - Routes:
    - `POST /api/files`: multipart with the fields `request_id`, `client_id` and `file`. The body limit is `MAX_FILE + 64 KiB`.
      - The client must be visible to the actor, not archived, and for client users it must be their own firm.
      - The response is `{id, name, mime, size}`.
      - It inserts a staged `files` row (`staged_by` = the actor) and the audit row `file.uploaded`.
    - `GET /api/files/{id}`: the bytes, with the Global Constraints download headers and `filename*=UTF-8''<percent-encoded>`. A staged file is visible only to its uploader.
    - `GET /api/files?client_id=`: the attached files of a visible client, newest first, as `{id, name, mime, size, request_id, request_number, uploaded_by_name, created_at}`.
  - `pub fn purge_staged(tx: &Transaction, data_dir: &Path, older_than: DateTime<Utc>) -> Result<usize, DbError>`. It deletes staged rows older than the cutoff. It removes a blob only when no other row has the same sha256. The hourly job calls it with a cutoff of now minus 24 h.
  - Errors:
    - 413 `file_too_large`;
    - 422 `file_type_not_allowed`, `file_type_mismatch` and `file_required`;
    - 404 for an invisible client or file.

- [ ] **Step 1: Write the failing tests in `tests/files.rs`.** Each test builds its fixtures from bytes in the test, such as a minimal PNG header, `%PDF-1.4` and a zip built with `std` only (a stored, uncompressed entry `word/document.xml`):
  - `upload_then_download_with_safe_headers`: checks the status, the three headers and that the body equals the upload.
  - `sniffing_rejects_lies_and_svg_downloads_as_attachment`: a PNG named `a.pdf` gives 422 `file_type_mismatch`. An ELF header named `notes.txt` gives 422 `file_type_not_allowed`. `<svg><script>alert(1)</script></svg>` named `x.svg` gives 200, and its download carries `content-disposition` starting with `attachment` and the sandbox CSP.
  - `file_of_other_firm_is_404`: a client of B and a partner without A each get 404 on the download and an empty list for `client_id=A`.
  - `oversize_upload_is_413`: 26 214 401 bytes of `a` named `big.txt`.
  - `same_content_is_stored_once`: two uploads of the same bytes leave one blob on disk and two rows.
  - `stale_staged_files_are_purged`: a staged row older than 24 h and its unshared blob are removed. An attached row with the same sha keeps the blob.
- [ ] **Step 2: Run** `.superpowers/tools/cargo.sh "test --test files"`. Expected: FAIL.
- [ ] **Step 3: Implement** `src/files.rs` and `src/routes/files.rs`. Add the `files` routes to `api()`. Apply the body limit with `DefaultBodyLimit::max` on that route only.
- [ ] **Step 4: Run** the full Rust check. Expected: PASS.
- [ ] **Step 5: Commit** `feat(files): content-sniffed uploads, safe downloads and client file lists` with `Refs #7`.

---

### Task 3: Notifications (in-app)

**Files:**
- Create: `src/notify.rs`, `src/routes/notifications.rs`, `tests/notifications.rs`
- Modify: `src/lib.rs`, `src/routes/mod.rs`, `src/app.rs`, `tests/support/mod.rs` (`insert_request(state, client, target, partner, opened_by) -> (String, i64)`, which returns the id and the number)

**Interfaces:**
- Consumes: `recipients`, `Event`, `ReqFacts`, `Candidate` (Task 1).
- Produces:
  - `pub fn load_facts(tx: &Connection, request_id: &str) -> Result<Option<ReqFacts>, DbError>`
  - `pub fn notify(tx: &Transaction, event: Event, request_id: &str, actor_id: &str) -> Result<Vec<String>, DbError>`. It works as follows:
    - It loads the facts and builds candidates from users with status `invited` or `active`. A partner's `sees_client` uses the `clients_where` partner condition.
    - It inserts one `notifications(user_id, kind = event.as_str(), ref = request_id)` row per recipient.
    - It returns the recipients.
  - `GET /api/notifications` returns `{unread, items}`. `items` holds the latest 50 as `{id, kind, request_id, request_number, read, created_at}`. The rows are joined through `requests_where`, so a notification for a request that is no longer visible disappears.
  - `POST /api/notifications/read` takes `{request_id, ids?: [..], request?: "<request id>"}`.
    - With `request`, it marks every notification of that request read.
    - Without `ids` or `request`, it marks all of them read.
    - It writes no audit row: this is read state, not a business change, and Plan 3 rules it so.

- [ ] **Step 1: Write the failing tests in `tests/notifications.rs`:**
  - `notify_inserts_rows_for_recipients_only`: seed users and a `dev` request, call `notify` inside a write, then assert the rows per user.
  - `list_and_mark_read`: two rows for the user. `GET` shows `unread: 2`. After `POST` with `request`, it shows `unread: 0`.
  - `disabled_user_gets_nothing`.
  - `hidden_request_notifications_are_not_listed`: a partner removed from every service of the client no longer lists that request's notifications.
- [ ] **Step 2: Run.** Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** the full Rust check. Expected: PASS.
- [ ] **Step 5: Commit** `feat(notifications): recipients per spec §7 and in-app notification API` with `Refs #7`.

---

### Task 4: Requests: open, list, detail, targets

**Files:**
- Create: `src/routes/requests.rs`, `tests/requests.rs`
- Modify: `src/routes/mod.rs`, `src/app.rs`, `src/routes/clients.rs` (`open_requests` becomes a real count)

**Interfaces:**
- Consumes: Tasks 1–3.
- Produces:
  - `pub fn attach_files(tx: &Transaction, actor: &Actor, client_id: &str, item_id: &str, file_ids: &[String]) -> Result<(), ApiError>`. Every file must be staged by `actor.user_id` for `client_id` and not yet attached. Otherwise the result is 422 `file_invalid`. On success it sets `request_item_id` and clears `staged_by`.
  - `pub fn add_item(tx, request_id, kind: &str, author: Option<&str>, body: &str) -> Result<String, DbError>`. It also sets `requests.updated_at`.
  - `pub fn system_line(tx, request_id, event: serde_json::Value) -> Result<String, DbError>`
  - `pub fn load_request(c: &Connection, scope: &Scope, actor: &Actor, id: &str) -> Result<Value, ApiError>`. It returns the detail JSON:
    - `{id, number, client_id, client_name, opened_by, opened_by_name, target, partner_id, partner_name, assignee_id, assignee_name, title, type, priority, status, created_at, updated_at}`;
    - `items: [{id, kind, author_id, author_name, author_role, body, delivery_result, created_at, files: [{id,name,mime,size}]}]`;
    - `can_handle` and `requester_side`, both bool for the actor;
    - `approval_deadline`, a date or null.
  - Routes:
    - `POST /api/requests` takes `{request_id, client_id, target, partner_id?, title, type, priority, description, file_ids}`. It returns the detail, audits `request.created` and notifies `Created`. Client users may only use their own `client_id`. The opener's description becomes the first `message` item, with the files.
    - `GET /api/requests?filter=` returns list rows: `{id, number, title, type, priority, client_id, client_name, target, partner_name, assignee_id, assignee_name, status, last_at, unread}`, ordered by `created_at` desc. `filter` is one of `open|approval|done|all|mine|dev|partner|unassigned`, following the demo's `FS` map; it defaults to `open`. A `counts` object gives each filter's count, for the demo's segment numbers.
    - `GET /api/requests/{id}` returns the detail.
    - `GET /api/request-targets?client_id=` returns `[{id, name}]`: the partners allowed by the Global Constraints targets rule.
  - Errors: 422 `title_required`, `description_required`, `partner_invalid`, `client_archived` and `file_invalid`; 404 for an invisible client or request.

- [ ] **Step 1: Write the failing tests in `tests/requests.rs`:**
  - `numbers_start_at_1000_and_continue_after_import`: the first request is 1000. After an inserted request with number 1500, the next one is 1501.
  - `client_opens_for_own_firm_only`: posting `client_id` B as a client of A gives 404.
  - `partner_target_must_share_a_service`: a partner on the client's services is accepted. Another partner gets 422 `partner_invalid`. `request-targets` lists only the first.
  - `opening_attaches_files_and_notifies`: the first item has the file. Admins have a `created` notification for a `dev` target. The opener has none.
  - `foreign_or_reused_staged_file_is_422`: a file staged by another user, a file staged for another client, and a file already attached all give 422 `file_invalid`, and the request count is unchanged.
  - `requests_hidden_from_other_roles`: a client of B and an unrelated partner get 404 on the detail and `[]` in the list.
  - `filters_and_counts`: `unassigned`, `dev` and `partner` each match the demo's `FS` definitions.
  - `open_requests_on_clients_list`: `/api/clients` shows `open_requests` for non-closed requests.
- [ ] **Step 2: Run.** Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** the full Rust check. Expected: PASS.
- [ ] **Step 5: Commit** `feat(requests): open, list, detail and partner targets` with `Refs #7`.

---

### Task 5: Request flow: message, status, assign, handover, deliver, approve, revise, cancel

**Files:**
- Create: `tests/requests_flow.rs`
- Modify: `src/routes/requests.rs`

**Interfaces:**
- Consumes: Task 4's helpers.
- Produces. Every route below:
  - is `POST /api/requests/{id}/<action>` and takes `{request_id, ...}`;
  - returns the detail;
  - answers 409 `request_closed` on a closed request and 403 `forbidden` when the actor lacks the role the action needs;
  - audits `request.<action>`.

  The routes:
  - `messages {body, file_ids}`: anyone who can see the request.
    - It needs a body or files, else 422 `message_empty`.
    - If the status is `info` and the author is on the requester side, the status becomes `review` and a system line `{"e":"status","s":"review"}` is added.
    - It notifies `Message`.
  - `status {status}`: handler only. It must pass `status_change_allowed`, else 409 `status_invalid`. It adds a system line `{"e":"status","s":…}`.
  - `assign {assignee_id|null}`: admin only, and only on `dev` requests (otherwise 409 `not_dev`). The assignee must be an active admin, else 422 `assignee_invalid`.
    - It upserts the linked task in `tasks`: `title` is the request title, `client_id`, `assignee_id`, `due_date` is today + 2 days, `group_name` is `"<client name> · talepler"` and `request_id`. With a null assignee, the open linked task is deleted.
    - If the status was `new`, it becomes `working`.
    - It adds a system line `{"e":"assigned","u":<name>}`, or `{"e":"unassigned"}`.
    - It notifies `Assigned`.
  - `handover {partner_id?}`:
    - On a `dev` request, only an admin may hand over. `partner_id` is required and must pass the targets rule. The request gets `target = partner` and `assignee_id = partner_id`, and the linked task is removed.
    - On a `partner` request, the admin or the named partner hands it to dev: `target = dev`, `partner_id` and `assignee_id` are cleared.
    - The status becomes `new`. A system line `{"e":"handover","to":"dev"|"partner","u":…}` is added. It notifies `Created`.
  - `deliver {body, file_ids}`: handler only.
    - The status must not be `approval`, else 409 `already_in_approval`. A body is required (422 `body_required`).
    - It adds a `delivery` item, sets the status to `approval` and notifies `Delivered`.
  - `approve {}`: requester side only. The status must be `approval`, else 409 `not_in_approval`.
    - It sets the latest delivery to `delivery_result = 'approved'` and the status to `done`.
    - It sets `done_at` on the linked tasks.
    - It adds a system line `{"e":"approved","u":…}` and notifies `Approved`.
  - `revise {reason, file_ids}`: requester side only, and the status must be `approval`. `reason` is required (422 `reason_required`).
    - It sets the latest delivery to `delivery_result = 'revision'`.
    - It adds a message item whose body is the reason, with the files, plus a system line `{"e":"revision"}`.
    - The status becomes `working`. It notifies `Revision`.
  - `cancel {}`: a handler, or the requester side. Status `cancelled` and a system line `{"e":"cancelled","u":…}`.

- [ ] **Step 1: Write the failing tests in `tests/requests_flow.rs`:**
  - `open_deliver_approve`: a client opens, the admin assigns themself, a task row appears for the assignee, then delivery. The status is `approval`, the client approves, the status is `done`, the task has `done_at`, and the delivery is `approved`.
  - `revision_needs_reason_and_returns_to_working`.
  - `info_answer_moves_to_review`.
  - `partner_hands_over_to_dev_and_admin_hands_to_partner`: check the target, partner, assignee and status after each handover.
  - `only_handlers_change_status_and_deliver`: a client trying `status` or `deliver` gets 403. A partner on a `dev` request gets 403.
  - `closed_request_rejects_every_write`: after `cancel`, each action gives 409 `request_closed`.
  - `view_as_cannot_write`: an admin in view-as gets 403 on `messages`.
  - `system_lines_are_json_events`.
- [ ] **Step 2: Run.** Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** the full Rust check. Expected: PASS.
- [ ] **Step 5: Commit** `feat(requests): thread, status, assignment, handover, delivery, approval and revision` with `Refs #7`.

---

### Task 6: Auto-approval and the setting

**Files:**
- Create: `src/routes/settings.rs`, `tests/auto_approve.rs`
- Modify: `src/routes/requests.rs` (`pub fn auto_approve(tx, now: DateTime<Utc>) -> Result<usize, ApiError>`), `src/jobs.rs`, `src/routes/mod.rs`, `src/app.rs`

**Interfaces:**
- Produces:
  - `auto_approve` works as follows:
    - Every request with status `approval` whose latest delivery `created_at` is at least `auto_approve_days` days before `now` becomes `done`.
    - The latest delivery gets `approved`, and the linked tasks get `done_at`.
    - A system line `{"e":"auto_approved"}` is added.
    - An audit row is written through `record_system` (`request.auto_approved`), and `notify(Approved)` runs with actor id `""`.
    - It returns the count.
  - The job calls `auto_approve` hourly, inside the existing hourly loop.
  - `GET /api/settings` (admin) returns `{auto_approve_days}`.
  - `PATCH /api/settings` (admin) takes `{request_id, auto_approve_days}`. The value must be 1–90, else 422 `days_invalid`. It audits `settings.updated`.
  - `approval_deadline` in the detail becomes the latest delivery date plus N.

- [ ] **Step 1: Write the failing tests in `tests/auto_approve.rs`:**
  - `auto_approves_after_n_days`.
  - `auto_approve_is_idempotent`: two runs give one system line.
  - `approve_after_auto_approval_is_409`.
  - `setting_changes_the_window`.
  - `settings_are_admin_only`: others get 404.
- [ ] **Step 2: Run.** Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** the full Rust check. Expected: PASS.
- [ ] **Step 5: Commit** `feat(requests): auto-approval job and admin setting` with `Refs #7`.

---

### Task 7: Web push

**Files:**
- Create: `src/push.rs`, `src/routes/push.rs`, `tests/push.rs`
- Modify: `Cargo.toml` (`web-push-native`, `p256`, `reqwest`), `src/app.rs` (`AppState` gains `push: Arc<dyn PushSender>` and `push_wake: Arc<tokio::sync::Notify>`; `AppState::new` takes the sender), `src/main.rs`, `src/jobs.rs`, `tests/support/mod.rs` (`FakePush` records `(endpoint, payload)` and can answer `Gone` for chosen endpoints; `test_app` uses it)

**Interfaces:**
- Produces:
  - `pub struct Vapid { pub public_b64url: String, /* private key */ }`
  - `pub fn load_or_create_vapid(data_dir: &Path, env_private: Option<&str>) -> io::Result<Vapid>`:
    - `VAPID_PRIVATE_KEY` (base64url PKCS#8) wins when set.
    - Otherwise it reads `DATA_DIR/vapid.json`.
    - Otherwise it generates a P-256 key and writes that file with mode 0600.
  - `pub enum PushOutcome { Sent, Gone, Failed }`
  - `pub trait PushSender: Send + Sync { fn send<'a>(&'a self, sub: &'a Subscription, payload: &'a [u8]) -> BoxFuture<'a, PushOutcome>; }`
  - `pub struct WebPushSender` encrypts with `web-push-native` (aes128gcm), signs VAPID with subject `PUBLIC_ORIGIN` and posts with `reqwest` (TTL 86400). An HTTP 404 or 410 is `Gone`.
  - `pub async fn drain(state: &AppState) -> Result<usize, DbError>`, in four steps:
    1. It loads up to 100 notifications where `pushed_at IS NULL`, joined to request numbers.
    2. For each one, it sends the payload `{"n":<number>,"k":"<kind>","u":"/requests/<id>"}` to every subscription of the user.
    3. `Gone` deletes that subscription.
    4. Finally it sets `pushed_at`, even when the user has no subscription.
  - The worker in `jobs.rs` loops on `select!(push_wake.notified(), sleep(30 s))` and calls `drain`. Request routes call `state.push_wake.notify_one()` after a successful write.
  - Routes:
    - `GET /api/push/key` returns `{key}`.
    - `POST /api/push/subscriptions` takes `{request_id, endpoint, keys: {p256dh, auth}}`. The endpoint must be `https://`, else 422 `endpoint_invalid`. It upserts by endpoint for the actor and audits `push.subscribed`.
    - `DELETE /api/push/subscriptions` takes `{request_id, endpoint}`, deletes only the actor's row and audits `push.unsubscribed`.

- [ ] **Step 1: Write the failing tests in `tests/push.rs`:**
  - `subscribe_then_drain_sends_minimal_payload`: the payload JSON has exactly the keys `n`, `k` and `u`, and contains no request title text.
  - `gone_subscription_is_removed`: one Gone and one OK endpoint. The Gone one is deleted, the OK one is sent, and every notification gets `pushed_at`.
  - `vapid_key_is_created_once`: two calls return the same public key, and the file exists.
  - `web_push_sender_builds_encrypted_request`: build the HTTP request for a generated subscription key without sending it. It has `content-encoding: aes128gcm`, an `authorization` starting with `vapid t=` and a body that differs from the plaintext.
- [ ] **Step 2: Run.** Expected: FAIL.
- [ ] **Step 3: Implement.** Split request building out of `WebPushSender::send` (`fn build(&self, sub, payload) -> Result<http::Request<Vec<u8>>, _>`) so that the last test can call it.
- [ ] **Step 4: Run** the full Rust check. Expected: PASS.
- [ ] **Step 5: Commit** `feat(push): VAPID keys, subscriptions and the push worker` with `Refs #7`.

---

### Task 8: Web: API, files, requests list and new request

**Files:**
- Create:
  - `web/src/api/requests.ts`
  - `web/src/ui/FileChips.tsx`, `web/src/ui/FilePicker.tsx`
  - `web/src/pages/requests/RequestsPage.tsx`, `web/src/pages/requests/NewRequestDialog.tsx`
  - `web/src/pages/requests/requests.test.tsx`
- Modify: `web/src/App.tsx` (routes `requests` and `requests/:id`), `web/src/i18n/tr.ts` (`req.*` and `err.*` codes from Tasks 2–6)

**Interfaces:**
- Produces:
  - Types `RequestRow`, `RequestDetail`, `RequestItem`, `FileMeta` and `NotificationList`.
  - Hooks `useRequests(filter)`, `useRequest(id)`, `useRequestTargets(clientId)`, `useNotifications()` and `useClientFiles(clientId)`.
  - `uploadFile(file: File, clientId: string): Promise<FileMeta>`: multipart with a fresh `request_id` and `x-csrf`. A file over 25 MB is rejected on the client first with the toast "Dosya 25 MB’tan büyük olamaz".
  - `FilePicker` (label "Dosya ekle", multiple) uploads on pick and lists chips with a remove control. `FileChips` renders the demo's `.files .file`, with the demo's icons and the size.
  - The `req` query keys join the `useWrite` invalidation set.

- [ ] **Step 1: Write the failing tests in `requests.test.tsx`:**
  - The admin's segments read Açık, Atanmamış, Yazılım, Ortaklar, Tamamlanan and Tümü, with counts from `counts`. The client's segments are Açık, Onayınızda, Tamamlanan and Tümü.
  - The row shows `#1004 · Hata` and "Acil", and "Atanmadı" when there is no assignee.
  - The new request dialog (client role) hides the Müşteri select. "Kime" lists Yazılım ekibi plus `Ortak · <name>` from `request-targets`. Without targets, it shows "Bu müşterinin ortağı yok."
  - Submitting posts `target: "dev"`, `type: "bug"`, `priority: "normal"`, the description and the uploaded `file_ids`, then navigates to `/requests/<id>`.
  - A 26 MB file is refused before any upload request.
- [ ] **Step 2: Run** `.superpowers/tools/npm.sh "npx vitest run src/pages/requests"`. Expected: FAIL.
- [ ] **Step 3: Implement** the files following the demo's `P.requests`, `reqTable` and `A.newReq`.
- [ ] **Step 4: Run** `.superpowers/tools/npm.sh "npm run typecheck && npm test"`. Expected: PASS.
- [ ] **Step 5: Commit** `feat(web): requests list, new request and file uploads` with `Refs #7`.

---

### Task 9: Web: request page

**Files:**
- Create: `web/src/pages/requests/{RequestPage,Thread,DeliverDialog,ReviseDialog,TransferDialog}.tsx`, `web/src/pages/requests/request.test.tsx`
- Modify: `web/src/App.tsx`

**Interfaces:**
- Consumes: Task 8's hooks, plus `POST /api/notifications/read {request}` on open.
- Produces: the request page (demo `P.request`). It has:
  - the thread: messages (`.msg`, `mine` for the actor, a role label of Roisey, Ortak or Müşteri), deliveries (`.dlv`) and system lines (`.sys`), all rendered from the JSON events;
  - the compose box: a textarea "Bir yanıt yazın…", "Dosya ekle" and "Gönder";
  - the aside "Ayrıntılar": Kime, Atanan, Tür, Öncelik and Açılış;
  - handler actions: a Durum select, an Atanan select (admin and `dev` only), "Teslim et", "Ortağa devret" or "Yazılıma devret", and "Talebi iptal et";
  - "Talebi geri çek" for the requester side when not a handler.

  On the pending delivery, the requester side sees "Onayla" and "Revizyon iste", plus the line "7 gün içinde yanıt verilmezse talep kendiliğinden tamamlanır." The 7 comes from `approval_deadline`. A closed request shows the lock note instead of compose.

- [ ] **Step 1: Write the failing tests in `request.test.tsx`:**
  - A system line `{"e":"status","s":"working"}` renders "Durum: Çalışılıyor".
  - The requester side sees Onayla and Revizyon iste on a pending delivery. The handler does not.
  - "Revizyon iste" without a reason shows the toast "Neyin değişmesi gerektiğini yazın" and sends no POST.
  - The Durum select posts `/status`. The Atanan select posts `/assign` with the admin id.
  - "Ortağa devret" on a `dev` request opens TransferDialog with the target partners and posts `/handover {partner_id}`.
  - A closed request has no compose and shows "Bu talep kapandı. Yeni bir konu için yeni talep açabilirsiniz."
- [ ] **Step 2: Run.** Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** `npm run typecheck && npm test`. Expected: PASS.
- [ ] **Step 5: Commit** `feat(web): request thread, delivery, approval, revision and handover` with `Refs #7`.

---

### Task 10: Web: files, client tabs, nav count, settings and service worker

**Files:**
- Create:
  - `web/src/pages/files/FilesTable.tsx`, `web/src/pages/files/FilesPage.tsx`
  - `web/public/sw.js`
  - `web/src/push.ts`
  - `web/src/pages/files/files.test.tsx`
- Modify:
  - `web/src/pages/clients/ClientPage.tsx`: the Talepler and Dosyalar tabs, and the "Açık talepler" card on Özet.
  - `web/src/shell/Shell.tsx`: the requests nav count, as in the demo's `openReqCount`.
  - `web/src/pages/Settings.tsx`: the notification card, plus the "Otomatik onay süresi (gün)" field for admins.
  - `web/src/App.tsx`: the `files` route.

**Interfaces:**
- Produces:
  - `FilesTable({clientId})`, following the demo's `filesTable`: Dosya (a chip that links to the download), Talep (`#number`, which opens the request), Yükleyen and Tarih.
  - `push.ts`:
    - `enablePush()` registers `/sw.js`, asks permission, subscribes with the server key and posts the subscription.
    - `disablePush()` unsubscribes and posts `DELETE`.
    - `pushState()` reports whether this device is subscribed.
  - `sw.js` handles `push`, showing title "Else" and body `#<n> · <event label>`, and `notificationclick`, which focuses or opens `u`. Its event labels: Yeni talep, Yeni mesaj, Teslim edildi, Onaylandı, Revizyon istendi and Size atandı.
  - Settings: the "Telefona bildirim" switch (the demo's copy). The toast is "Bu cihazda bildirimler açıldı" or "Bildirimler kapatıldı". The E-posta row says "Yalnızca giriş kodu gönderilir. Başka e-posta gitmez."

- [ ] **Step 1: Write the failing tests in `files.test.tsx`, plus one Settings test:**
  - FilesTable lists a file with `#1004` and the uploader.
  - The empty state reads "Dosya bulunmuyor."
  - The client page Dosyalar tab renders FilesTable.
  - Settings shows the auto-approve field only for admins. Saving it PATCHes `/api/settings {auto_approve_days: 10}`.
  - The push switch calls `enablePush` (mocked).
- [ ] **Step 2: Run.** Expected: FAIL.
- [ ] **Step 3: Implement.** The CSP needs no change: `worker-src` falls back to `script-src 'self'`.
- [ ] **Step 4: Run** `npm run typecheck && npm test && npm run build`. Expected: PASS.
- [ ] **Step 5: Commit** `feat(web): files, client request tabs, nav count, notification settings and service worker` with `Refs #7`.

---

### Task 11: End-to-end request flows

**Files:**
- Create: `web/tests/e2e/requests.spec.ts`
- Modify: `web/tests/e2e/paths.mjs` and `server.mjs` (a third seeded admin per project, `req-admin-<project>@else.test`)

- [ ] **Step 1: Write `requests.spec.ts`** (desktop and mobile). Set up a client, a partner on a service and a client user through the API, as in `money.spec.ts`. Then:
  1. The client user (`client-req-<project>@else.test`, invited through the API) signs in through the API code flow in its own browser context. The client opens "Yeni talep" with a PNG file, and the request page shows `#1000` or higher with the file chip.
  2. The admin (a second browser context) opens the request, assigns themself (Atanan), delivers with a note, and sees "Onay bekliyor".
  3. The client asks for a revision with a reason: the status becomes "Çalışılıyor". The admin delivers again, the client approves, and the status reads "Tamamlandı".
  4. The client's Dosyalar page lists the PNG. The download response has `content-disposition: attachment`.
  5. Run the contrast check (`contrast.ts`) on `/requests` and on the request page, in both themes. There must be no CSP violations.
- [ ] **Step 2: Run** the e2e suite. Expected: PASS after Tasks 8–10.
- [ ] **Step 3: Run everything:** the Rust check, `npm run typecheck && npm test && npm run build`, then Playwright. Expected: all green.
- [ ] **Step 4: Commit** `test(e2e): request open, delivery, revision and approval` with `Refs #7`.

---

## Rulings made while writing this plan

- **In-app notifications have no bell.** The demo shows none, so in-app notifications appear in three places: the requests nav count, an unread dot on request rows, and the Today page (Plan 5). Opening a request marks its notifications read. If wrong, a bell is one component later.
- **The description is the first thread message.** A request's description is stored as the opener's first `message` item, which carries the files, exactly as the demo threads it. No `description` column is added. If wrong, adding the column is one migration.
- **Linked tasks are written here.** Assigning a request writes the linked row in `tasks` now, because the table exists since Plan 1. Plan 4 builds the task screens on it. If wrong, Plan 4 changes the field set.
- **System lines are JSON events, not Turkish text,** so all five languages can render them. If wrong, the import maps legacy text lines to `{"e":"text","t":…}`.
- **A mismatched extension is rejected** (`file_type_mismatch`), not silently renamed. The user then sees why. If wrong, accept the file and store the sniffed extension.
- **Push runs after commit through a worker reading `pushed_at`,** so a slow push service never holds the database writer, and a restart resumes unsent pushes. If wrong, the cost is a delay of up to 30 s.
- **Staged uploads that are never attached are purged after 24 h,** so abandoned forms do not keep files. If wrong, a longer window is one constant.
- **Marking notifications read writes no audit row.** It is read state of the user's own inbox, not a business record. If wrong, add one audit action.
