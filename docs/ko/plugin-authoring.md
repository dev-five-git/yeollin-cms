# 플러그인 만들기

열린 CMS의 기능은 모두 플러그인입니다. 플러그인 하나에 DB의 표, API, 관리자 화면이 함께 들어 있습니다. 앱에 붙이면 메뉴까지 한꺼번에
생기고, 빼면 화면과 API가 사라집니다. 저장된 자료는 DB에 남습니다. 이 글은 새 플러그인을 만드는 순서와, 활동 기록이나 휴지통처럼 이미 있는
기능을 가져다 쓰는 방법입니다.

- 먼저 [시작하기](getting-started.md)대로 프로젝트를 한 번 켜 둡니다.
- 화면의 모양과 문구, 컴포넌트는 [화면 패턴·컴포넌트](ui-patterns.md)에 있습니다.
- 코드 예는 저장소의 실제 파일에서 옮긴 것이고, 첫 줄이 그 파일입니다. `// …`는 줄인 곳입니다. 처음부터 끝까지 보려면 예제
  플러그인 `plugins/example-memo-plugin`을 여세요. 목록, 등록, 수정, 삭제가 모두 있습니다.
- 더 자세한 설명은 영어 [Plugin authoring](../plugin-authoring.md)에 있습니다.

## 목차

