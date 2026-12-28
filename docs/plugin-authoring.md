# Plugin authoring

A plugin is one Rust crate. It bundles its Axum/Vespera API routes, its vinext
frontend pages under `app/`, and optionally sea-orm models with vespertide JSON
migrations. Registering the crate in an application is all it takes to get both
halves. What a plugin has stored stays in the database when it is taken out again.

This guide walks through `plugins/example-memo-plugin`, the reference full-stack
plugin, end to end.

See also: [Getting started](getting-started.md),
[Your own repository](your-own-repository.md),
[Deployment and security](deployment-and-security.md),
[Architecture overview](architecture.md),
and the [README](../README.md).

## Crate layout

Plugins use a flat layout with `Cargo.toml` at the crate root. There is no `api/`
subdirectory.

```
plugins/example-memo-plugin/
├── Cargo.toml                          # crate manifest, at the root
├── package.json                        # what the pages import
├── tsconfig.json                       # extends packages/app/tsconfig.json
├── vespertide.json                     # database model + migration config
├── models/
│   └── memo.json                       # model definition
├── migrations/
│   └── 0001_initial.vespertide.json    # generated migration
├── src/
│   ├── lib.rs                          # yeollin_plugin! macro
│   ├── models/
│   │   ├── mod.rs
│   │   └── memo.rs                     # generated sea-orm entity
│   └── routes/
│       └── mod.rs                      # Vespera route handlers
├── app/
│   └── (memo)/
│       ├── page.tsx                    # frontend page
│       └── route.meta.json             # label, order, access, menu
└── ui/
    ├── Memos.tsx                       # what the page shows, with its dialogs
    ├── api.ts                          # calls to the API
    ├── memos-text.ts                   # words, in Korean and English
    └── demo.ts                         # answers of the API in the demo
```

Standalone applications under `apps/` use the same layout, with `src/main.rs`
instead of `src/lib.rs`.

## `Cargo.toml`

```toml
[package]
name = "example-memo-plugin"
version = "0.1.0"
edition = "2021"
license = "MIT"
description = "Example memo plugin with database CRUD for Yeollin CMS"

[dependencies]
yeollin-plugin = { path = "../../crates/plugin" }
vespera = { workspace = true }
serde = { workspace = true }
serde_json = { workspace = true }
sea-orm = { workspace = true }
axum = { workspace = true }
chrono = { workspace = true }
vespertide = { workspace = true }
anyhow = { workspace = true }
```

Shared dependencies come from the workspace root so every crate builds against
one version. `yeollin-plugin` is the only Yeollin crate a plugin needs; it
re-exports what the macro expands to.

A plugin without a database can drop `sea-orm`, `chrono`, and `vespertide`. See
`plugins/example-plugin/Cargo.toml` for the minimal set.

## `src/lib.rs` and the `yeollin_plugin!` macro

```rust
pub mod models;
pub mod routes;

yeollin_plugin::yeollin_plugin! {
    name: "example-memo-plugin",
    author: "DevFive",
    description: "Example memo plugin with database CRUD operations",
}

// Re-export entity for migrations
pub use models::memo;
```

Declaring the `routes` module is what pulls the route handlers into the crate.
The macro expands to `vespera::export_app!` plus a `metadata()` function, so the
handlers annotated with `#[vespera::route(...)]` anywhere under `src/` are
collected automatically.

### Macro fields