- [따라 만들기](#따라-만들기)
- [`yeollin_plugin!`에 적는 것](#yeollin_plugin에-적는-것)
- [권한](#권한)
- [저장과 활동 기록](#저장과-활동-기록)
- [관리자 아이디를 저장할 때](#관리자-아이디를-저장할-때)
- [설정](#설정)
- [언어별로 쓰고 게시하는 콘텐츠](#언어별로-쓰고-게시하는-콘텐츠)
- [화면](#화면)
- [공개 API](#공개-api)
- [올린 파일](#올린-파일)
- [대시보드](#대시보드)
- [휴지통](#휴지통)
- [개인정보](#개인정보)
- [복원한 뒤에 할 일](#복원한-뒤에-할-일)
- [비밀 값](#비밀-값)
- [메일](#메일)
- [로그인한 방문자](#로그인한-방문자)
- [저절로 하는 일](#저절로-하는-일)
- [다른 플러그인의 일을 듣기](#다른-플러그인의-일을-듣기)
- [서버에서 실행하는 명령](#서버에서-실행하는-명령)
- [하지 않는 것](#하지-않는-것)
- [다 만들었으면](#다-만들었으면)
- [자주 막히는 곳](#자주-막히는-곳)

## 따라 만들기

주문을 관리하는 `orders`를 만든다고 하겠습니다. 명령은 service-template으로 시작한 저장소의 맨 위에서 실행합니다. 열린 CMS
저장소에서는 `bun yeollin` 대신 `cargo run -p yeollin-cli --`를 쓰고, `plugin add`는 `apps/example-app`에서 실행합니다.

**서비스가 쓰는 자료는 플러그인에 두지 않습니다.** 주문처럼 서비스의 API(`apis/api`)가 이미 가진 자료면 그 API에 관리자용 경로를 만들어
부릅니다. 플러그인의 표에는 관리자에만 필요한 것을 둡니다.

### 1. 만들고 붙이기

```bash
bun yeollin init orders          # plugins/orders를 만듭니다
bun yeollin plugin add orders    # 앱의 Cargo.toml과 main.rs에 넣습니다
```

이름은 영문 소문자와 하이픈으로 짓습니다. **이름이 그대로 주소가 됩니다.** 화면은 `/orders`, API는 `/api/orders`입니다. `health`,
`api`, `static`, `account`, `setup`, `signin`은 이미 쓰는 주소라 쓸 수 없습니다.

```text
plugins/orders/
├── Cargo.toml
├── src/
│   ├── lib.rs              # 이름과 설명, 쓰는 기능
│   ├── routes/mod.rs       # API
│   └── models/             # 표에서 만든 코드. 직접 고치지 않습니다
├── models/                 # 표의 정의. 여기부터 셋은 표가 필요할 때만 둡니다
├── migrations/             # DB를 바꾸는 순서
├── vespertide.json         # 표 이름의 앞말 등
├── app/(orders)/
│   ├── page.tsx            # 화면의 주소. 내용은 ui/에 둡니다
│   └── route.meta.json     # 메뉴의 이름, 자리, 권한
├── ui/                     # 화면의 내용: 컴포넌트, 문구, API 부르기
├── package.json
└── tsconfig.json
```

### 2. 이름과 설명

`src/lib.rs`의 `yeollin_plugin!`에 적습니다. 이름과 설명은 **플러그인** 화면과 메뉴, 활동 기록에 나오니 두 언어로 적습니다.

```rust
// plugins/example-memo-plugin/src/lib.rs
pub mod models;
pub mod routes;
// …
yeollin_plugin::yeollin_plugin! {
    name: "example-memo-plugin",
    author: "DevFive",
    title: "Memo",
    title_ko: "메모",
    description: "An example for developers that saves memos.",
    description_ko: "메모를 저장하는 개발자용 예제입니다.",
```

### 3. DB의 표

표가 필요 없으면 건너뜁니다. 표는 JSON으로 정의하고, 코드와 마이그레이션은 [vespertide](https://github.com/dev-five-git/vespertide)
명령이 만듭니다.

```bash
cargo install vespertide-cli     # 처음 한 번만
cd plugins/orders
vespertide init                  # vespertide.json
vespertide new orders            # models/orders.vespertide.json
```

`vespertide.json`의 `prefix`에 플러그인의 이름을 적습니다(예: `"orders_"`). DB에서 표 이름 앞에 붙습니다. 그다음 `models/`의 파일에
칸을 적습니다. 예제의 메모는 이렇습니다.

```jsonc
// plugins/example-memo-plugin/models/memo.json
  "name": "memos",
  "description": "Memo storage for example-memo-plugin",
  "columns": [
    {
      "name": "id",
      "type": "integer",
      "nullable": false,
      "primary_key": { "auto_increment": true }
    },
    {
      "name": "title",
      "type": "text",
      "nullable": false
    },
// …
    {
      "name": "created_at",
      "type": "timestamptz",
      "nullable": false,
      "default": "NOW()",
      "index": true
    },
```

```bash
vespertide diff                  # 무엇이 바뀌는지 봅니다
vespertide revision -m "Initial" # migrations/0001_initial.vespertide.json
vespertide export                # src/models/orders.rs
```

`src/lib.rs`에 `pub mod models;`를 더하고, `Cargo.toml`에 쓰는 라이브러리를 적습니다. 열린 CMS와 같은 버전이어야 합니다.

```toml
anyhow = "1"
chrono = { version = "0.4", features = ["serde"] }
sea-orm = { version = "2", features = ["sqlx-sqlite", "runtime-tokio-rustls", "macros"] }
vespertide = "0.5"
```

- **마이그레이션은 서버가 켜질 때 저절로 돕니다.** `vespertide.json`이 있으면 따로 부르지 않아도 됩니다.
- **한 번 배포한 마이그레이션은 고치지 않습니다.** `models/`를 고치고 `vespertide revision -m "…"`으로 다음 것을 만든 뒤 `vespertide export`를
  다시 합니다. 비워 둘 수 없는 칸을 더할 때는 `--fill-with 표.칸=값`으로 이미 있는 줄에 넣을 값을 정합니다.
- **표 이름은 다른 플러그인과도 달라야 합니다.** `prefix`가 달라도 `notes`처럼 이미 있는 이름이면 앱이 만들어지지 않습니다.
  [자주 막히는 곳](#자주-막히는-곳)에 오류가 있습니다.
- 마이그레이션과 만들어진 코드는 모두 커밋합니다.

### 4. API

`src/routes/mod.rs`에 적은 함수가 `/api/orders` 아래에 열립니다. 주소는 파일의 자리와 `path`로 정해집니다.

| 파일 | `path` | 주소 |
|---|---|---|
| `src/routes/mod.rs` | 없음 | `/api/orders` |
| `src/routes/mod.rs` | `/{id}` | `/api/orders/{id}` |
| `src/routes/items.rs` | `/` | `/api/orders/items` |
| `src/routes/items.rs` | `/{id}` | `/api/orders/items/{id}` |

보내고 받는 모양은 `Schema`를 붙인 구조체로 정합니다. 함수 위의 설명과 함께 OpenAPI 문서에 들어갑니다.

```rust
// plugins/example-memo-plugin/src/routes/mod.rs
/// Memo response
#[derive(Clone, Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct MemoResponse {
    pub id: i32,
    pub title: String,
    pub content: String,
    pub created_at: String,
    pub updated_at: String,
}
// …
/// List all memos
#[vespera::route(get, tags = ["memo"])]
pub async fn list_memos(
    Extension(db): Extension<DatabaseConnection>,
    Extension(current): Extension<CurrentUser>,
) -> Result<Json<ListMemosResponse>, PluginError> {
    current.require_staff()?;
    let memos = memo::Entity::find()
        .order_by(memo::Column::CreatedAt, Order::Desc)
        .all(&db)
        .await?;
```

- **모든 함수는 누가 할 수 있는지부터 묻습니다.** [권한](#권한)에 고르는 기준이 있습니다.
- 실패는 `PluginError`로 답합니다. 없는 것은 `not_found`, 틀린 칸은 `invalid_fields`입니다. DB의 오류는 `?`로 넘기면 내용을 밖에 알리지
  않고 500으로 답합니다.

```rust
// plugins/example-memo-plugin/src/routes/mod.rs
/// What someone has written. Nobody finds a memo again that has no title.
fn written(field: &'static str, text: String) -> PluginResult<String> {
    let text = text.trim();
    if text.is_empty() {
        return Err(PluginError::invalid_fields([(field, "missing")]));
    }
    Ok(text.to_string())
}
```

### 5. 화면

`app/`에는 주소만 두고 내용은 `ui/`에 만듭니다. `ui/`의 파일은 `@/plugins/<이름>/…`으로 가져옵니다.

```tsx
// plugins/example-memo-plugin/app/(memo)/page.tsx
import { Suspense } from 'react'

import { Memos } from '@/plugins/example-memo-plugin/Memos'

export default function MemosPage() {
  // The address says which memo is open.
  return (
    <Suspense>
      <Memos />
    </Suspense>
  )
}
```

```jsonc
// plugins/example-memo-plugin/app/(memo)/route.meta.json
{
  "label": "Memo",
  "labelKo": "메모",
  "icon": "Note",
  "order": 20
}
```

API는 `requestTo`로 부릅니다. 로그인과 오류를 맡아 주고, 오류에는 서버가 답한 상태와 코드가 들어 있습니다.

```ts
// plugins/example-memo-plugin/ui/api.ts
const request = requestTo('/api/example-memo-plugin')
// …
export const memosQuery = queryOptions({
  queryFn: async () => {
    const { memos } = await request<{ memos: Stored[] }>('')
    return memos.map(read)
  },
  queryKey: ['memos'],
})
```

문구는 `memos-text.ts`처럼 한 파일에 두 언어를 나란히 둡니다. 목록, 등록, 저장, 삭제를 만드는 방법은
[화면 패턴·컴포넌트](ui-patterns.md)에 코드와 함께 있습니다.

### 6. 켜서 확인하기

```bash
bun dev
```

메뉴에 새 화면이 나오면 된 것입니다. 화면은 저장하면 바로 바뀌고, Rust나 `route.meta.json`을 고치면 다시 켭니다. 메뉴에 없으면
`bun yeollin plugin doctor`가 빠진 곳을 알려 줍니다.

```bash
cargo test -p orders             # Rust 시험
cd plugins/orders && bun x tsc --noEmit   # 화면의 타입. 한 번 켠 뒤에 합니다
```

## `yeollin_plugin!`에 적는 것

`name`만 꼭 적고, 나머지는 쓰는 기능만 적습니다. 없는 이름을 적으면 컴파일되지 않습니다.

**기본**

| 이름 | 뜻 |
|---|---|
| `name` | 이름. 화면과 API의 주소가 됩니다. |
| `title`, `title_ko` | 사람에게 보이는 이름 |
| `description`, `description_ko` | 하는 일 한 문장 |
| `author` | 만든 곳 |
| `set_up` | 쓰기 전에 할 일. 플러그인 목록과 `yeollin plugin catalog`에 나옵니다. |
| `always_in_menu` | `true`면 관리자가 메뉴에서 숨길 수 없습니다. |
| `frontend` | 화면이 없는 플러그인은 `false` |
| `on_init` | 서버가 켜질 때 한 번 하는 일. 직접 적으면 마이그레이션도 그 안에서 부릅니다. |
| `commands` | [서버에서 실행하는 명령](#서버에서-실행하는-명령) |
| `jobs` | [저절로 하는 일](#저절로-하는-일) |

**API와 파일**

| 이름 | 뜻 |
|---|---|
| `api_base` | API의 주소를 이름과 다르게 할 때 |
| `public_api_routes` | 로그인하지 않고 부르는 [공개 API](#공개-api) |
| `open_routes` | 로그인하지 않고 열리지만 사이트가 부르지 않는 주소. 다른 서비스가 사람을 돌려보내는 곳 등이고, 공개 API 목록에는 나오지 않습니다. |
| `runtime_storage` | [파일을 저장](#올린-파일)합니다. |
| `request_body_limit` | 한 번에 받는 가장 큰 크기 |

**자료**

| 이름 | 뜻 |
|---|---|
| `settings`, `settings_check`, `settings_lists` | [설정](#설정) |
| `collections`, `own_content` | [언어별로 쓰고 게시하는 콘텐츠](#언어별로-쓰고-게시하는-콘텐츠) |
| `names` | 분류처럼 언어마다 이름이 있는 표. 기본 언어를 바꿀 때 비는 이름이 없게 합니다. |
| `accounts` | [관리자 아이디를 저장하는 칸](#관리자-아이디를-저장할-때) |
| `trash` | [휴지통](#휴지통)으로 보내는 것 |
| `subscribers` | [다른 플러그인의 일을 듣기](#다른-플러그인의-일을-듣기) |
| `widgets`, `shortcuts` | [대시보드](#대시보드)의 숫자와 그래프, 바로가기 |
| `mails` | 보내는 [메일](#메일)의 종류 |

**함께 있어야 하는 것**

없으면 앱을 만들 때 멈추고 무엇을 넣어야 하는지 알려 줍니다.

| 이름 | 뜻 |
|---|---|
| `needs` | 꼭 함께 있어야 하는 플러그인의 이름 |
| `needs_images` | 이미지가 꼭 필요합니다(미디어). |
| `needs_content` | 콘텐츠가 있어야 쓸모가 있습니다. 없으면 멈추지 않고 메뉴에서만 뺍니다. |
| `personal_data` | 방문자의 개인정보를 다룹니다. 활동 기록이 꼭 있어야 합니다. |

**개인정보와 복원**

| 이름 | 뜻 |
|---|---|
| `disposals` | 보관 기간이 지나면 파기하는 [개인정보](#개인정보) |
| `after_restore`, `stays_erased` | [복원한 뒤](#복원한-뒤에-할-일) 다시 지우는 것과 그 이름 |
| `carries_over` | 복원해도 되돌아가면 안 되는 기록 |
| `goes_back` | 백업할 때로 돌아가는 것과 할 일. 복원하기 전에 알립니다. |
| `needs_key` | `JWT_SECRET`이 다르면 못 쓰게 되는 것과 할 일 |

**기본 플러그인이 맡은 일**

아래는 한 앱에 하나만 있으면 되는 일이고, 이미 기본 플러그인이 합니다. 그 플러그인을 대신할 것을 만들 때만 씁니다.

| 이름 | 맡은 플러그인 |
|---|---|
| `session_lookup` | `auth`. 로그인한 사람을 확인합니다. |
| `shows_activity` | `audit-log`. 누가 개인정보를 봤는지 보여 줍니다. |
| `serves_images` | `media`. 콘텐츠의 이미지를 내보냅니다. |
| `restores_trash` | `trash`. 지운 것을 되돌립니다. |
| `chooses_periods` | `disposal`. 보관 기간을 정합니다. |
| `takes_mail` | `mail`. 메일을 보냅니다. |
| `knows_visitors` | `members`. 로그인한 방문자를 알려 줍니다. |
| `redirect_resolver` | `redirects`. 옛 주소를 새 주소로 보냅니다. |

쓰기 전에 할 일은 이렇게 적습니다. 하지 않으면 플러그인이 되지 않거나 사이트를 열면 안 되는 일만 `required`이고, 나머지는
`optional`입니다. `at`은 그 일을 하는 화면이고, 서버에서 하는 일이면 뺍니다.

```rust
// plugins/mail/src/lib.rs
    set_up: [
        yeollin_plugin::SetUpStep::required(
            "Connect a mail server. No mail goes out before that.",
            "메일 서버를 연결합니다. 그 전에는 메일이 나가지 않습니다.",
        )
        .at("/mail/settings"),
    ],
```

## 권한

로그인했다는 것만으로는 무엇을 해도 되는지 알 수 없습니다. **묻지 않은 API는 로그인한 관리자 누구나 쓸 수 있습니다.** 함수의 첫 줄에서
묻습니다.

| 부르는 것 | 쓰는 곳 | 할 수 있는 사람 |
|---|---|---|
| `current.require_staff()?` | 콘텐츠, 미디어, 방문자가 보낸 것 같은 매일의 일 | 최고 관리자, 일반 관리자 |
| `current.require_role("admin")?` | 사이트 설정, 계정, 시스템, 플러그인 | 최고 관리자 |

```rust
// plugins/redirects/src/routes/mod.rs
/// Remove a rule.
#[vespera::route(delete, path = "/{id}", tags = ["redirects"])]
pub async fn delete_redirect(
    Extension(events): Extension<EventBus>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
) -> Result<Json<DeleteRedirectResponse>, PluginError> {
    current.require_role("admin")?;
```

화면을 숨기는 것(`adminOnly`, 메뉴의 묶음)은 못 쓰는 화면을 보여 주지 않으려는 것일 뿐입니다. API에서도 꼭 묻습니다.

## 저장과 활동 기록

바꾸는 일은 이벤트와 함께 한 트랜잭션에서 합니다. 저장과 기록이 함께 되거나 함께 안 됩니다.

```rust
// plugins/example-memo-plugin/src/routes/mod.rs
impl Event for MemoCreated {
    const NAME: &'static str = "memo.created";
    const AUDIT: bool = true;

    fn actor(&self) -> Option<String> {
        Some(self.actor.clone())
    }

    fn subject(&self) -> Option<String> {
        Some(self.memo.title.clone())
    }
}
// …
    let mut transaction = events.begin().await?;
    // Only the answer may have been lost the last time.
    transaction.expect_new("memo", &current.sub).await?;
// …
    .insert(transaction.connection())
    .await?;
    let response = MemoResponse::from(memo);
    transaction.made("memo", &current.sub, &response.id.to_string()).await?;
    transaction
        .emit(&MemoCreated {
            actor: current.sub,
            memo: response.clone(),
        })
        .await?;
    transaction.commit().await?;
```

- **`AUDIT`이 `true`인 이벤트만 활동 기록에 남습니다.** `actor`는 그 일을 한 관리자의 아이디, `subject`는 제목처럼 나중에
  찾을 때 쓰는 이름입니다.
- **개인정보를 보거나, 내려받거나, 지우면** `const AUDIT_KIND: AuditKind = AuditKind::Personal;`을 더합니다. 보관하는 기간이 다릅니다.
- **이벤트 이름의 끝말이 활동 기록의 '행위'가 됩니다.** `viewed`, `downloaded`, `exported`, `created`, `uploaded`, `updated`, `edited`,
  `changed`, `published`, `unpublished`, `approved`, `rejected`, `deleted`, `restored`, `purged`, `sent` 가운데 하나로 끝냅니다. 다른 말이면
  '기타'로 나오고, '열람'으로 찾을 때 빠집니다.
- **비밀번호, 토큰, 필요 없는 개인정보는 이벤트에 넣지 않습니다.** 활동 기록은 몇 년 동안 남습니다.
- **`expect_new`와 `made`는 두 번 저장되는 것을 막습니다.** 저장은 됐는데 답만 못 받은 사람이 버튼을 다시 눌러도 하나만 생깁니다. 화면은
  `useMakeOnce`로 보냅니다.

활동 기록에 나오는 문구는 `ui/activity.ts`에 적습니다. 적지 않으면 끝말과 `subject`로 나옵니다.

## 관리자 아이디를 저장할 때

작성자처럼 관리자의 아이디가 들어가는 칸은 모두 `accounts`에 적습니다. 계정을 지워도 활동 기록을 보관하는 동안(3년 또는 5년)은 마지막
이름을 보여 줍니다. 그 뒤에 서버가 이 칸들을 한꺼번에 비우고, 같은 아이디를 다시 쓸 수 있게 됩니다. 빠뜨린 칸은 비워지지 않아, 나중에 그
아이디를 쓰는 사람이 예전 글의 작성자로 보입니다.

```rust
// plugins/forms/src/lib.rs
    accounts: [
        AccountPlace::column(definition::Column::CreatedBy),
        AccountPlace::json(definition::Column::Edits, &["editedBy"]),
        AccountPlace::column(models::deletion::Column::DeletedBy),
    ],
```

- JSON 칸 안에 있으면 `AccountPlace::json`, 이벤트에 다른 이름으로 들어 있으면 `AccountPlace::event`를 씁니다.
- 화면에서 빈 아이디는 '없음'이 아니라 '지운 계정'입니다. `@/lib/content-edit`의 `accountName`이 그렇게 보여 줍니다.

## 설정

구조체 하나를 `settings`에 적으면 저장하는 API와 설정 화면(`/<이름>/settings`)이 저절로 생깁니다. `Default`가 처음 값입니다.

```rust
// plugins/example-memo-plugin/src/lib.rs
/// Settings rendered by the framework's schema-generated form.
#[derive(Debug, Default, Serialize, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct MemoSettings {
    pub compact_mode: bool,
    pub footer_note: String,
}
// …
    settings: MemoSettings,
```

코드에서는 `SettingsStore`로 읽습니다.

```rust
// plugins/media/src/routes/mod.rs
    Extension(settings): Extension<SettingsStore>,
    Extension(current): Extension<CurrentUser>,
) -> Result<Json<MediaSettings>, PluginError> {
    current.require_staff()?;
    Ok(Json(settings.get::<MediaSettings>(PLUGIN_NAME).await?))
```

- **바뀐 것만 저장됩니다.** 다른 관리자가 그사이 바꾼 설정을 되돌리지 않습니다. 목록인 설정은 `settings_lists: { languages: "code" }`처럼
  항목을 가리는 이름을 적어야 항목마다 따로 저장됩니다.
- 저장하기 전에 다른 자료와 맞는지 봐야 하면 `settings_check`에 함수를 적습니다.
- 화면을 직접 만들려면 `app/settings/page.tsx`를 둡니다. 같은 폴더의 `route.meta.json`에는 `"menu": false`를 적습니다. 예는
  `plugins/example-plugin/ui/ExampleSettings.tsx`입니다.
- 비밀번호나 키는 설정에 넣지 않습니다. [비밀 값](#비밀-값)으로 저장합니다.

## 언어별로 쓰고 게시하는 콘텐츠

페이지처럼 초안을 쓰고, 번역하고, 게시하는 글은 직접 만들지 않습니다. 칸만 정하면 목록과 편집 화면, API, 번역, 옛 주소, 휴지통, 검색,
웹훅까지 함께 생깁니다.

```rust
// plugins/content/src/lib.rs
/// Fields specific to the reference pages collection.
#[derive(Clone, Debug, Default, Serialize, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct PageFields {
    pub excerpt: String,
    pub body: RichText,
    /// Shared by every language.
    pub hero_image: Option<String>,
    /// Describes the image to people who cannot see it.
    #[serde(default)]
    pub hero_alt: String,
}

impl ContentFields for PageFields {
// …
    fn missing_text(&self) -> Vec<&'static str> {
        if self.body.is_empty() {
            vec!["body"]
        } else {
            vec![]
        }
    }
// …
yeollin_plugin::yeollin_content_collection! {
    module: pages,
    name: "pages",
    label: "Pages",
    label_ko: "페이지",
    fields: crate::PageFields,
    order: 30,
}
// …
    collections: [pages::registration()],
```

`ContentFields`에서 정하는 것입니다. 필요한 것만 적습니다.

| 이름 | 정하는 것 |
|---|---|
| `validate` | 저장할 때마다 보는 규칙 |
| `missing_text` | 게시하려면 꼭 있어야 하는 글. 초안에는 없어도 됩니다. |
| `text` | 번역하는 글. 이것이 바뀌면 번역이 '원문 바뀜'이 되고, 검색도 여기서 찾습니다. |
| `media`, `share_media` | 모든 언어가 함께 쓰는 이미지 |
| `missing_media_text`, `clear_media_text` | 이미지마다 있어야 하는 대체 글 |
| `has_title` | 배너의 이름처럼 제목이 관리자에게만 보이면 `false` |

- 편집기로 쓰는 글은 `String`이 아니라 `RichText`로 둡니다. 스크립트처럼 위험한 것을 걸러 냅니다.
- 이미지는 주소가 아니라 `media:…`로 저장합니다.
- 게시판의 글처럼 칸 말고도 필요한 것이 많으면 `own_content`로 등록하고 화면과 API를 직접 만듭니다. 예는 `plugins/faq`와
  `plugins/boards`입니다.

## 화면

### 메뉴와 주소

`page.tsx` 옆의 `route.meta.json`에 적습니다. 파일이 없으면 모두 기본값입니다.

| 이름 | 기본값 | 뜻 |
|---|---|---|
| `label`, `labelKo` | 주소의 끝말 | 메뉴의 이름 |
| `group` | 없음 | 메뉴의 묶음. `boards`, `content`, `members`, `engagement`, `commerce`, `site`, `security`, `system`. 뒤의 셋은 최고 관리자에게만 보입니다. |
| `icon` | 네모 네 개 | 묶음이 없는 메뉴의 아이콘. [Phosphor](https://phosphoricons.com)의 이름을 `FileText`처럼 적습니다. |
| `order` | `50` | 작을수록 위 |
| `access` | `authenticated` | `public`은 누구나, `guest`는 로그인하지 않은 사람만 |
| `adminOnly` | `false` | `true`면 최고 관리자만. 메뉴에 있는 화면에만 적습니다. |
| `menu` | `true` | `false`면 메뉴에 넣지 않습니다. |

`(orders)`처럼 괄호가 있는 폴더는 파일을 묶을 뿐 주소에 들어가지 않습니다. `(public)`이라고 이름 지어도 로그인 없이 열리지 않고,
`access`로만 정해집니다.

### 다른 화면에 나오는 것

플러그인 밖의 화면에 나오는 문구도 플러그인의 `ui/`에 둡니다. 그래야 플러그인을 빼면 함께 사라집니다. 파일 이름과 같은 이름으로 내보내고,
타입은 `@/lib/plugin-parts`에 있습니다.

| 파일 | 쓰이는 곳 |
|---|---|
| `activity.ts` | 활동 기록과 웹훅의 문구 |
| `menu.ts` | 메뉴에서 숨길 때 '그대로인 것' 안내. 게시판처럼 자료에 따라 바뀌는 메뉴도 여기 적습니다. |
| `demo.ts` | 서버 없이 브라우저에서 도는 데모의 답 |
| `member.tsx` | 회원 상세에 붙는 칸 |
| `account.tsx` | 관리자 계정을 지우기 전에 알리는 것 |
| `home.ts` | 관리자의 첫 화면 이름. 화면은 `app/home/page.tsx`이고, 한 앱에 하나만 됩니다. |
| `images.ts` | 콘텐츠의 이미지를 고르는 곳. `media`가 맡습니다. |
| `consent.tsx` | 약관에 동의를 받는 방법. `members`가 맡습니다. |

```ts
// plugins/popups/ui/menu.ts
import type { PluginMenu } from '@/lib/plugin-parts'

export const menu: PluginMenu = {
  stays: {
    en: 'The site goes on to show its popups.',
    ko: '등록한 팝업은 사이트에 그대로 보입니다.',
  },
}
```

### 라이브러리

React와 `@devup-ui`처럼 열린 CMS에 이미 있는 것은 `package.json`의 `devDependencies`에 적습니다. 편집기가 타입을 찾는 데만 씁니다.
플러그인만 쓰는 것은 `dependencies`에 적습니다. 같은 라이브러리를 다른 버전으로 적으면 만들 때 멈춥니다.

## 공개 API

사이트가 로그인 없이 부르는 주소는 `public_api_routes`에 하나씩 적습니다. `/api/<이름>` 뒤의 주소이고, 적지 않은 것은 모두 로그인해야
열립니다.

```rust
// plugins/faq/src/lib.rs
    public_api_routes: ["/public"],
```

- **주소 하나가 통째로 열립니다.** 그 주소에 있는 `get`, `post`, `delete`가 모두 열리니, 관리자용 함수와 같은 주소에 두지 않습니다.
- `/{id}`처럼 바뀌는 주소는 적을 수 없습니다. `?slug=about`처럼 물음표 뒤로 받습니다.
- 답에는 방문자가 봐도 되는 것만 넣습니다. 초안, 관리자의 아이디, 메모는 넣지 않습니다.
- 예약한 때가 됐는지는 물을 때마다 계산합니다. [저절로 하는 일](#저절로-하는-일)이 돌 때까지 기다리지 않습니다.

## 올린 파일

`runtime_storage: true`를 적으면 저장소를 쓸 수 있습니다. 파일은 앱의 저장 폴더에 플러그인마다 따로 들어갑니다.

```rust
// plugins/media/src/routes/mod.rs
#[derive(vespera::Multipart, Schema)]
#[try_from_multipart(strict)]
pub struct UploadMediaRequest {
    #[form_data(limit = "50MiB")]
    pub file: FieldData<vespera::tempfile::NamedTempFile>,
}
// …
    Extension(storage): Extension<RuntimeStorage>,
    Extension(settings): Extension<SettingsStore>,
    Extension(current): Extension<CurrentUser>,
    TypedMultipart(upload): TypedMultipart<UploadMediaRequest>,
) -> Result<Json<MediaResponse>, PluginError> {
    current.require_staff()?;
```

- 2MB보다 큰 것을 받으려면 `request_body_limit`도 적습니다. 이것은 통로의 크기일 뿐이니 칸마다 `limit`을 따로 둡니다.
- **파일의 종류는 이름이나 보낸 쪽의 말이 아니라 내용으로 가립니다.** `yeollin_plugin::format`이 이미지, PDF, HWP, 오피스 문서를
  가려 줍니다.
- 올린 이름은 보여 줄 때만 쓰고, 저장할 때는 새로 만든 ID를 씁니다.
- 앞에 프록시가 있으면 그쪽의 크기 제한도 올려야 합니다.

## 대시보드

숫자와 그래프를 내놓으면 관리자가 골라 놓습니다. 기간별 표와 엑셀은 그래프에 저절로 붙습니다.

```rust
// plugins/forms/src/widgets.rs
pub(crate) fn new_responses() -> Widget {
    Widget::number(
        "new-responses",
        WidgetText::new("New form responses", "새 폼 응답"),
        // Every form, today.
        "/forms/submissions?days=1",
        |WidgetContext { db, days, .. }| async move {
            let count = submission::Entity::find()
                .filter(within(&days))
                .count(&db)
                .await?;
            Ok(NumberData {
                value: count as f64,
                unit: responses(),
                note: Some(WidgetText::new("Received today", "오늘 접수")),
            })
        },
    )
}
```

- **숫자는 할 일을 알리는 데 씁니다.** 플러그인을 붙이면 바로 보입니다. 할 일이 아니면 `.hidden()`으로 꺼 둡니다.
- 그래프(`Widget::chart`)는 관리자가 켤 때까지 꺼져 있습니다.
- 최고 관리자만 여는 화면의 숫자면 `.admin_only()`를 붙입니다.
- 날짜는 사이트의 시간대로 셉니다. `days.since()`부터 `days.until()`까지 읽고 `days.count`로 나눕니다.
- 게시판마다 '새 글 쓰기'처럼 자료에 따라 생기는 바로가기는 `shortcuts`로 내놓습니다.

## 휴지통

`collections`로 만든 콘텐츠는 저절로 휴지통에 갑니다. 다른 것을 보내려면 자기 표에서 지우면서 같은 트랜잭션에서 넘깁니다.

```rust
// plugins/media/src/trash.rs
    asset::Entity::delete_by_id(&file.id).exec(db).await?;
    let file = MediaResponse::from(file);
    let item = Discarded {
        id: file.id.clone(),
        kind: PLUGIN_NAME.to_string(),
        name: file.original_name.clone(),
        storage: Some(PLUGIN_NAME.to_string()),
        size_bytes: file.size_bytes,
        data: serde_json::to_value(file).map_err(unreadable)?,
        parent: None,
    };
    trash.discard(db, actor, item).await?;
```

- 되돌리는 함수와 함께 `trash: [TrashKind::new(…)]`에 등록합니다. 예는 `plugins/faq/src/trash.rs`입니다.
- `data`는 30일 뒤에 읽힐 수도 있습니다. 구조체에 칸을 더하면 `#[serde(default)]`를 붙입니다.
- **휴지통이 없는 앱에서는 바로 지워집니다.** 화면의 확인 문구를 두 경우로 나눕니다.
- 지웠다고 믿어야 하는 개인정보는 휴지통에 넣지 않습니다. 폼의 응답은 바로 지워집니다.

## 개인정보

방문자의 이름, 연락처, 보낸 글을 저장하면 다음을 모두 합니다.

1. `personal_data: true`를 적습니다. 활동 기록이 없는 앱에는 넣을 수 없게 됩니다.
2. 관리자가 **보거나, 내려받거나, 지울 때** `AuditKind::Personal`인 이벤트를 남깁니다. 이벤트에는 누구의 것인지 번호만 넣습니다.
3. **보관 기간**을 둡니다. `disposals`에 등록하면 **개인정보 파기** 화면에서 1·3·6개월, 1·3·5년, '자동으로 파기하지 않음' 가운데
   고릅니다.
4. 저장할 때 파기할 날을 함께 적고, [저절로 하는 일](#저절로-하는-일)에서 지웁니다. 그래야 파기 플러그인이 없는 앱에서도 지워집니다.
5. **지운 것의 ID를 남깁니다.** 백업을 복원하면 되살아나기 때문입니다.

```rust
// plugins/forms/src/keeping.rs
/// A server that was off at night does it once it is on again.
async fn erase_due(events: &EventBus, storage: &RuntimeStorage) -> PluginResult<()> {
    let clock = Clock::read(events.database()).await?;
    let is_due = || Condition::all().add(submission::Column::EraseAt.lte(clock.now));
    let all = submission::Entity::find().filter(is_due());
    while all.clone().count(events.database()).await? > 0 {
        let transaction = events.begin().await?;
        let db = transaction.connection();
        let items = erase(db, storage, is_due()).await?;
        // One entry for the night.
        kind()
            .disposed(items, DisposalReason::Expired, None)
            .record_since(db, clock.now)
            .await?;
        transaction.commit().await?;
    }
    Ok(())
}
```

- **파기할 날은 직접 더하지 않고 `Period::after`로 구합니다.** 시작한 날은 세지 않고, 마지막 날의 다음 날 새벽 3시에 파기합니다. 직접 더하면
  하루 일찍 지우기 쉽습니다.
- 문의처럼 처리를 마친 날부터 세는 자료는 받을 때의 기간을 저장해 두고, 마친 날에 파기할 날을 적습니다. 예는
  `plugins/inquiries/src/keeping.rs`입니다.
- 기간을 바꿔도 **이미 정해진 날은 그대로 두고,** 파기할 날이 없던 자료에만 새로 적습니다. 방문자에게 그렇게 알리고 받았기 때문입니다.
- **플러그인을 빼면 저절로 파기되지 않습니다.** 빼기 전에 저장된 개인정보를 먼저 지웁니다. 빼는 방법은
  [시작하기의 '기능 빼기'](getting-started.md#기능-빼기)에 있습니다.
- 파기 내역에는 몇 건인지만 남기고 누구의 것인지는 적지 않습니다.
- `DisposalKind`를 만드는 것까지 모두 보려면 `plugins/forms/src/keeping.rs`를 여세요.

## 복원한 뒤에 할 일

백업으로 되돌리면 그사이 지운 개인정보와 이미 보낸 메일이 되살아납니다. 플러그인이 자기 몫을 바로잡습니다.

```rust
// plugins/forms/src/keeping.rs
    let note = serde_json::json!({ "what": what });
    Ok(Erasure::new(PLUGIN_NAME, id, note).remember(db).await?)
// …
/// A backup brings back forms and responses that have been deleted since it was made.
pub(crate) async fn erase_again(
    context: JobContext,
    erased: Vec<Erasure>,
) -> anyhow::Result<()> {
```

```rust
// plugins/forms/src/lib.rs
    after_restore: keeping::erase_again,
    stays_erased: RestoreNote::new(20, "deleted forms and their responses", "지운 폼과 폼 응답"),
```

- 지울 때 `Erasure::remember`로 ID를 남기면, 복원한 뒤 `after_restore`가 그 목록을 받습니다. 두 번 돌 수도 있으니 이미 없는 것은
  오류로 보지 않습니다.
- **보내려고 기다리던 것은 이미 보낸 것입니다.** 멈춘 것으로 바꿔 두 번 가지 않게 합니다.
- 동의를 거둔 기록처럼 되돌아가면 안 되는 것은 `carries_over`로 복원하기 전의 DB에서 옮깁니다. 예는 `plugins/members/src/consent.rs`입니다.

## 비밀 값

다른 서비스의 키처럼 다시 꺼내 써야 하는 값은 `Seal`로 암호화해서 저장합니다. 열쇠는 서버의 `JWT_SECRET`이라 DB만 가져가서는 읽을 수
없습니다.

```rust
// plugins/mail/src/server.rs
const PASSWORD: &str = "mail/password";
// …
    server.password = seal.open(PASSWORD, &server.password).unwrap_or_else(|error| {
        tracing::warn!(%error, "Someone has to enter the password for mails again");
        String::new()
    });
// …
    server.password = seal.seal(PASSWORD, &server.password)?;
```

- 첫 번째 값은 무엇에 쓰는 비밀인지입니다. 넣을 때와 꺼낼 때 같아야 합니다.
- `JWT_SECRET`이 바뀌면 열리지 않습니다. 멈추고 다시 넣어 달라고 알립니다. `needs_key`에도 적습니다.
- **비밀 값은 API의 답, 이벤트, 로그에 넣지 않습니다.** 사람이 로그인하는 비밀번호는 암호화가 아니라 해시로 저장합니다.

## 메일

보낼 메일의 종류와 처음 문구를 `mails`에 등록합니다. 관리자가 문구를 바꾸고 다른 언어로도 쓸 수 있습니다. 보낼 때는 저장하는 트랜잭션에
넘깁니다. 저장되지 않으면 메일도 나가지 않습니다.

```rust
// plugins/forms/src/submit.rs
            let mail = Mail {
                template: mails::RECEIVED,
                to: address,
                locale: None,
                values: vec![
                    (mails::FORM_NAME, MailText::Plain(form.name.clone())),
                    (mails::NUMBER, MailText::Plain(number.to_string())),
                    (mails::RECEIVED_AT, MailText::Plain(clock.shown(now))),
                    (mails::LINK, MailText::AdminPage(page)),
                ],
                until: None,
                person: None,
                about: None,
            };
            mailer.send(transaction.connection(), mail).await?;
```

- 메일 플러그인이 없는 앱에서는 아무 일도 하지 않습니다. `mailer.is_there()`로 알 수 있고, 메일이 꼭 있어야 하면 `needs: ["mail"]`을
  적습니다.
- **관리자에게 가는 메일에는 개인정보를 적지 않고** 관리자 화면의 주소를 넣습니다.
- 방문자에게 보내면 `person`에 그 사람의 ID를 적습니다. 그 사람을 지울 때 발송 이력도 함께 지울 수 있습니다.
- 끝나는 때가 있는 주소가 들었으면 `until`을 적습니다.
- 종류를 등록하는 예는 `plugins/forms/src/mails.rs`입니다.

## 로그인한 방문자

공개 API를 부른 사람이 회원인지는 `Visitors`에게 묻습니다. 회원 플러그인이 없는 앱에서는 늘 없는 것으로 답합니다.

```rust
// plugins/inquiries/src/routes/public.rs
    Extension(visitors): Extension<Visitors>,
    headers: HeaderMap,
// …
    let member_id = visitors.find(events.database(), &headers).await?;
```

- 회원의 이름이나 이메일을 옮겨 적지 않고 **ID만** 저장합니다. 관리자 화면에는 `visitors.show`로 이름을 받아 보여 줍니다.
- 회원을 지우면 `members.erased` 이벤트가 옵니다. [같은 트랜잭션에서 듣고](#다른-플러그인의-일을-듣기) ID를 비웁니다.

## 저절로 하는 일

서버가 켜질 때 한 번, 그 뒤로는 정한 만큼 쉬었다가 다시 합니다.

```rust
// plugins/boards/src/lib.rs
        PluginJob::new("unsaved attachments", attachments::PAUSE, attachments::forget_unsaved),
```

```rust
// plugins/boards/src/attachments.rs
/// Runs now and then. People choose files and leave without saving.
pub(crate) async fn forget_unsaved(context: JobContext) -> anyhow::Result<()> {
    let Some(storage) = &context.storage else { return Ok(()) };
    let earliest: DateTimeWithTimeZone =
        (Utc::now() - chrono::Duration::hours(UNSAVED_HOURS)).into();
```

- **서버가 꺼져 있었을 수 있습니다.** '새벽 3시에 한다'가 아니라 '할 때가 지난 것을 모두 한다'로 만듭니다.
- 할 일이 있는지 먼저 보고, 있을 때만 트랜잭션을 시작합니다.
- 실패하면 로그에 남고, 쉬었다가 다시 합니다.

## 다른 플러그인의 일을 듣기

다른 플러그인의 코드를 직접 부르지 않고 이벤트를 듣습니다. 상대 플러그인이 없는 앱에서도 그대로 돕니다.

```rust
// plugins/inquiries/src/lib.rs
    subscribers: [
        SubscriberRegistration::inline("forget members", ["members.erased"], |event, db| {
            Box::pin(state::forget_member(event, db))
        }),
```

| 종류 | 도는 때 | 쓰는 곳 |
|---|---|---|
| `inline` | 같은 트랜잭션 안. 실패하면 원래 일도 함께 취소됩니다. | 자기 표를 맞출 때. 네트워크나 파일은 쓰지 않습니다. |
| `deferred` | 저장이 끝난 뒤. 실패하면 다시 합니다. | 다른 서비스에 알릴 때. 두 번 올 수 있으니 두 번 와도 괜찮게 만듭니다. |

플러그인이 만든 이벤트는 웹훅으로 나가지 않습니다. 밖으로 나갈 수 있는 이벤트는 `plugins/webhooks/src/outgoing.rs`에 정해져 있습니다.

## 서버에서 실행하는 명령

화면을 열 수 없을 때 하는 일은 명령으로 만듭니다. `<실행 파일> <플러그인> <명령>`으로 부르고, `--help`에 모두 나옵니다.

```rust
// plugins/auth/src/lib.rs
    commands: [
        yeollin_plugin::PluginCommand::new(
            "recover-admin",
            "[username]  Give a locked-out administrator a temporary password",
            recovery::recover_admin,
        ),
```

사이트가 켜져 있는 동안에도 부를 수 있으니, 함께 바뀌는 것은 한 트랜잭션에서 바꿉니다. 결과는 `println!`으로 적습니다.

## 하지 않는 것

- **다른 플러그인의 `ui/`를 가져오지 않습니다.** 그 플러그인을 빼면 앱이 만들어지지 않습니다.
- **열린 CMS의 파일을 고치지 않습니다.** `.yeollin/`은 만들 때마다 새로 씁니다. 공통 화면에 빠진 것이 있으면 열린 CMS 저장소에서 고칩니다.
- `app/`에 컴포넌트를 두지 않습니다. `page.tsx`와 `route.meta.json`만 둡니다.
- 색, 글자 크기를 직접 적지 않고, 버튼과 창을 새로 만들지 않습니다.
- 실행 파일 안의 경로에 파일을 쓰지 않습니다. `RuntimeStorage`를 씁니다.
- 비동기 함수 안에서 오래 걸리는 계산이나 기다림으로 서버를 멈추지 않습니다.

## 다 만들었으면

- [ ] 모든 API가 권한을 묻고, 일반 관리자로 불러 보면 최고 관리자용은 403이 나온다.
- [ ] 로그인하지 않고 부르면 공개 API만 답한다.
- [ ] 만들고 고치고 지운 것이 활동 기록에 '기타'가 아닌 이름으로 나온다.
- [ ] 관리자 아이디가 든 칸이 모두 `accounts`에 있다.
- [ ] 개인정보를 다루면 `personal_data`, 열람 기록, 보관 기간, 복원한 뒤에 다시 지우기가 모두 있다.
- [ ] 비밀 값이 API의 답, 이벤트, 로그에 없다.
- [ ] 문구가 두 언어로 있고, 영어로도 화면을 봤다.
- [ ] 플러그인을 뺀 앱을 만들어도 다른 화면에 버튼이나 문구가 남지 않는다.
- [ ] 마이그레이션과 `src/models`를 커밋했고, 새 DB와 쓰던 DB에서 모두 켜 봤다.
- [ ] 시험이 있고, [화면 패턴의 점검 목록](ui-patterns.md)도 봤다.

## 자주 막히는 곳

| 이럴 때 | 까닭과 방법 |
|---|---|
| `Duplicate OpenAPI schema name 'NotesSchema'` | 다른 플러그인에 같은 이름의 표가 있습니다. `models/`의 `name`을 바꾸고 마이그레이션과 코드를 다시 만듭니다. 아직 배포하지 않은 것이면 `migrations/`를 지우고 처음부터 만들면 됩니다. |
| `unknown field: …` | `yeollin_plugin!`에 없는 이름을 적었습니다. |
| `is already used by …; choose another name` | 이미 쓰는 주소입니다. 플러그인의 이름을 바꿉니다. |
| `is already defined by plugin …` | 두 플러그인의 화면 주소가 같습니다. |
| `is not valid route metadata` | `route.meta.json`에 없는 이름이 있거나 JSON이 틀렸습니다. |
| ``can only be `adminOnly` as a menu entry …`` | 메뉴에 없는 화면에 `adminOnly`를 적었습니다. 빼고 API에서 권한을 묻습니다. |
| ``needs `mail` ``, `handles personal data` | 함께 있어야 하는 플러그인이 없습니다. 알려 준 것을 `plugin add`로 붙입니다. |
| `frontend dependency … is required as …` | 같은 라이브러리를 다른 버전으로 적었습니다. 열린 CMS에 있는 것이면 `dependencies`에서 뺍니다. |
| `table '…' must have a primary key` | `models/`의 칸에 `primary_key`가 없습니다. |
| `a newer version of the application has changed the database` | 마이그레이션이 더 많은 가지에서 쓰던 DB입니다. 그 가지로 돌아가거나, 개발용이면 `db.sqlite`를 지웁니다. |
| 메뉴에 나오지 않음 | `bun dev`를 다시 켜고, 그래도 없으면 `bun yeollin plugin doctor`를 실행합니다. |
| 화면을 만들 때 `useSearchParams`에서 멈춤 | 그 컴포넌트를 `<Suspense>`로 감쌉니다. |
| API가 401로 답함 | 로그인하지 않았거나, 사이트가 부르는 주소를 `public_api_routes`에 적지 않았습니다. |