| Field | Required | Type | Meaning |
|-------|----------|------|---------|
| `name` | yes | string literal | The plugin name. Also becomes its frontend URL prefix. |
| `author` | no | string literal | Recorded in the exported plugin metadata. |
| `description` | no | string literal | Recorded in the exported plugin metadata. |
| `on_init` | no | expression | An `async fn(DatabaseConnection) -> anyhow::Result<()>` run once at startup. |
| `frontend` | no | bool literal | `true` by default. Set `false` for an API-only plugin with neither `app/` nor `ui/`. |
| `api_base` | no | string literal | Override the API namespace derived from `name`; never include `api`. |
| `settings` | no | Rust type path | Register a typed settings contract and its generated API and page. |
| `settings_check` | no | function | Gets a `SettingsChange` to refuse settings that do not fit the data, or to change the data so that it does. Runs in the transaction that saves them. |
| `settings_lists` | no | `{ list: "property" }` | Settings that are lists, each with the property that names its items, so that two people can change different ones. |
| `collections` | no | expression list | Register compile-time typed content collections and their generated CRUD surfaces. |
| `own_content` | no | expression list | Register content that the plugin has its own API and screens for. See [Content with its own screens](#content-with-its-own-screens). |
| `subscribers` | no | expression list | Register observe-only Inline or Deferred event subscribers. |
| `session_lookup` | no | function | Check every access token against the session it was issued for and the address (`ClientIp`) it is used from. For the one plugin that issues tokens. |
| `widgets` | no | expression list | Offer numbers and charts for the dashboard. See [Dashboard widgets](#dashboard-widgets). |
| `shortcuts` | no | expression list | Offer links for the shortcuts of the dashboard. See [Shortcuts](#shortcuts). |
| `restores_trash` | no | bool literal | Keep what people delete, because this plugin brings it back. For the `trash` plugin, or one that takes its place. |
| `chooses_periods` | no | bool literal | Administrators choose with this plugin for how long personal data stays. For the `disposal` plugin, or one that takes its place. |
| `serves_images` | no | bool literal | This plugin serves the images that content refers to with `media:`. Without one the public API and webhooks leave images out. For the `media` plugin, or one that takes its place. |
| `needs_images` | no | bool literal | The plugin cannot do without images, like banners. An application with it cannot be assembled without a plugin that serves them. |
| `needs_content` | no | bool literal | The pages of the plugin are of no use without content, so they stay out of the menu of an application without content collections. |
| `personal_data` | no | bool literal | The plugin handles personal data of visitors. An application with it cannot be assembled without a plugin that shows who used the data. |
| `shows_activity` | no | bool literal | This plugin shows who did what with personal data. For the `audit-log` plugin, or one that takes its place. |
| `needs` | no | string-literal list | Names of plugins that this one cannot do without, such as `mail`. An application without one of them cannot be assembled. |
| `set_up` | if something has to be done first | expression list | What to do before the plugin works, in that order. See [What to do first](#what-to-do-first). |
| `trash` | no | expression list | Kinds of things that the plugin deletes into the trash. See [The trash](#the-trash). |
| `names` | no | expression list | Tables with names that people write in each language, such as `NameTable::of::<categories::Entity>()`. Each has a text column `id` and a JSON column `names`. When the default language changes, rows without a name in the new one take over the one they had. Things in the trash do not: keep the default language with them, and call `names::take_over` when they come back. |
| `accounts` | if it stores usernames of administrators | expression list | Where they are, such as `AccountPlace::column(notes::Column::Author)`. See [Usernames of administrators](#usernames-of-administrators). |
| `disposals` | no | expression list | Kinds of personal data that go once a period is over. See [Personal data that goes one day](#personal-data-that-goes-one-day). |
| `jobs` | no | expression list | Work that goes on while the server runs. See [Jobs](#jobs). |
| `after_restore` | if it erases personal data or sends something | function | Put the data right after someone went back to a backup. See [After a restore](#after-a-restore). |
| `carries_over` | if it keeps records that nobody may take back | `CarryOver` | Bring them over from what was there before a restore. See [After a restore](#after-a-restore). |
| `stays_erased` | with `after_restore` | `RestoreNote` | What does not come back then, such as "deleted form responses". |
| `goes_back` | no | `RestoreNote` | What is as it was then, and what to do about it. |
| `needs_key` | if it stores secrets | `RestoreNote` | What stops working if the backup is of a server with another `JWT_SECRET`, and what to do about it. |
| `mails` | no | expression list | Kinds of mail that the plugin sends. See [Mails](#mails). |
| `takes_mail` | no | `MailCarrier` | Send the mails of all plugins, and tell whether they can go out. For the `mail` plugin, or one that takes its place. |
| `knows_visitors` | no | `VisitorBook` | Tell other plugins who has signed in on the site, and administrators who that is. For the `members` plugin, or one that takes its place. |
| `commands` | no | expression list | Register tasks an operator runs on the server. See [Server commands](#server-commands). |
| `public_api_routes` | no | string-literal list | Exact, fixed suffixes below this plugin's API namespace that the site calls. They do not require authentication, and are the public API in the catalog and in the list of plugins. |
| `open_routes` | no | string-literal list | The same for what is not for the site, such as where another service sends people back to. No list of the public API has them. |
| `runtime_storage` | no | bool literal | Require the host to configure a writable `RuntimeStorage` extension. |
| `always_in_menu` | no | bool literal | Administrators cannot hide the plugin from the menu. |
| `redirect_resolver` | no | function | Look up where a retired address leads now. For the `redirects` plugin, or one that takes its place. |
| `request_body_limit` | no | byte-count expression | Raise Axum's outer body ceiling; the handler must still enforce its tighter semantic limit. |

Anything else is a compile error: the macro rejects unknown fields.

The version and licence come from the crate manifest via `CARGO_PKG_VERSION` and
`CARGO_PKG_LICENSE`, so there is nothing to keep in sync by hand.

### What to do first

Some plugins are of no use until someone has set them up. Say so in the plugin, in both languages:

```rust
set_up: [
    yeollin_plugin::SetUpStep::required(
        "Connect a mail server. No mail goes out before that.",
        "메일 서버를 연결합니다. 그 전에는 메일이 나가지 않습니다.",
    )
    .at("/mail/settings"),
],
```

Use `required` if the plugin does not work before, or if nobody should open the site without it, such as
without terms for members to agree to. Everything else is `optional`. `at` is the page of
the admin where people do it. Leave it out for something on the server, such as an environment variable.
Do not list what is there from the beginning, and what people simply use the plugin for.

`yeollin plugin catalog` prints these steps with everything else that an application knows about its
plugins: what each does, which others it needs, its pages, and its public API. It builds the application
first and reads the binary, so the list is always that of the plugins that are installed.

```bash
yeollin plugin catalog --lang ko    # Markdown in Korean, or in English without --lang
yeollin plugin catalog --json       # both languages, and the schema of the settings
```

### Export identifier

The macro derives a PascalCase export identifier from `name`:
`"example-memo-plugin"` becomes `ExampleMemoPlugin`. The `yeollin_app!` macro
derives the same identifier from the plugin's module path
(`example_memo_plugin`). Hyphens and underscores collapse identically, so the two
always agree.

### `on_init` and vespertide

If you do not pass `on_init` and a `vespertide.json` file exists next to the
crate manifest, the macro generates one for you that runs
`vespertide::vespertide_migration!(&db)`. That is why `example-memo-plugin` never
writes an initialiser: its migrations are applied automatically at startup.

Pass `on_init` explicitly when you need more. `auth` does exactly that, to
run migrations *and* seed the first administrator:

```rust
yeollin_plugin::yeollin_plugin! {
    name: "auth",
    author: "DevFive",
    description: "Database-backed users and sessions",
    on_init: initialize,
    frontend: false,
}

async fn initialize(db: DatabaseConnection) -> anyhow::Result<()> {
    vespertide::vespertide_migration!(&db).await?;
    seed_first_admin(&db).await
}
```

`frontend: false` there means the crate ships no `app/` directory at all.

An `on_init` callback runs only when the application has a database configured.
If it returns an error, startup fails with the plugin name attached.

With a `vespertide.json` the build also keeps the number of your latest migration. A server does
not start if the database already has a later one, because a newer version of the plugin has
changed it. While you develop, that happens after you switch to a branch without the migration:
go back, or delete the local `db.sqlite`.

## Runtime files and multipart uploads

`include_dir!` embeds the static frontend at compile time and cannot hold files
created after deployment. A plugin that writes runtime objects declares the
capability and the host chooses a persistent root:

```rust
const REQUEST_BODY_BYTES: usize = 10 * 1024 * 1024 + 64 * 1024;

yeollin_plugin::yeollin_plugin! {
    name: "media",
    runtime_storage: true,
    request_body_limit: REQUEST_BODY_BYTES,
    public_api_routes: ["/file"],
}

let app = yeollin::app()
    .register_plugin(media::metadata())
    .with_storage_dir("./storage")
    .build();
```

Declaring `runtime_storage: true` makes startup fail clearly when the host omits
`with_storage_dir`. Merely building or exporting metadata never creates the
directory. At runtime, handlers extract `RuntimeStorage`; its
`store_file`, `open_file`, and `remove_file` methods accept only URL-safe
namespace and opaque-key segments. The settled layout is
`<root>/<namespace>/objects/<first-two-key-characters>/<key>`. Original
filenames are metadata only and never become paths.

Vespera provides typed multipart extraction and per-field byte limits:

```rust
use vespera::multipart::{FieldData, TypedMultipart};

#[derive(vespera::Multipart, vespera::Schema)]
#[try_from_multipart(strict)]
struct UploadRequest {
    #[form_data(limit = "10MiB")]
    file: FieldData<vespera::tempfile::NamedTempFile>,
}
```

The plugin-declared request budget only prevents Axum's 2 MiB default from
rejecting a legitimate upload before extraction. It is not validation. Keep a
hard `#[form_data(limit = ...)]`, enforce any lower typed setting in the
handler, and determine MIME from the bytes rather than trusting the multipart
header. `media` accepts only JPEG, PNG, GIF, WebP, PDF, HWP, HWPX, DOCX,
XLSX, and PPTX files.

`public_api_routes` contains suffixes, so `"/file"` above resolves to the exact
path `/api/media/file`. The authentication model is path-based, not
method-based: the macro rejects `"/"` because making the namespace root public
would expose every method mounted there. Dynamic segments, wildcards, queries,
fragments, traversal, and trailing slashes are rejected too. Put an opaque
reference in the query string when a public lookup is needed. The media plugin
uses `media:<32-lowercase-hex>` and content must persist that reference, never a
storage path or serving URL.

## Typed plugin settings

Declare a settings struct before `yeollin_plugin!` and pass its type to the
`settings` field:

```rust
use serde::{Deserialize, Serialize};
use vespera::Schema;

#[derive(Debug, Default, Serialize, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct MemoSettings {
    pub compact_mode: bool,
    pub footer_note: String,
}

yeollin_plugin::yeollin_plugin! {
    name: "example-memo-plugin",
    settings: MemoSettings,
}
```

The macro adds administrator-only `GET` and `PATCH` handlers at
`/api/example-memo-plugin/settings`. Values are deserialized through
`MemoSettings` before they are written, and the framework stores exactly one
JSON row for the plugin. Existing values survive restarts; `Default` seeds a
new installation.

A `PATCH` names only the settings that are different, such as
`{ "compactMode": true }`. The others stay as they are stored by then, so that two
administrators who have the page open do not undo each other's changes. A name that
`MemoSettings` does not have is refused. On a page of your own,
`saveSettings(path, opened, now)` from `@/lib/settings` sends what is different and
answers the latest `settings`, with `others` if someone else changed something since.
Tell people so with `savedNotice`.

A list is replaced as a whole, unless `settings_lists` tells what names its items:

```rust
yeollin_plugin::yeollin_plugin! {
    name: "site",
    settings: SiteSettings,
    settings_lists: { languages: "code" },
}
```

Then `{ "languages": { "set": [{ "code": "en", "public": false }], "remove": ["ja"] } }`
changes one language, removes another, and leaves the rest alone. `"order"` takes the
names in their new order if someone moved them. List the same property in
`SETTING_LISTS` of `@/lib/settings`.

In a setting that is an object, what a request does not name stays as it is, however deep
it is: `{ "texts": { "en": { "address": "Seoul" } } }` changes one text in one language. The
activity log keeps such a change with the key `texts.en.address`.

Plugin handlers can read the same value without parsing untyped JSON:

```rust
use axum::Extension;
use yeollin_plugin::SettingsStore;

async fn render(Extension(settings): Extension<SettingsStore>) -> anyhow::Result<()> {
    let settings = settings
        .get::<MemoSettings>("example-memo-plugin")
        .await?;
    // use settings.compact_mode
    Ok(())
}
```

Prebuild serializes Vespera's schema and `Default` into `plugins.json` and
generates `/<plugin>/settings`. To own the presentation, add
`app/settings/page.tsx`; that exact file replaces the generated page while the
typed API and persistence stay unchanged. A plugin that keeps its settings in tables
of its own brings the page in the same way, without `settings`. Do not place it under a
route group, and add a `route.meta.json` with `"menu": false`, or the page gets an
entry of its own in the menu.

## Names and the menu

The list of plugins at `/settings/plugins` reads what the plugin declares:

```rust
yeollin_plugin::yeollin_plugin! {
    name: "example-memo-plugin",
    title: "Memo",
    title_ko: "메모",
    description: "Saves short notes.",
    description_ko: "짧은 메모를 저장합니다.",
}
```

Every plugin with an entry in the menu gets a settings page, even without settings
of its own, because an administrator can hide the entry there. Start a settings
page of your own with `MenuCard` and `useInMenu` to offer the same. The list keeps
the order of the plugins in `yeollin_app!`. Set
`always_in_menu: true` for a plugin that people must always find.

## Typed content collections

A collection declares its plugin-specific fields as an ordinary Rust type. The
framework adds the shared content envelope: ID, title, slug, draft/published
status, author, created/updated timestamps, and the optional published
timestamp.

```rust
use serde::{Deserialize, Serialize};
use vespera::Schema;
use yeollin_plugin::ContentFields;

#[derive(Clone, Debug, Default, Serialize, Deserialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct PageFields {
    pub excerpt: String,
    pub body: String,
    pub hero_image: Option<String>,
}

impl ContentFields for PageFields {
    fn validate(&self) -> Result<(), String> {
        if self.excerpt.chars().count() > 240 {
            return Err("excerpt must be at most 240 characters".to_string());
        }
        Ok(())
    }

    fn missing_text(&self) -> Vec<&'static str> {
        if self.body.trim().is_empty() {
            vec!["body"]
        } else {
            vec![]
        }
    }
}

yeollin_plugin::yeollin_content_collection! {
    module: pages,
    name: "pages",
    label: "Pages",
    fields: crate::PageFields,
    order: 30,
}

yeollin_plugin::yeollin_plugin! {
    name: "content",
    frontend: false,
    collections: [pages::registration()],
}
```

Collection names are stable lowercase kebab-case identifiers. The macro emits
concrete request, response, query, and list types for `PageFields`; there is no
untyped route payload. `Default` seeds the generated editor, `Schema` describes
its controls at build time, and `ContentFields::validate` runs before every
write. Keep validation deterministic and free of I/O.

A draft may lack its title and any text that `missing_text` names. Publishing it,
or saving it while it is published, then answers `400` with the code `INCOMPLETE`
and the names in `missing`.

The example above owns these routes:

| Method | Path | Access | Purpose |
|--------|------|--------|---------|
| `GET`, `POST` | `/api/content/pages` | administrator | Paginated list and draft creation. |
| `GET`, `PUT`, `DELETE` | `/api/content/pages/{id}` | administrator | Read, update, or delete one entry. |
| `POST` | `/api/content/pages/{id}/publish` | administrator | Publish a draft. |
| `POST` | `/api/content/pages/{id}/unpublish` | administrator | Return published content to draft. |
| `GET` | `/api/content/pages/published?slug=about` | public | Fetch one published entry by its exact slug. |

### Formatted text

Use `yeollin_core::RichText` for a text that people write in the editor. It is
`{"html": "…"}` in JSON and in the database.

- Whatever arrives passes a filter. It keeps `p`, `br`, `h2`, `h3`, `strong`, `em`,
  `u`, `ul`, `ol`, `li`, `blockquote`, `a`, `img`, and tables with merged
  cells, and drops everything else, among it scripts, styles, and classes. There is
  no `h1`, because the title of the page is one.
- Links lead to `https`, `http`, `mailto`, `tel`, or a path that starts with `/`.
- A link with `target="_blank"` opens a new window. A website should tell people who
  use a screen reader, for example with a visually hidden "opens in a new window"
  at the end of the link.
- Images refer to the media library, such as
  `<img src="media:0123456789abcdef0123456789abcdef" alt="…">`. A website replaces
  the reference with the address of the file. `media()` lists the references.
- A plain string is accepted too. Its characters and line breaks stay as they are,
  so a field can change from `String` to `RichText` without a migration.
- `is_empty()` is true for empty paragraphs. An image or a table is not empty.

### Lists

The list takes these conditions, which apply together and to the whole
collection. `total` counts the entries that are left.

| Query | Meaning |
|-------|---------|
| `page`, `pageSize` | One page of up to 100 entries. |
| `status` | `draft` or `published`. |
| `search` | Part of the title or the slug. |
| `incomplete` | Code of a language in which the entry is `missing`, `draft`, or `outdated`. |
| `sort`, `order` | `updatedAt` or `title`, and `asc` or `desc`. The latest edit comes first by default. |

### Several editors

Saving must not undo an edit that the person has not seen. An entry has three
parts, each with the revision, time, and account of its last edit:

- `contentEdit`: the title and the fields in the default language.
- `slugEdit`: the slug and the old slugs, which all languages share.
- `mediaEdit`: the image, which all languages share.

Send the revisions that were on screen as `base`, such as
`{"title": "About us", "base": {"content": 3, "slug": 1}}`. If a part that the
request changes has a newer revision, nothing is saved and the answer is `409`
with the code `EDIT_CONFLICT`. `conflicts` names each part and its `edit`. To save
anyway, repeat the request with the revisions from the answer. A part that is
left out of `base` is not checked.

Send only what the person changed. As the image is one of the fields,
`fieldsToSave` can be `content` to leave the stored image alone, or `media` to
store nothing but the image.

A translation has one `revision`, which goes back in the same way.

An entry that was deleted answers `410` with the code `DELETED`, `deletedBy`, and
`deletedAt`, and with `restorable` while it is in [the trash](#the-trash).

### Requests that come again

Sometimes only the answer to a request gets lost: the server has made something, but the screen does
not know. People press the button again then, and would get a second one. So a screen sends the header
`Idempotency-Key` with every request that makes something, 16 to 64 letters, digits, or hyphens, and
the same one when it tries again. A handler asks for it before it checks anything that would refuse
a second one, and tells what it has made in the same transaction:

```rust
let mut transaction = events.begin().await?;
transaction.expect_new("memo", &current.sub).await?;
let memo = /* … insert it … */;
transaction.made("memo", &current.sub, &memo.id).await?;
transaction.commit().await?;
```

The second request gets `409 ALREADY_MADE` with `madeId`, and the screen saves to that what someone has
changed since. `useMakeOnce` in `@/lib/make-once` does it for a dialog. The editors for content and
entries do it by themselves, and so do content collections on the server. Requests without the header
make something every time.

The server only keeps the number, who sent it, and the ID, for a week. **Never keep what was in the
request**, as it would still be there once someone has erased the record.

### Languages

The `site` plugin holds the default language and the ones content is translated
into. An entry carries the default language itself. The others have an endpoint:

| Method | Path | Access | Purpose |
|--------|------|--------|---------|
| `GET`, `PUT` | `/api/content/pages/{id}/translations/{locale}` | staff | Read or save one translation. |
| `GET` | `/api/content/pages/published?slug=about&locale=en` | public | Fetch an entry in one language. |

`languages` of an entry tells how far each one is:

- `missing`: nothing has been written.
- `draft`: someone has started. A translation stays a draft, whatever it contains,
  until it is saved with `"complete": true`, which needs every required text.
- `complete`: the translation is public.
- `outdated`: complete and still public, but the default language has changed
  since. Saving the translation again clears the mark, with or without a change.
  Send back the `sourceRevision` that came with it, so that saving does not clear
  a change nobody has seen.

An entry is always in the default language, so another default language makes the two
change places in every entry: the old one becomes a translation that is up to date.
All entries have to be `complete` in the new one for that, also those in the trash, or
saving the settings fails with `DEFAULT_LANGUAGE_INCOMPLETE`. Every entry gets a
`content.languages_changed` event, as does every published one that looks different
since a language became public or private.

The public answer has the title, slug, fields, `publishedAt`, and `updatedAt`. It
names no accounts. It also has the `locale` of its content and `translated`. Without a
complete translation, or while the language is not public, the default language
stands in and `translated` is `false`. A site can choose to send the entry without a
text instead, with `missingTranslation` in the settings of the `site` plugin.

A collection says what belongs to all languages by implementing more of
`ContentFields`:

| Method | Meaning |
|--------|---------|
| `text` | What translators work from. A change outdates the translations. Everything by default. |
| `media` | The image that all languages show. Replacing it outdates them as well. |
| `share_media` | Copies that image from the default language into a translation. |
| `missing_media_text` | Descriptions the image still needs, such as its alternative text. |
| `has_title` | Return `false` if the title only tells administrators what the entry is, like the name of a banner. Every language has the same then, and a translation needs none. |
| `clear_media_text` | Empties those descriptions once there is another image. |

### Old slugs

A customer site fetches content by slug, so a new slug breaks the links people
already have. Send `"rememberOldSlug": true` together with the new `slug`, and
the entry keeps answering for the one it had:

```
GET /api/content/pages/published?slug=about        410 Gone
{ "error": "This content has a new slug", "code": "MOVED", "movedTo": "company" }
```

The answer carries no content. It is up to the site to redirect its visitor to
the page for `movedTo`. A slug that never led anywhere, and every slug of an entry
that is a draft or deleted, answers `404`.

- After several changes every old slug leads to the current one. An entry that
  goes back to an old slug stops listing it as old.
- `oldSlugs` in the response lists each `slug` and until when it was used
  (`usedUntil`). Send the slugs to keep, as `["about"]`, to let the others go.
- Another entry cannot take a slug that still leads somewhere. The answer is `409`
  with the code `OLD_SLUG` and the title of that entry in `usedBy`; a slug in use
  has the code `DUPLICATE_SLUG`.
- `content.old_slugs_changed` records which slugs were added or removed.

### Images

Content refers to images with `media:` and an ID, in formatted text and in fields of its
own. In an application without a plugin that declares `serves_images`, visitors get
the entry without them, and `missing_media_text` is not asked for. The default
`without_images` of `ContentFields` empties every field that is such a reference, which
needs an `Option<String>`. Write your own if your fields keep references in another way.

### Access and storage

The public route is fixed and whole-path exact. The slug remains a query value,
so no dynamic route has to be exempted from authentication. Drafts return 404
there. Management handlers always call `require_staff()`; authentication alone does
not authorize them.

All collections share the framework-owned `content_entries` table. Slugs are
unique within a collection, while collection-specific fields are serialized
from and back into their concrete Rust type. Create, update, publish, unpublish,
and delete emit audit-enabled `content.*` events in the same transaction as the
write. The original author is retained across later edits.

Prebuild exports each field schema and writes a collection hub plus a reusable
list/editor page under `/<plugin>/<collection>`. It never fetches during SSG.
Primitive fields get native form controls; object and array fields get a JSON
editor. A plugin can therefore set `frontend: false` and still ship the generated
content UI. Because persistence is shared, registering any collection requires
the host application to configure a database.

Content may store media references such as
`media:0123456789abcdef0123456789abcdef`. Validate the canonical reference in
the field type and store that reference, not `/api/media/file?...`, an original
filename, or a runtime storage path.

### Content with its own screens

Content that needs more than the shared fields, such as posts that belong to a board,
gets an API and screens from its plugin. Declare it with `own_content` instead of
`collections`:

```rust
own_content: [
    OwnContent::new::<PostFields>("posts", "Posts", "/boards", state).with_label_ko("게시판 글"),
],
```

`state` answers with what visitors see of an entry, for webhooks after someone has changed
the languages of the site. Add `.admin_only()` if only administrators can open the page, so
that nobody else finds the entries in the search, or `.not_searched()` if nobody should.

The entries are kept with `ContentRepository::<PostFields>::new(db, "posts")`, so the
progress of the languages, changing the default one, and the search include them.
Nothing else is generated: no routes, no pages, no menu entry, and no kind of the
trash. The page of the list opens an entry with `?edit=<id>`, in another language with
`&lang=<code>`, as the search links to it that way.

To save what belongs to an entry together with it, use `create_in`, `update_in`,
`transition_in`, `save_translation_in`, and `delete_in` with the connection of a
transaction. They emit nothing, so the plugin emits the `content.*` events before it
commits, with `own` in the snapshot of the entry. It says whether visitors could see the
entry before and can now, and what the public API finds it by. Webhooks go by that. When
that changes by itself, such as at a planned time, emit `ContentSeenChanged` from a job.

A list of the plugin adds conditions to `ContentQuery`: `only` takes `entry_in` with a
query for the IDs of the entries, and `first` is for those on top. What `delete_in` gets
as `own` waits in the trash with the entry. A `TrashKind` named
`content_trash_kind("posts")` reads it with `own_part_in_trash` and calls
`restore_content`.

### Content search

The `search` plugin finds content by what is written in it, in every language of the
site and without an external service. A new collection needs nothing to be found: the
plugin looks in the title and in what `ContentFields::text` returns, which is also
what translators work from. Leave out of `text` what nobody would look for, such as
references to files.

The plugin keeps the texts in small letters in a table of its own, with the version of
each. Every search first reads the texts that have changed since the last one. No
event has to tell it about edits, translations, another default language, or the trash,
and saving content never waits for the index or fails because of it. The table starts
empty with the server, so the first search takes longer. It needs SQLite.

`GET /api/search` is for everyone who is signed in, as it also finds drafts. Only
administrators find content that is declared `admin_only`:

| Parameter | Meaning |
|-----------|---------|
| `q` | Words of 2 to 200 letters in all, in capital or small letters. An entry has to have every word in the title or the text of one language. A word can be a part of a longer one, so `축제` finds `문화축제`. |
| `page`, `pageSize` | 20 on a page, at most 50. |
| `status` | `draft` or `published`. |
| `language` | Code of a language of the site, to look in that one only. |

Entries with the words in the title come first, and among them the ones changed last.
`languages` names every language that has the words, in the order of the site, and
`title` and `excerpt` are in the first of them. The excerpt is plain text; clients must
not treat it as HTML. The editor of an entry opens in another language with `lang` in
its address, such as `/content/pages?edit=0123&lang=en`.

Texts in languages that the site does not have anymore, entries in the trash, and
entries of plugins that are not part of the application are not found.

## Typed events and subscribers

An event is a serializable Rust type with one stable name. The action and event
must use the same `EventTransaction`; there is no non-transactional emit API:

```rust
use axum::{Extension, Json};
use sea_orm::{ActiveModelTrait, Set};
use serde::Serialize;
use yeollin_plugin::{Event, EventBus, PluginError};

#[derive(Serialize)]
struct MemoCreated {
    id: i32,
}

impl Event for MemoCreated {
    const NAME: &'static str = "memo.created";
    const AUDIT: bool = true;
}

async fn create(
    Extension(events): Extension<EventBus>,
) -> Result<Json<i32>, PluginError> {
    let mut transaction = events.begin().await?;
    let memo = memo::ActiveModel {
        title: Set("Typed event".to_string()),
        ..Default::default()
    }
    .insert(transaction.connection())
    .await?;

    transaction.emit(&MemoCreated { id: memo.id }).await?;
    transaction.commit().await?;
    Ok(Json(memo.id))
}
```

`emit` inserts the JSON envelope into the framework's `events` table, then runs
matching Inline subscribers in that same transaction. `commit` commits the
action and event together before it wakes Deferred delivery. The background
drainer also polls, so a committed row is recovered after a process exits
between commit and wake.

`Event::AUDIT` defaults to `false`. Set it to `true` only when the payload is
useful as administrator-facing history. `Event::AUDIT_KIND` is `Change` unless
you set it: use `Personal` when someone reads, takes out, or deletes personal
data, and `Access` for sign-ins. The kinds are kept for different times.

An audited event should also tell who did it with `Event::actor`, the username
from `CurrentUser`, and what it was done to with `Event::subject`, in words that
people search for, such as a title. Both default to `None`; a record without an
actor is shown as work of the server. The IP address of the request is added to
audited events by itself.

#### Usernames of administrators

The activity log remembers a deleted account for years. After that others can have the
username, and must not be taken for the author of what the first one has written. So the
server changes the username to an empty text wherever it is, all at once. List every column
of your plugin that has one, as `accounts` of `yeollin_plugin!`:

```rust
accounts: [
    AccountPlace::column(notes::Column::Author),
    AccountPlace::json(forms::Column::Edits, &["editedBy"]),
    AccountPlace::event::<AssigneeChanged>(&["from", "to"]),
],
```

- The trash and the activity log are covered by the name of the column, also in camelCase:
  `updated_by` finds `updatedBy` in the payload of an event. If an event has a username under
  another name, list that with `AccountPlace::event`.
- A test of the example application finds columns that are not listed, but only by their names:
  `author`, `actor`, `assignee`, and those that end in `by`. It cannot look into JSON. List
  those with `AccountPlace::json`, and the names in it.
- What people write into the `fields` of content stays as it is.
- On your screens an empty username is someone, not nobody: `accountName` and
  `accountNameQuery` of `@/lib/content-edit` show it as a deleted account. Compare with
  `null` to find out whether there is anyone.

End the name of an audited event in what was done, after a `.`, `_`, or `-`: the
activity log shows it by that word and lets people filter by it. It knows
`viewed`, `downloaded`, `exported`, `created`, `uploaded`, `updated`, `edited`,
`changed`, `published`, `unpublished`, `approved`, `rejected`, `deleted`,
`restored`, `purged`, and `sent`. An event with another word at its end is shown
as "Other". That matters most for `Personal` events: whoever looks for who read
personal data filters by "viewed".

The `audit-log` plugin reads those rows
directly from the outbox, newest first; it does not copy them into plugin-owned
storage. Audit payloads therefore need the same deliberate data-minimisation as
logs: do not emit passwords, tokens, secret values, or unnecessary personal
data. Its retention job deletes only processed audit rows, never pending
Deferred delivery state.

Register subscribers with an exact event-name filter. An empty list observes
all events:

```rust
use sea_orm::{DatabaseConnection, DatabaseTransaction};
use yeollin_plugin::{
    EventEnvelope, InlineSubscriberFuture, SubscriberRegistration,
};

fn record_projection(
    event: EventEnvelope,
    transaction: &DatabaseTransaction,
) -> InlineSubscriberFuture<'_> {
    Box::pin(async move {
        // Write through `transaction`; return an error to abort the action.
        let _ = (event, transaction);
        Ok(())
    })
}

async fn notify_external_system(
    event: EventEnvelope,
    db: DatabaseConnection,
) -> anyhow::Result<()> {
    // Network and filesystem work belongs here, after commit.
    let _ = (event, db);
    Ok(())
}

yeollin_plugin::yeollin_plugin! {
    name: "reporting",
    subscribers: [
        SubscriberRegistration::inline(
            "projection",
            ["memo.created"],
            record_projection,
        ),
        SubscriberRegistration::deferred(
            "external-notification",
            ["memo.created", "memo.updated"],
            notify_external_system,
        ),
    ],
}
```

Inline subscribers are intentionally narrow: they may only write to the same
database through the supplied transaction. They must not access the network or
filesystem, and nested event emission is rejected. Any Inline error makes the
event transaction uncommittable and rolls it back. Deferred delivery is
at-least-once, so Deferred handlers must be idempotent; a crash after the handler
succeeds but before the outbox row is marked can deliver it again.

### Signed webhooks

The `webhooks` plugin is the standard external Deferred subscriber. Its
administrator page at `/webhooks` configures endpoints and shows per-endpoint
delivery history. The API lives at `/api/webhooks`; signing secrets are accepted
when an endpoint is created or changed, but are never serialized back to a caller.
With the address of a messenger anyone can post to the channel behind it, so the list
only has the host and the last letters, such as `hooks.example.com/…a1b2`. Neither
the history nor the server log has more of it.

An endpoint asks for one or more of eight events. The server refuses every other
name, and an empty choice.

| Event | Sent when | `payload` |
|-------|-----------|-----------|
| `content.published` | An entry is published. | `content` |
| `content.updated` | Something that visitors see of a published entry changes: its content, slug, old slugs, or a translation that is public or was until now. | `content`, and `locale` if a translation changed |
| `content.unpublished` | An entry is taken down. | `content` without `fields` and times |
| `content.deleted` | A published entry is deleted. | `content` without `fields` and times |
| `forms.submitted` | A form gets a response. | `formName`, `number` |
| `inquiries.received` | An inquiry comes in. | `number` |
| `media.uploaded` | A file is uploaded, or comes back from the trash. | `media` |
| `media.deleted` | A file is deleted. | `id`, `reference`, `originalName` |

`content` is the entry in the default language: `id`, `collection`, `title`,
`slug`, `fields`, `publishedAt`, and `updatedAt`. A post has `board`, the slug of its
board, and `number` instead of `slug`. The body never has drafts,
names of accounts, or answers to a form:

```json
{
  "id": 41,
  "name": "content.updated",
  "payload": { "content": { "id": "…", "collection": "pages", "slug": "about" }, "locale": "en" },
  "createdAt": "2026-12-24T01:00:00+00:00"
}
```

A delivery that failed is sent again later, so messages can arrive out of order.
Use them to learn *what* changed and read the entry from the public API.

Events of the CMS are not passed on as they are. `plugins/webhooks/src/outgoing.rs`
names what may leave the server, so an event that a plugin adds stays inside.

The request has these headers:

| Header | Value |
|--------|-------|
| `Content-Type` | `application/json` |
| `X-Yeollin-Event` | Exact event name, such as `content.published` |
| `X-Yeollin-Delivery` | Stable per-endpoint delivery ID |
| `X-Yeollin-Signature` | `sha256=<lowercase hex HMAC-SHA256>` |

Verify the signature over the raw request bytes before parsing JSON. The
conceptual check is `HMAC-SHA256(endpoint_secret, raw_body)`. Compare the
supplied and calculated digests in constant time. Do not calculate the digest
over re-serialized JSON, because whitespace and object-key ordering can change
the byte sequence.

Who hears of an event is decided in the transaction that it happens in. An endpoint
that is added, turned on, or asks for the event later does not get it, not even when
someone sends it again to another one. A successful endpoint is not sent again when
another endpoint needs a retry.
Failures retry through the core outbox with delays of 1, 2, 4, 8 seconds and so
on, capped at five minutes. Each endpoint stops after five attempts and enters `dead_letter`.
A delivery that waits ends as well once its endpoint is turned off or no longer asks
for the event. Administrators can explicitly retry a dead letter while its immutable
source event still exists and the endpoint asks for it. `failure` of a delivery is one
of these names, and nothing that the network or the receiver said:

| Name | Meaning |
|------|---------|
| `timeout` | No answer within the time limit. |
| `unreachable`, `unknown_host` | No connection, or no such host. |
| `private_address` | The host is in a private network, and the endpoint may not use it. |
| `status` | The answer was not a success. `responseStatus` has it. |
| `turned_off`, `event_removed` | The endpoint changed while the delivery waited. |
| `interrupted` | Nothing was going to send it any more, found when the server started. |
| `not_sent` | Webhooks do not send this event any more. |
| `failed` | Anything else. The server log tells more. |

Every delivery has its own timeout (1–30 seconds), accepts only HTTP or HTTPS,
and refuses redirects. Before connecting, the plugin resolves the hostname,
blocks private, loopback, and link-local addresses by default, and pins the
validated DNS answers into the HTTP client to prevent DNS rebinding between the
check and connection. Unspecified, multicast, and IPv6 unique-local addresses
are refused too. `allowPrivateNetworks` is an explicit per-endpoint opt-out for
a trusted internal receiver; enabling it removes the address-range guard, not
the signature, timeout, or redirect protections.

The management routes are administrator-only:

| Method | Path | Purpose |
|--------|------|---------|
| `GET`, `POST` | `/api/webhooks` | List endpoints with their latest delivery, or create one. |
| `GET`, `PATCH`, `DELETE` | `/api/webhooks/{id}` | Read an endpoint with its whole address, change what is sent along, or delete it. |
| `GET` | `/api/webhooks/deliveries` | Paginated history with endpoint/status filters. |
| `POST` | `/api/webhooks/deliveries/{id}/retry` | Reset a dead letter and requeue its source event. |

Treat what webhooks send as a public contract with the receiving system. Never put
passwords, tokens, signing secrets, or unnecessary personal data in an event.

## Server commands

A command is a task that an operator runs on the server instead of a page or an
endpoint, for example because nobody can sign in. The application binary runs it
as `<app> <plugin name> <command>`, and `<app> --help` lists them all.

```rust
use yeollin_plugin::{CommandContext, PluginCommand};

async fn rebuild(context: CommandContext) -> anyhow::Result<()> {
    let removed = rebuild_index(&context.db, context.args.first()).await?;
    println!("Rebuilt the index, {removed} stale entries removed.");
    Ok(())
}

yeollin_plugin::yeollin_plugin! {
    name: "reports",
    commands: [PluginCommand::new(
        "rebuild",
        "[year]  Rebuild the report index",
        rebuild,
    )],
}
```

The plugin's `on_init` runs first, so its tables exist. Then the command runs and
the process exits without serving, with a non-zero status when it returns an error.
Write results to stdout; logs go to stderr. The site may be running at the same
time, so change related rows in one transaction, and use `context.events` when the
audit log should record the change.

`PluginCommand::on_backups` is for a command about the backups, which has to work when the
database does not. It gets a `BackupsContext` instead, and `on_init` does not run.

## Jobs

Some things have to happen without anyone asking for them, such as telling webhooks when
the time of a planned post has come. A job runs when the server starts, and then again
after every pause:

```rust
use std::time::Duration;
use yeollin_plugin::{JobContext, PluginJob};

async fn tidy(context: JobContext) -> anyhow::Result<()> {
    remove_what_nobody_needs(&context.db).await
}

yeollin_plugin::yeollin_plugin! {
    name: "reports",
    jobs: [PluginJob::new("tidy", Duration::from_secs(60), tidy)],
}
```

A job must cope with having missed any number of its turns, because the server may have
been off. Compare what is stored with what should be, rather than counting on the exact
time. Look first and begin a transaction only if there is something to do. A failure goes
to the log, and the job tries again after the pause. Do not decide in a job what visitors
get to see: compute that from the time when they ask.

## Secrets

A secret that your plugin needs again as it is, such as the key of another service, must not be
in the database for everyone to read. `Seal` encrypts it with a key that is not there either:

```rust
use yeollin_plugin::{PluginResult, Seal};

fn stored(seal: &Seal, id: &str, key: &str) -> PluginResult<String> {
    Ok(seal.seal(&format!("my-plugin/{id}/key"), key)?)
}
```

- Handlers get it with `Extension(seal): Extension<Seal>`, jobs from their `JobContext`, and
  subscribers with `SubscriberRegistration::deferred_with_seal`.
- The first argument says what the secret is for. `open` needs the same one, so a secret that
  someone copies to another row cannot be read there.
- `open` fails once the server has another `JWT_SECRET`. Do nothing without the secret then, and
  ask people to enter it again.
- Never answer with a secret, and keep it out of events and logs. Hash passwords that people sign
  in with instead, as nobody needs those again.

## Mails

Declare a template for each kind of mail, with the words to begin with in English and Korean.
Administrators change them, and write them in the other languages of the site.

```rust
mails: [
    MailTemplate::new(
        "tickets-answer",
        WidgetText::new("Answer to a ticket", "문의 답변"),
        WidgetText::new("Goes to whoever wrote the ticket.", "문의한 사람에게 갑니다."),
        FirstWords { subject: "Your ticket", body: "<p>{{answer}}</p>" },
        FirstWords { subject: "문의에 답변드립니다", body: "<p>{{answer}}</p>" },
    )
    .with(MailValue::site_name())
    .with(MailValue::new("answer", name, example).needed()),
],
```

Hand in a mail in the transaction in which its reason happens, so that nobody hears of
something that was not saved:

```rust
pub async fn answer(Extension(mailer): Extension<Mailer>, /* … */) -> /* … */ {
    let mail = Mail {
        template: "tickets-answer",
        to: ticket.email,
        locale: ticket.locale,
        values: vec![("answer", MailText::Formatted(answer))],
        until: None,
        person: Some(ticket.author_id),
        about: None,
    };
    mailer.send(transaction.connection(), mail).await?;
    transaction.commit().await?;
}
```

- An application may have no plugin that sends mails. `send` does nothing then, and
  `Mailer::is_there` tells. In the admin, `GET /api/mail-state` does, and also
  whether someone still has to connect a server.
- Set `until` for a mail with a link that ends. It is not tried after that, nobody can send it
  again by hand, and the link is forgotten as soon as the mail is sent or has failed.
- Set `person` to a random ID of whoever gets it, unless that is an administrator. When you erase
  the person, `Mailer::forget` deletes every mail with it from the history, whatever the address
  was. Jobs have a `mailer` in their `JobContext`.
- To hear what became of a mail, set `about` to a random ID of what it tells, and give the template
  `MailTemplate::heard_by` a function. It gets `Sent`, `Failed` with the reason, or `Again` when an
  administrator sends a failed mail once more, in the transaction that writes it down. If it fails,
  only what it did is undone: the mail is gone all the same.
- Another mail with the same `about` replaces one that has failed, which nobody can send from the
  history then. Say with `MailTemplate::sent_again_at` where people do that, and the history leads
  there.
- `Mailer::state` needs a connection of its own. Call it before you begin a transaction: a site on
  SQLite may have no other one, and the request would wait for itself.
- `MailTemplate::in_default_language` is for mails to administrators, whose language nobody
  knows. They are in the default language of the site whatever `locale` says.
- `MailText::AdminPage` is a page of the admin, such as `/tickets?edit=1`.
- Leave personal data out of mails to administrators, and link to it instead. Nobody can tell
  who has read a mail.

## Visitors who have signed in

An application may have a plugin with members. Ask `Visitors` who sends a request of the public API:

```rust
pub async fn submit(
    Extension(db): Extension<DatabaseConnection>,
    Extension(visitors): Extension<Visitors>,
    headers: HeaderMap,
) -> Result<Json<Submitted>, PluginError> {
    let member_id = visitors.find(&db, &headers).await?;
    // …
}
```

- It answers nothing for requests without a token, and in applications without such a plugin.
- A session that is over is an error, `401` with the code `SIGNED_OUT`. Nobody should believe to be
  known when that is not so.
- For administrators, `visitors.show(&db, &id)` has the username, or else the name without its
  middle, and the address of the person in the admin. There may be no name at all. It never has an
  email address, and answers nothing once the person is erased.
- Only keep the ID. When someone is erased, the event `members.erased` has it as `memberId`. Hear of
  it with `SubscriberRegistration::inline`, which is part of the same transaction: either everyone
  forgets the person, or nobody does.

## Requests that come twice

If only the answer of a request gets lost, the same one comes again with the same
`Idempotency-Key`. `EventTransaction::made_before` and `made` tell what it has made already. Work that
a handler spawns does not know the request. Wrap it in `in_same_request`, or the second one makes
another record. For files of visitors, `uploads::are_same` compares them with those that are there.

## Dashboard widgets

A plugin can offer numbers and charts for the first page of the admin. An
administrator arranges them at `/dashboard/settings`.

```rust
use yeollin_plugin::{ChartData, NumberData, Widget, WidgetContext, WidgetText};

fn open_orders() -> Widget {
    Widget::number(
        "open-orders",
        WidgetText::new("Open orders", "처리할 주문"),
        "/orders?status=open",
        |context| async move {
            Ok(NumberData {
                value: count_open(&context.db).await? as f64,
                unit: WidgetText::new("orders", "건"),
                note: None,
            })
        },
    )
}

fn order_trend() -> Widget {
    Widget::chart(
        "trend",
        WidgetText::new("Order trend", "주문 추이"),
        |WidgetContext { db, days, .. }| async move {
            let ordered_at = ordered_between(&db, days.since(), days.until()).await?;
            Ok(ChartData {
                subject: WidgetText::new("Orders", "주문"),
                unit: WidgetText::new("orders", "건"),
                note: None,
                days: days.count(ordered_at),
            })
        },
    )
}

yeollin_plugin::yeollin_plugin! {
    name: "orders",
    widgets: [open_orders(), order_trend()],
}
```

- A number shows at the end of the dashboard as soon as the plugin is installed,
  because it stands for work to do. Add `.hidden()` if it does not. A chart stays
  off until an administrator turns it on.
- A chart gets a details page with other periods, a table, and an Excel file.
  Nothing needs to be written for it.
- `context.trash` tells whether deleted things can come back in this application.
  Do not speak of the trash if they cannot.
- Days follow the time zone of the site. Load only what lies between
  `days.since()` and `days.until()`, and let `days.count` sort it into days; the
  range covers twice the period on the screen, to compare it with the one before.
- Everyone who can sign in sees a widget. Add `.admin_only()` when its numbers
  belong to a menu for administrators.
- Every widget loads by itself, so a slow or failing one does not hold up the rest.
- Add `.only_if(|db| ...)` to a widget that means nothing in some sites. The dashboard
  and its settings leave it out for as long as that is not true, and keep its place.
- Add `.parts(title, |context| ...)` to a chart that adds up several things, such as
  boards. The details page can then show what each of them contributes.
- `note` of a chart is what people should know about the count, such as what it leaves
  out. The details page shows it below the title.

### Shortcuts

A plugin can also offer links for the shortcuts of the dashboard, such as one for each
board. An administrator turns them on and puts them in order among other links.

```rust
use yeollin_plugin::{OfferedShortcut, ShortcutSource, WidgetText};

fn new_post() -> ShortcutSource {
    let kind = WidgetText::new("Board", "게시판");
    let help = WidgetText::new(
        "A new board brings a shortcut, which is off at first and goes with the board.",
        "게시판을 만들면 바로가기가 꺼진 채 생기고, 게시판을 지우면 함께 사라집니다.",
    );
    ShortcutSource::new("new-post", kind, help, |db| async move {
        let boards = every_board(&db).await?;
        Ok(boards.into_iter().map(|board| OfferedShortcut {
            id: board.id,
            name: WidgetText::new(
                format!("New post in {}", board.name.en),
                format!("{} 새 글 쓰기", board.name.ko),
            ),
            address: format!("/boards?board={}&edit=new", board.slug),
            owner: board.name,
        }).collect::<Vec<_>>())
    })
}

yeollin_plugin::yeollin_plugin! {
    name: "boards",
    shortcuts: [new_post()],
}
```

The plugin tells them anew each time, so they come and go with what they lead to. Give
each the ID of that thing: an arrangement is saved by it, so a link that comes back from
the trash is where it was.

## The trash

What people delete can come back for 30 days. The entries of every content
collection go to the trash by themselves, with their translations and old slugs. An
entry comes back as a draft, without the old slugs that lead somewhere else by then.
If its own slug is taken, whoever restores it chooses another one.

The `trash` plugin adds the screen `/trash` and the API `/api/trash`, both for
administrators only. **An application without it deletes at once**, and the screens say
that this cannot be undone. The framework keeps the items for the plugin and deletes
them for good after 30 days.

To send something else there, take it out of your own tables and discard it in the same
transaction. Then no list, public API, or address of a file shows it by mistake:

```rust
use yeollin_plugin::{Discarded, Trash};

// From the handler: Extension(trash): Extension<Trash>
let item = Discarded {
    id: order.id.clone(),
    kind: "orders".to_string(),
    name: order.title.clone(),
    storage: None,
    size_bytes: 0,
    data: serde_json::to_value(&order)?,
    parent: None,
};
trash.discard(transaction.connection(), &current.sub, item).await?;
```

Declare the kind with a function that writes an item back:

```rust
use yeollin_plugin::{TrashKind, WidgetText};

yeollin_plugin::yeollin_plugin! {
    name: "orders",
    trash: [TrashKind::new("orders", WidgetText::new("Orders", "주문"), restore)],
}
```

`restore` gets a `Restoring` with the item, the username of the administrator, and
another `slug` if they chose one. It answers `Restored::Done`, or `Restored::SlugTaken`
with a free one to suggest. Then the item stays in the trash, and the screen asks for
another slug.

- `data` may wait through an upgrade. Give new properties a default, so that what the
  version before has stored can still be read.
- For a file in the runtime storage, set `storage` to its namespace and use its key as
  the `id`. It stays until the item is deleted for good, and the framework removes it.
  If `trash` is `Trash::Skipped`, remove the file yourself after the commit.
- Do not send personal data there that people expect to be gone at once. Responses to
  forms are deleted right away.

## Personal data that goes one day

A plugin with personal data writes down on which day each item goes, and erases it then with a
[job](#jobs) of its own. So it works in an application without the `disposal` plugin too, which
only adds the screens for administrators.

Ask for the period when something begins to count, and keep the day with the item:

```rust
use yeollin_plugin::yeollin_core::{period_of, Period};

let period = period_of(&transaction, "orders", Period::Months(36)).await?;
let day = period.after(today); // The day after the last one. None if it stays
```

Declare the kind with the same name and the same first period:

```rust
use yeollin_plugin::{
    yeollin_core::Period, DisposalKind, DisposalWords, WidgetText, WithoutPeriod,
};

yeollin_plugin::yeollin_plugin! {
    name: "orders",
    disposals: [DisposalKind::new(
        "orders",
        DisposalWords {
            title: WidgetText::new("Orders", "주문"),
            from: WidgetText::new("From the day of the order", "주문한 날부터"),
            after: WidgetText::new("after the order", "주문 후"),
            without: WithoutPeriod::Endless(WidgetText::new(
                "Only orders that come in after you save stay.",
                "저장한 뒤 들어오는 주문만 자동으로 파기하지 않습니다.",
            )),
        },
        Period::Months(36),
        (|db, most| Box::pin(list(db, most)), |db, period| Box::pin(foresee(db, period))),
        (
            |transaction, period| Box::pin(schedule(transaction, period)),
            |transaction, what| Box::pin(dispose(transaction, what)),
        ),
    )],
}
```

- `list` answers the next lines, soonest first, how many there are, and how many items all of them
  stand for. Mask names in them, and
  write a `warning` with everything that goes for the question before someone erases it. A line
  can stand for many items of a day. Then set `until`, such as to the highest number among them.
- `foresee` answers how many have a day already, and how many have none and would be over by now.
- `schedule` gives a day to what has none, in the transaction that saves the period. **It leaves
  every day alone that is set**, as people were told the period before.
- If items can have a period of their own, add `with_exceptions` with a function that counts what has
  another one than the site, a note that this is possible, and what to call how many there are. `list` has them
  too, but `foresee` and `schedule` leave them alone.
- If each item keeps the period of the day on which it came in, as people agreed to that one, add
  `from_intake` with what to say then. `planned` of `foresee` has every item that keeps one.
- `dispose` erases a line now, but nothing behind its `until`. It answers how many are gone, which
  is none if someone else was faster. The `disposal` plugin keeps that in the history.

Your job tells the history itself, in the transaction that erases:

```rust
use yeollin_plugin::yeollin_core::DisposalReason;

// `kind()` is the `DisposalKind` that the plugin declares.
let gone = kind().disposed(items, DisposalReason::Expired, None);
gone.record_since(&transaction, began).await?;
```

`record_since` adds to the entry like it since then, so that a night is one entry. `record` always
makes a new one. Never tell the history whose data it was. Tell `Erasure::remember` what is gone, so
that it can stay gone after someone restores a backup.

## After a restore

When someone goes back to a [backup](backup.md), the site has what it had then: people who have left
since, responses that were erased, and mails that waited and have been sent long ago. Each plugin puts
its own part right before the site opens:

```rust
use yeollin_plugin::{yeollin_core::Erasure, JobContext, RestoreNote};

async fn erase_again(context: JobContext, erasures: Vec<Erasure>) -> anyhow::Result<()> {
    for gone in erasures {
        erase(&context, &gone.record_id).await?;
    }
    Ok(())
}

yeollin_plugin::yeollin_plugin! {
    name: "letters",
    after_restore: erase_again,
    stays_erased: RestoreNote::new(40, "deleted letters", "지운 편지"),
}
```

- It gets what the plugin has told `Erasure::remember` about every record that something happened to
  since the backup was made, in the order in which it happened.
- **Whatever waits to be sent has been sent since.** Mark it as stopped, so that nobody gets it twice.
- If people sign in to something of the plugin, end that. A new password may have ended it since.
- It may run twice if the server stops in between, so a record that is gone already is no error.
- If it fails, the site goes back to what it had before the restore.
- A plugin that is not in the application at the restore does its part when it is back.

Some records must not go back with the rest, such as who did what, or consent that someone has
withdrawn. `carries_over` brings them from the database that was there before:

```rust
use yeollin_plugin::{yeollin_core::Previous, CarryOver, JobContext};

async fn carry_over(context: JobContext, previous: Previous) -> anyhow::Result<()> {
    let newer = letters::Entity::find().filter(letters::Column::SentAt.gte(previous.since));
    for letter in newer.all(&previous.db).await? {
        add_unless_there(&context.db, letter).await?;
    }
    Ok(())
}

// In yeollin_plugin!:
carries_over: CarryOver::new(40, "sent letters", "보낸 편지", carry_over)
    .until_checked("Do not send letters again before you have checked.", "확인하기 전에는 편지를 다시 보내지 마세요."),
```

- **Only bring what must not be taken back.** People choose a backup because they want the rest as it
  was.
- It runs before `after_restore`, or after that of every plugin with `.after_erasing()`.
- It may run twice, so add nothing that is there already.
- If it fails, the restore goes on. The page names what is missing, with `until_checked` if there is a
  backup of it, or `if_gone` if there is not or if it is damaged. Whoever deletes that backup sees
  `unless_checked`. `of_another` is for the question before a restore, as
  records of another server cannot come over.
- `previous.is_from_here` is `false` if another server has made the backup.

`stays_erased`, `goes_back`, and `needs_key` are for the page that asks before a restore. A small first
number puts what is about visitors before the rest. `stays_erased` is part of a sentence, and the others
are one or two whole ones. If another server has made the backup, the page says that what `stays_erased`
names may come back, as only that server knows of it.

## API routes: how URLs are derived

Every plugin API lives under `/api/<base>`:

1. **`<base>` comes from the plugin declaration**: the `name`, or `api_base` when
   you set it. `/api` is always prepended and must not appear in `api_base`.
2. **The module path under `src/routes/`** is appended to that namespace.
3. **The macro's `path` argument** is appended last.

The frontend already derives its pages from the same `name`, so one declaration
gives `/<name>` for pages and `/api/<name>` for the API.

```rust
yeollin_plugin! { name: "media-library" }
// pages at /media-library, API under /api/media-library
```

Set `api_base` only when the URL namespace should differ from the name:

```rust
yeollin_plugin! { name: "reporting-suite", api_base: "reports" }  // -> /api/reports
```

Underscores become hyphens, because `-` is the URL convention: `media_library`
and `media-library` both produce `/api/media-library`.

### Placing handlers

Handlers in `src/routes/mod.rs` sit at the namespace root, which is usually what
you want. A file adds its own segment.

For a plugin whose base resolves to `/api/example-plugin`:

| Handler location | `path` | URL |
|---|---|---|
| `src/routes/mod.rs` | omitted | `/api/example-plugin` |
| `src/routes/mod.rs` | `/{id}` | `/api/example-plugin/{id}` |
| `src/routes/items.rs` | `/` | `/api/example-plugin/items` |
| `src/routes/items.rs` | `/{id}` | `/api/example-plugin/items/{id}` |

`example-memo-plugin` keeps all five CRUD handlers in `src/routes/mod.rs`, so
they land on `/api/example-memo-plugin` and `/api/example-memo-plugin/{id}`.

Do **not** nest a `src/routes/api/<name>/` directory. The namespace is already
prepended, so that would produce `/api/<base>/api/<name>/...`.

Because the URL comes from the declaration rather than the file tree, moving a
handler between files does not change its published endpoint.

### A handler

Request and response bodies derive `vespera::Schema` so they appear in the
generated OpenAPI document, alongside serde:

```rust
#[derive(Serialize, Schema)]
#[serde(rename_all = "camelCase")]
pub struct MemoResponse {
    pub id: i32,
    pub title: String,
    pub content: String,
    pub created_at: String,
    pub updated_at: String,
}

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
    // ...
}
```

The database connection arrives as an Axum `Extension`, installed by the runtime
when the application is configured with a database. `tags` groups the operation
in the OpenAPI document. The doc comment above the handler becomes its summary.

Do not block inside an async handler.

## Guarding routes by role

The auth middleware establishes *who* is calling. It does not decide what they
may do, so a protected route is reachable by every signed-in account until the
handler says otherwise. Ask for the role you need:

```rust
use yeollin_plugin::{Authorize, CurrentUser, PluginError};

/// Remove a memo. Administrators only.
#[vespera::route(delete, path = "/{id}", tags = ["memo"])]
pub async fn delete_memo(
    Extension(db): Extension<DatabaseConnection>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<i32>,
) -> Result<Json<DeleteResponse>, PluginError> {
    current.require_role("admin")?;
    // ...
}
```

Pick the guard by what the endpoint is for:

| Guard | For | Who passes |
|-------|-----|------------|
| `require_staff()` | The daily work: content, media, and what visitors send in | Administrators and standard administrators |
| `require_role("admin")` | Site settings, accounts, system, and plugins | Administrators |

`require_any_role(&["admin", "editor"])` accepts several, and `has_role` returns
a `bool` when you want to vary a response rather than refuse it.

Refusals are always a plain `403 FORBIDDEN`, whichever role was missing, so
probing endpoints cannot map out the role model. Matching is exact: `Admin` and
`admin` are different roles.

Audit administrative and destructive endpoints for one of these calls. Forgetting
one leaves the endpoint open to any authenticated user, which no test will catch
unless you write it. `GET /api/auth/users` in the `auth` plugin is a worked
example.

The admin shows standard administrators a 403 page in place of pages in the
`site`, `security`, and `system` menu groups and of every plugin's settings page.
That only spares them a page that cannot load. The endpoints behind it still need
their own check.

A role check is not a sandbox. Plugins are statically linked and run with full
process privileges, so this enforces *user* authorization, not isolation of
plugin code.

## Frontend pages

Pages live under `app/` in the plugin crate and follow the App Router
conventions. A directory becomes a route when it contains `page.tsx`.

```
app/
└── (memo)/
    ├── page.tsx
    └── route.meta.json
```

A plugin's frontend URL prefix comes from the `name` field in `yeollin_plugin!`,
not from the directory tree. Directories wrapped in parentheses are route groups:
they organise files and contribute no URL segment. So `example-memo-plugin`'s
`app/(memo)/page.tsx` serves `/example-memo-plugin`, and an
`app/(memo)/archive/page.tsx` would serve `/example-memo-plugin/archive`.

The macro resolves the directory as
`concat!(env!("CARGO_MANIFEST_DIR"), "/app")`. With the flat layout that is
`/app`, never `/../app`.

The tab of the browser is named after the `title` of `PageBody` and the site, in the
language of the admin. A page without `PageBody` has the name of its entry in the menu;
`usePageTitle` from `@/lib/page-title` gives it another one.

A page that reads the query string with `useSearchParams` has to sit inside
`<Suspense>`. vinext cannot render it ahead of time otherwise, and `yeollin build`
fails with the address of the page.

Pages are plain React. Use the components in `@/components` first, then
`@devup-ui/components`, and `@devup-ui/react` for the rest, so that every plugin looks and
works the same. The rules for screens, with the component for each, are in
[화면 패턴·컴포넌트](ko/ui-patterns.md) (Korean). `example-memo-plugin` calls its own API with `requestTo`, whose errors have
the status and the code of the server:

```ts
// ui/api.ts
const request = requestTo('/api/example-memo-plugin')

export const memosQuery = queryOptions({
  queryFn: async () => {
    const { memos } = await request<{ memos: Stored[] }>('')
    return memos.map(read)
  },
  queryKey: ['memos'],
})
```

Typography tokens are `display`, `h1` to `h3`, `bodyLg`, `body`, `bodySm`, and `caption`, with weight suffixes such as `body600`. Page titles use `h1`, card titles `h3`, form labels `body600`, and helper text `caption`.

Do not put a `next.config.*` file in a plugin's `app/`: that marks the directory
as a complete application rather than a set of pages to merge.

### Screens in `ui/`

What the pages are made of goes to `ui/` beside `app/`: components, words, and calls
to the API. Prebuild copies it to `src/plugins/<name>/` of the assembled app, so a page
imports it with the name of the plugin:

```tsx
// app/(memo)/page.tsx
import { Memos } from '@/plugins/example-memo-plugin/Memos'

export default function MemosPage() {
  return (
    <Suspense>
      <Memos />
    </Suspense>
  )
}
```

Nothing of a plugin belongs in `packages/app`, not even its name. An application is
put together from the plugins it lists, and one that is left out must not leave
buttons, words, or links behind. Do not import from the `ui/` of another plugin either.
What several plugins need goes to `packages/app/src/components` or
`packages/app/src/lib`.

### What other screens show of a plugin

Some files in `ui/` are for the screens of others. Each has an export with the name of
the file, whose type is in `@/lib/plugin-parts`. Prebuild collects them from the plugins
of the application, and those it does not find are left out.

| File | Type | For |
|------|------|-----|
| `account.tsx` | `PluginAccount` | What happens to the work of an administrator whose account is deleted, for the question before. |
| `activity.ts` | `PluginActivity` | Words of the activity log for the events and settings of the plugin, and the events that webhooks can send, with the words to choose them by. For content of its own, only what one of its `entries` is called: its events come from the core. |
| `consent.tsx` | `PluginConsent` | What people of the site are asked about a text such as the terms, for the screens of the plugin that has these texts. |
| `demo.ts` | `PluginDemo` | Answers in place of the server for the demo in the browser, with what it adds to the dashboard, the activity log, the trash, the personal data that goes one day, and the search. |
| `home.ts` | `PluginHome` | What the first page of the admin is called. The page itself is `app/home/page.tsx`. |
| `images.ts` | `ImageLibrary` | Where content gets its images from. The editor has no button for images without one. |
| `member.tsx` | `PluginMember` | What the plugin has of a member, at the end of the page about them, and what stays once the membership ends. |
| `menu.ts` | `PluginMenu` | What goes on as before when someone hides the plugin from the menu, and in `named` what has a name in every language, for the question before the default language changes. |

```ts
// ui/menu.ts
import type { PluginMenu } from '@/lib/plugin-parts'

export const menu: PluginMenu = {
  stays: { en: 'Webhooks are still sent.', ko: '등록한 웹훅은 계속 보냅니다.' },
}
```

If the links of the menu depend on what is in the database, such as one for every board,
`live` in the same file gives them in place of the page of the plugin. The menu asks
while it is on screen, and follows as soon as something changes the same query. A page
that several of these links lead to names its own with `useMenuPlace`.

```ts
live: liveLinks({
  ...boardsQuery,
  select: (boards) =>
    boards.map(({ names, slug }) => ({
      label: { en: names.en, ko: names.ko },
      path: `/boards?board=${slug}`,
    })),
}),
```

One plugin at most may bring the first page. Without one, `/` leads to the first entry
of the menu.

Build the application once without the plugin before you call it done, and look at the
screens that used to show something of it.

### `route.meta.json`

Menu placement and access rules are declared in a `route.meta.json` sidecar next
to `page.tsx`. There are no `route.ts` config files.

```json
{
  "label": "Forms",
  "labelKo": "폼",
  "group": "engagement",
  "order": 20
}
```

| Field | Type | Default | Meaning |
|-------|------|---------|---------|
| `label` | string | the last URL segment | Display name in the menu. |
| `labelKo` | string | `label` | Display name when the interface is in Korean. |
| `group` | `"boards"` \| `"content"` \| `"members"` \| `"engagement"` \| `"commerce"` \| `"site"` \| `"security"` \| `"system"` | none | Menu section. Entries without one are listed on their own. Standard users do not see `site`, `security`, and `system`; guard the API as well, since the menu is not an access rule. |
| `icon` | string | four squares | Icon in the menu, for an entry without a `group`: sections have icons of their own. A name from [Phosphor](https://phosphoricons.com), written like `Flag` or `FileText`. A build imports only the ones in use, and fails for a name that does not exist. |
| `order` | integer | `50` | Sort key. Lower sorts first. |
| `access` | `"authenticated"` \| `"public"` \| `"guest"` | `"authenticated"` | Who may reach the page. |
| `adminOnly` | boolean | `false` | For a page that only administrators use in a section that everyone sees. Standard users do not see the entry, and are refused on its page and the ones below it. Guard the API as well. |
| `menu` | boolean | `true`, or `false` for a dynamic route | Whether the page appears in navigation. |

The file is optional; omitting it takes every default.

Rules worth internalising:

- `access` is the only way to make a page reachable without a session. Putting a
  page inside `(public)` or `(guest)` grants nothing at all.
- `menu` affects navigation only, never authorization.
- `adminOnly` needs a menu entry for people who are signed in. Anywhere else it fails the
  build, as nobody would be refused.
- Unknown fields are rejected. A misspelled `acess` fails the build instead of
  silently leaving the route on its default.
- Duplicate route paths fail the build, and the diagnostic names the plugin that
  claimed the path first.
- So does a page at an address that is taken: `/health` and everything below `/api`
  and `/static` belong to the server, and `/account`, `/account/two-step`,
  `/settings/plugins`, `/setup`, and `/signin` are pages of the admin. A plugin has its
  pages below its name, so `health`, `api`, `static`, `account`, `setup`, and
  `signin` are no names for one with a page at its root.
- `menu: true` on a route with a dynamic segment fails the build.
- Every diagnostic is reported in one pass, sorted deterministically, so a build
  surfaces all broken sidecars at once.

`apps/example-app` has a working example at
`app/(public)/test/route.meta.json`:

```json
{
  "access": "public",
  "menu": false
}
```

## Database models

Three pieces work together: `vespertide.json` configures the generator,
`models/*.json` declare the tables, and `migrations/` holds the generated
migration files that run at startup.

### `vespertide.json`

```json
{
  "modelsDir": "models",
  "migrationsDir": "migrations",
  "tableNamingCase": "snake",
  "columnNamingCase": "snake",
  "modelFormat": "json",
  "migrationFormat": "json",
  "migrationFilenamePattern": "%04v_%m",
  "modelExportDir": "src/models",
  "seaorm": {
    "extraEnumDerives": ["vespera::Schema"],
    "extraModelDerives": [],
    "enumNamingCase": "camel"
  },
  "prefix": "memp_"
}
```

`modelExportDir` is where the generated sea-orm entities land, which is why
`src/models/memo.rs` exists but is not written by hand. `prefix` namespaces the
plugin's tables so two plugins can both own a table called `memos` without
colliding. `auth` uses the prefix `auth_`.

The presence of this file is also what makes `yeollin_plugin!` generate an
`on_init` that applies migrations.

### `models/memo.json`

```json
{
  "$schema": "https://raw.githubusercontent.com/dev-five-git/vespertide/refs/heads/main/schemas/model.schema.json",
  "name": "memos",
  "description": "Memo storage for example-memo-plugin",
  "columns": [
    { "name": "id", "type": "integer", "nullable": false,
      "primary_key": { "auto_increment": true } },
    { "name": "title", "type": "text", "nullable": false },
    { "name": "content", "type": "text", "nullable": false },
    { "name": "created_at", "type": "timestamptz", "nullable": false,
      "default": "NOW()", "index": true },
    { "name": "updated_at", "type": "timestamptz", "nullable": false,
      "default": "NOW()" }
  ]
}
```

Add a `constraints` array for uniqueness. `auth` uses it to keep usernames
and refresh-token hashes unique:

```json
"constraints": [
  { "type": "unique", "name": "uq_auth_users_username", "columns": ["username"] }
]
```

### `migrations/`

Migration files are numbered by the `migrationFilenamePattern`, so the memo
plugin's first one is `0001_initial.vespertide.json`. Each carries a `version`,
a `comment`, a `created_at`, and a list of `actions`:

```json
{
  "$schema": "https://raw.githubusercontent.com/dev-five-git/vespertide/refs/heads/main/schemas/migration.schema.json",
  "actions": [
    {
      "type": "create_table",
      "table": "memos",
      "columns": [ /* ... */ ],
      "constraints": []
    }
  ],
  "comment": "Initial",
  "created_at": "2026-01-23T18:53:44Z",
  "version": 1
}
```

The command of [vespertide](https://github.com/dev-five-git/vespertide) writes all of it from the
models, in the directory of the plugin:

```bash
cargo install vespertide-cli       # once
vespertide init                    # vespertide.json. Set its prefix, such as "memp_"
vespertide new memos               # models/memos.vespertide.json, to fill in the columns
vespertide revision -m "Initial"   # migrations/0001_initial.vespertide.json
vespertide export                  # src/models/memos.rs
```

A table also needs a name that no other plugin has, whatever the prefix. Otherwise the application does
not build: `Duplicate OpenAPI schema name 'NotesSchema'`.

Migrations are committed to the repository. `vespertide_migration!` applies them
during plugin initialisation, so a fresh SQLite file gets its schema on first
run.

Re-export the entity from `lib.rs` so migrations and downstream crates can reach
it:

```rust
pub use models::memo;
```

## TypeScript setup

Each plugin carries a `package.json` and a `tsconfig.json` purely for editor and
typecheck support. The plugin is not published as a Node package.

```json
{
  "extends": "../../packages/app/tsconfig.json",
  "compilerOptions": {
    "paths": {
      "@/plugins/example-memo-plugin/*": ["./ui/*"],
      "@/*": ["../../packages/app/src/*"]
    },
    "noEmit": true
  },
  "include": [
    "../../packages/app/vite-env.d.ts",
    "app/**/*.ts",
    "app/**/*.tsx",
    "ui/**/*.ts",
    "ui/**/*.tsx"
  ],
  "exclude": ["node_modules"]
}
```

Run `bun install` once from the repository root, then typecheck the plugin with:

```bash
cd plugins/example-memo-plugin
bun x tsc --noEmit
```

## Register the plugin in an application

```bash
cd apps/example-app
yeollin plugin add my-plugin
yeollin plugin doctor
```

Cargo resolves the dependency graph before proc macros run, so a plugin cannot be
discovered at compile time. The host application must declare it in two places,
and half a registration either fails to compile or silently omits the plugin's
routes and migrations. `plugin add` makes both edits and is a no-op when re-run;
`plugin doctor` reports a plugin declared on only one side and exits non-zero, so
it can gate CI. A plugin without a crate in `plugins/` is taken from the git repository that
`yeollin-app` comes from, see [Your own repository](your-own-repository.md).

Both edits are shown below, since you will read them in existing applications.

First, the dependency in `Cargo.toml`:

```toml
[dependencies]
yeollin-app = { path = "../../crates/app" }
example-plugin = { path = "../../plugins/example-plugin" }
example-memo-plugin = { path = "../../plugins/example-memo-plugin" }
auth = { path = "../../plugins/auth" }
```

Then add its module path to the `plugins` list in `yeollin_app!`. Note the
underscored form: the crate name `example-memo-plugin` is the module
`example_memo_plugin`.

```rust
let app = yeollin::yeollin_app! {
    plugins: [auth, example_plugin, example_memo_plugin],
    openapi: "openapi.json",
    title: "Example CMS API",
    version: "1.0.0",
    docs_url: "/docs",
    redoc_url: "/redoc",
}
.host("0.0.0.0")
.port(port)
.with_auth(auth_config)
.with_database_url("sqlite://./db.sqlite?mode=rwc")
.build();

app.run().await
```

`yeollin_app!` does three things per plugin: calls `register_plugin(metadata())`,
merges the plugin's Vespera routes into the application's OpenAPI document, and
registers the host application's own `app/` directory as a route source. Plugin
order in the list is the order they are registered.

Prefer `with_database_url` over `with_database`. It connects lazily, which keeps
metadata export free of side effects.

## The metadata export contract

`prebuild` learns what a binary contains by running it once with
`YEOLLIN_EXPORT=1`. There is a single export variable; the binary responds with
one `ExportEnvelope` JSON document containing its `schemaVersion`, `plugins`,
`menus`, and `routes`.

If you write your own `main.rs`, three rules apply:

1. Emit exactly one `ExportEnvelope` on **stdout** and nothing else.
2. Send all logs to **stderr**. `apps/example-app` does this with
   `tracing_subscriber::fmt::layer().with_writer(std::io::stderr)`.
3. Do no work before the export branch. `YeollinApp::run` handles the export
   first, before validating the JWT secret, before connecting to a database, and
   before running any `on_init`, so metadata export needs no deployment secrets.

## Creating a new plugin

```bash
yeollin init my-plugin
cd apps/example-app
yeollin plugin add my-plugin
bun install                       # from the repository root
```

`init` scaffolds the crate and `plugin add` registers it. The workspace `members`
list is globbed (`crates/*`, `plugins/*`, `apps/*`), so it needs no edit. Then
fill in the crate:

1. Edit `src/lib.rs` with your `yeollin_plugin!` metadata.
2. Add handlers under `src/routes/`, choosing the module path that gives the URL
   base you want, and a role check on anything administrative or destructive.
3. Add pages under `app/(your-group)/`, with a `route.meta.json` beside each
   `page.tsx` that needs a label, an order, or a non-default access rule.
4. Put components, words, and API calls into `ui/`, and say there what
   [other screens show of the plugin](#what-other-screens-show-of-a-plugin).
5. If you need tables, add `vespertide.json`, `models/*.json`, and the generated
   `migrations/`.
6. Declare any JavaScript your pages import in the plugin's `package.json`
   `dependencies`. Prebuild merges those into the assembled app;
   `devDependencies` stay local to the crate.

`plugins/example-plugin/` is a minimal reference and `plugins/example-memo-plugin/`
adds a database.

## Anti-patterns

- No `api/` subdirectory. `Cargo.toml` goes at the crate root.
- No `concat!(env!("CARGO_MANIFEST_DIR"), "/../app")`. Use `/app`.
- No `next.config.*` inside a plugin's `app/`.
- No `route.ts` config files. Use `route.meta.json`.
- No relying on `(public)` or `(guest)` directory names for access control.
- No hand-written `menus.json`. It is generated from `page.tsx` plus
  `route.meta.json`.
- No screen, word, or name of a plugin in `packages/app`, and no import from the
  `ui/` of another plugin.
- No blocking calls in async handlers.
- No hardcoded filesystem paths. Use `CARGO_MANIFEST_DIR`.

## Next

Before you deploy anything you built here, read
[Deployment and security](deployment-and-security.md).
