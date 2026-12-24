# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).
The project is pre-1.0, so breaking changes can appear in any release.

## [Unreleased]

### Upgrading

- **Set `YEOLLIN_TRUSTED_PROXIES` if the server runs behind nginx or a load balancer**, for example to `127.0.0.1`, and let the proxy send `X-Forwarded-For`. Without it the server takes everyone behind the proxy for one address, as it did before, and five wrong passwords lock an account for people everywhere. The server believes the header only from the proxies that are named. Plugins read the address with `Extension<ClientIp>`.
- **Webhooks send seven events and nothing else**: `content.published`, `content.unpublished`, `content.updated`, `content.deleted`, `forms.submitted`, `media.uploaded`, and `media.deleted`. Webhooks without a choice used to get every event; the upgrade **chooses all seven for them**. Names outside the list are removed from the others, where `content.translation_saved` and `content.old_slugs_changed` become `content.updated`. A webhook that has nothing left is turned off. Creating or changing one needs at least one of the seven. Events of other plugins are no longer sent.
- **Activity records are kept for years instead of 90 days**: 1 year for sign-ins and the use of personal data, and 3 years for changes of content, settings, and accounts. Both can be longer but not shorter. Sites with `retentionDays` get the new times with the upgrade, rounded up, so nothing is deleted earlier than before. `PUT /api/audit-log/settings` takes `accessYears` and `changeYears`, and `GET /api/audit-log` answers them instead of `retentionDays`. Plugins mark events about personal data with `Event::AUDIT_KIND`.

### Security

- **Webhooks no longer send internal data.** Endpoints without a choice of events also got changes of accounts and settings and records of who read a response, and messages about content had the sign-in name of administrators and drafts. Changes and deletions of content are now sent only for published entries. **Breaking** for receivers: messages have no `audit`, `payload.actor`, or `payload.media.uploadedBy`; `payload.content` has only `id`, `collection`, `title`, `slug`, `fields`, `publishedAt`, and `updatedAt`, and the first four when an entry is unpublished or deleted; `forms.submitted` has only `formName` and `number`. Saving a translation that visitors can see is sent as `content.updated` with its `locale`. If a webhook had no choice of events, consider what its receiver has stored.
- **A deleted media file can no longer be opened from a kept copy.** Files were served with permission to keep them for a year without asking again. Browsers and proxies now ask every time, which answers `304` for a file that is still there. Copies that were kept before the upgrade may stay for up to a year; clear the cache of a proxy or CDN in front of the server.
- **The public content API no longer tells who wrote an entry.** `/published` answered anyone with `author`, which is the sign-in name of an administrator. The answer now has only `title`, `slug`, `fields`, `publishedAt`, `updatedAt`, `locale`, and `translated`. **Breaking** for sites that read `id`, `collection`, `status`, `author`, `createdAt`, or `oldSlugs` from it.
- **Standard administrators can now read form responses.** Forms, media, pages, and content search used to refuse them although their menus were visible. Existing accounts with the `user` role get this access with the upgrade, and responses often hold personal data, so check those accounts first. Plugin settings, accounts, webhooks, redirects, and the audit log stay with administrators.
- Full-text search needs a signed-in administrator because its index includes drafts. User input is converted to bounded, quoted alphanumeric prefix terms instead of being passed through as raw FTS5 syntax.
- Webhook delivery signs the exact message with HMAC-SHA256, disables redirects, enforces a per-request timeout, and blocks private, loopback, link-local, unspecified, multicast, and IPv6 unique-local destinations by default. Validated DNS answers are pinned to prevent rebinding; private-network delivery requires an explicit per-endpoint opt-out.
- Authentication middleware no longer exempts any path ending in `.ico`. Only exact-match files such as `/favicon.ico` are exempt.
- Vite dev-server asset paths (`/@`, `/__vite_hmr`, `/node_modules/`, `/src/`, `/df/`) now skip authentication only while the dev proxy is active.
- Public and guest route matching is whole-path exact instead of prefix-based, and the server refuses to start unless `JWT_SECRET` is at least 32 bytes.
- Credentials moved out of the framework into the new `auth` plugin. Passwords are verified against Argon2 hashes instead of the previous plaintext comparison against an environment variable.
- Refresh tokens are now opaque random values stored only as SHA-256 hashes. They rotate on every use and can be revoked, so a stolen or replayed token stops working.
- Route access is declared in `route.meta.json` and defaults to `authenticated`. Directory names such as `(public)` no longer grant access, and invalid route metadata fails the build.

- Plugin API routes are mounted under `/api/<name>`, derived from the plugin name and overridable with `api_base`. Handler file location no longer determines the public URL. `/memo` moved to `/api/example-memo-plugin`, `/api/example/items` to `/api/example-plugin/items`, and the `auth-users` plugin was renamed to `auth` so that its routes stay at `/api/auth`.
- OpenAPI component schemas are namespaced by the plugin, so two plugins may each declare a type of the same name.

### Added

- A new inbox for responses, `/forms/submissions`: one form or all, by period and by text in the answers, with the whole response next to the list. It shows the text of a consent as people saw it, downloads files, deletes a response for good, and asks for the reason before it saves an Excel file. *New form responses* on the dashboard leads to those of today. Small buttons are 44 pixels high on mobile.
- Responses of forms have a number that counts from 1 in every form. Existing ones are numbered in the order they came, and the number of a deleted response stays unused.
- `GET /api/forms/submissions` lists the responses of one form or of all, by period and by text in the answers. A row has the first two answers; `GET /api/forms/submissions/{id}` answers the whole response and `DELETE` removes it for good. `POST /api/forms/submissions/export` answers every response that fits the conditions, once it has recorded why they are taken out. The activity log keeps who opened, exported, or deleted which responses by their number, without the answers and the search text.
- Forms ask for phone numbers, numbers, dates, several options (`multiselect`), and consent. A consent field has the full text that people agree to, and the response keeps it as it was shown. **Checkbox fields can no longer be added**; forms that have one keep it.
- Forms take files: the formats of the media library, up to 10 MB each and 20 MB in one response, one to three per field. `POST /api/forms/submit-files` takes them. Only signed-in administrators can download them, at `GET /api/forms/files/{id}`, and the activity log keeps who did. They have no public address, are not part of the media library, and are deleted with their response. A form takes up to 500 MB of files in an hour. **A reverse proxy has to let requests of 21 MB through.**
- The success message of a form can be written in every language of the site. `GET /api/forms/public` and `POST /api/forms/submit` take the `locale`.
- Lists of forms tell how many responses each one has (`submissionCount`). A form name that is taken answers with the code `FORM_NAME_IN_USE`.
- The media settings have a screen of their own, `/media/settings`: the largest image, the largest document, and whether images need an alternative text. A number that the server would refuse is told below its field, and leaving asks before changes are lost. Settings pages of plugins now show *Plugins* as the current menu.
- The media settings can make the alternative text of images optional with `altTextRequired`. It is required by default, as accessibility rules ask for it. If it is optional, the editor warns about an empty one, and saving, publishing, and completing a translation go on. `GET /api/media/rules` tells the settings to standard administrators.
- Putting an image into content of the default language starts with the alternative text that the media library has for it. Other languages start without one, as it is in the default language.
- A new media library: files show in a grid, several can be uploaded at once or dropped on the page, with the progress of each and a way to cancel, and one that is refused says why. The details of a file show its size, where it is used, its reference, and its alternative text. Deleting names the content that loses the file.
- The media library takes documents: PDF, HWP, HWPX, DOCX, XLSX, and PPTX. They are told by their content like images, and Office documents with macros are refused. Documents have a limit of their own, `maxDocumentMegabytes`: 20 MB, or up to 50 MB in the settings. **A reverse proxy has to let requests of that size through.** `GET /api/media` takes `kind=image` or `kind=document` and answers `totalBytes`. Files are served with their name, and documents other than PDF are saved instead of shown.
- Images of the media library have an alternative text, `altText`, that `PATCH /api/media/{id}` changes. Content keeps a text of its own.
- `GET /api/media/{id}/uses` lists the content that refers to a file in any language. Replacing the main image of an entry now also removes the old one from its translations.
- A new editor for content: every language in a tab of its own, with a mark for a changed original or image and a check that makes a translation public, the main image with a description per language, old addresses, and publishing with the reasons below the fields if something is missing. A published entry that gets another address asks whether to remember the old one.
- Entries answer `sourceRevision`, and `oldSlugs` tells until when each one was used. `GET /api/media/{id}` answers the name and size of one file.
- An editor for formatted text: headings, bold, italic, underline, lists, quotes, links, images of the media library with a description, and tables. Pasting from a document keeps these formats and merged cells, drops fonts, colors, and sizes, and tells how many images were left out. Every screen with a formatted text can use it.
- The media list can be searched by file name.
- Collections have a new list: search, filters by status and unfinished language, sorting, an Excel file, and publishing, unpublishing, or deleting several entries at once. The conditions stay in the address, so they are still there after editing an entry.
- Going back in the browser asks before unsaved changes are lost, as links did already.
- Content lists can be searched by title and slug (`search`), sorted (`sort`, `order`), and narrowed to entries that are not complete in a language (`incomplete`). The conditions apply to the whole collection, and `total` counts what is left. **Breaking** for plugins that call `ContentRepository::list`, which now takes a `ContentQuery`.
- Two people can no longer overwrite each other's edits without noticing. Entries and translations carry revisions, and saving with the ones that were on screen answers `409` with the code `EDIT_CONFLICT` and who changed what and when. Each language is compared on its own, and so are the slug and the image, which every language shares. An entry that is gone answers `410` with the code `DELETED`, `deletedBy`, and `deletedAt` instead of `404`; entries deleted before the upgrade still answer `404`.
- `/api/auth/names/{username}` tells signed-in administrators of either role the name behind a username, for messages that say who did something.
- The content editor tells who changed or deleted an entry first, shows both versions next to each other, and keeps what the person wrote. It saves only what they changed, and asks before unsaved changes are lost.
- Content can be written in several languages. A translation is public once someone declares it complete, and is marked as outdated when the default language changes afterwards. The public endpoint takes a `locale` and says in `translated` whether the default language had to stand in. The languages are part of the `site` settings, where the default one can no longer change once there is content; the pages to manage them and to write translations follow.
- Content entries tell who changed them last, and when and by whom they were first published.
- Content entries can remember the slugs they had. The public endpoint answers an old slug with `410`, the code `MOVED`, and the current slug in `movedTo`, so a customer site can redirect its visitors. Until now a new slug turned every existing link into a `404`.
- The `dashboard` plugin turns the first page into a dashboard. Plugins offer numbers and charts through `widgets` in `yeollin_plugin!`, and every widget loads by itself. The built-in ones are new form responses, draft pages, media storage, and a form response trend.
- Administrators choose which widgets show, their order, and shortcuts to admin pages or outside tools at `/dashboard/settings`. Standard administrators do not see shortcuts to pages that would refuse them. Leaving the page with unsaved changes asks first.
- Every chart has a details page with 7, 30, or 90 days or a period of up to three years, a comparison with the period before, a table, and an Excel file. Weeks count back from the last day. A bar that covers fewer days than the others has an outline, and the chart says how many.
- The audit log records who changed the settings of a plugin.
- `yeollin build` fails when vinext leaves a page out, instead of shipping an address that answers `404`.
- First-run setup at `/setup`. While no account exists, the server prints a one-time key (or takes `YEOLLIN_SETUP_KEY`), and the page uses it to create the administrator and name the site. The environment variables for unattended installs keep working and leave setup closed.
- The `site` plugin stores the site name, default content language, and time zone. `/api/site/public` serves them without a session, and the header and sign-in page show the name.
- Error pages for an unknown address, a page the person may not open, and a page that failed. Standard administrators who open the address of a page for administrators, including plugin settings, get the second one.
- Signing out in one tab ends the others at once. They used to stay open and could send requests for whoever signed in next.
- The admin signs people out after 30 minutes without use. It warns them a minute before, and they return to the same page after signing in again. While the admin is in use the session is renewed; it used to end after an hour whatever the person was doing.
- The audit log records accounts that are created or deleted, role changes, password resets, and people turning off their own two-step verification.
- `<app> auth recover-admin` lets a locked-out administrator back in from the server. It prints a temporary password that lasts seven days, and sign-in then asks for a new one.
- Plugins can register server commands with `commands` in `yeollin_plugin!`. The application binary now treats its arguments as a command and lists the commands with `--help`.
- Resetting someone's two-step verification and recovering an administrator are recorded in the audit log.
- Two-step verification with an authenticator app (TOTP). People turn it on at `/account/two-step`, sign-in then asks for a code, and ten single-use recovery codes cover a lost phone. An administrator can reset it for someone else from the **Users** page.
- `POST /api/auth/login` accepts `otpCode` or `recoveryCode`. Accounts without two-step verification sign in as before.
- The **My account** page at `/account` shows the signed-in account, changes its password, and picks the interface language. `PATCH /api/auth/me` saves the language on the account, so it follows the person to other devices.
- Accounts have an optional name and email, and `/api/auth/me` returns the name. It now reads the account instead of repeating the token, so a role change shows at once and a deleted account is refused.
- The `redirects` plugin adds administrator-managed, exact permanent redirects for legacy page paths. Redirect resolution is deliberately outside authentication and static fallback, cannot claim API or framework asset paths, supports canonical internal targets and HTTPS targets, and audit-records every rule change without adding a redirect to public API authorization.
- The `forms` plugin adds an administrator form builder and submission inbox with a deliberately small typed field vocabulary. Enabled forms expose exact public definition and submission endpoints; the server revalidates every value, applies a per-form hourly cap, snapshots definitions with submissions, and emits a value-free `forms.submitted` outbox event so personal data cannot enter audit history or generic webhooks.
- The `search` plugin adds an administrator search page and paginated `/api/search` endpoint backed by SQLite FTS5. Content titles receive higher relevance weight than recursively flattened scalar fields, with exact collection and publication-status filters.
- Search startup backfills existing content and rebuilds its external-content FTS5 index. An Inline subscriber applies create, update, publish, unpublish, and delete projections in the content transaction, so index failures roll back the source write rather than creating drift.
- The `webhooks` plugin adds administrator endpoint CRUD, write-only signing secrets, a choice of events, per-endpoint delivery history, five-attempt dead letters, and explicit manual retries. Successful endpoints are not resent when another endpoint fails.
- Compile-time typed content collections through `yeollin_content_collection!` and the `collections` plugin declaration. Collection field types drive concrete handlers, validation, exported schemas, and generated editor pages while the framework owns IDs, collection-scoped slugs, author, and timestamps.
- A shared draft/published content repository with paginated administrator CRUD, transactional `content.created` / `updated` / `published` / `unpublished` / `deleted` audit events, and an exact public-by-slug endpoint that exposes only published entries. The reference `content` plugin ships a typed `pages` collection with media-reference validation.
- The `media` plugin provides an administrator media library, typed multipart image uploads, paginated metadata, deletion, and a public serving route. JPEG, PNG, GIF, and WebP are verified from their signatures; upload size has a 10 MiB hard ceiling and a typed 1–10 MiB setting.
- Writable runtime object storage through `YeollinAppBuilder::with_storage_dir` and the `RuntimeStorage` plugin extension. Objects use namespace/shard/opaque-key paths outside the embedded frontend, and required storage is initialized only after metadata export exits.
- Plugins can declare exact `public_api_routes` and a multipart `request_body_limit` in `yeollin_plugin!`. Public API declarations reject roots, dynamic segments, queries, traversal, and trailing slashes so path-based authentication stays exact.
- The `audit-log` plugin provides an administrator-only, paginated event history with exact-name filtering and a typed retention setting. It reads audit-marked rows from the transactional event outbox instead of maintaining duplicate storage.
- Events can opt into audit history with `Event::AUDIT`. The default is `false`; memo create, update, and delete events opt in. Retention removes only processed audit rows so pending Deferred delivery remains recoverable.
- Typed event hooks: plugin authors implement `Event` for serializable payloads, emit through an `EventTransaction`, and register exact-name Inline or Deferred subscribers in plugin metadata.
- A transactional `events` outbox persists events with the action, aborts the action when an Inline subscriber fails, and delivers Deferred subscribers after commit through a notify-driven drainer with polling recovery.
- Typed plugin settings: `settings: MySettings` registers a `Serialize + Deserialize + Schema + Default` contract, persists one validated JSON row per plugin, generates administrator-only GET/PUT endpoints, and exposes a `SettingsStore` Axum extension for typed reads.
- Settings pages are generated from the Vespera schema during prebuild. A plugin can replace its generated form with `app/settings/page.tsx`, and the shell settings page now links only to real plugin configuration surfaces.
- Account management in the `auth` plugin: `POST /api/auth/users` creates, `PATCH /api/auth/users/{id}` changes a role, `DELETE /api/auth/users/{id}` removes an account and its sessions, `POST /api/auth/password` changes your own, and `POST /api/auth/users/{id}/password` lets an administrator reset another. Every one is administrator-only except changing your own password, which requires the current one.
- A **Users** page at `/auth`, the plugin's first frontend. Roles are `admin` and `user`; an unrecognised role is refused rather than stored, since role matching is exact and a typo would grant nothing.
- Lockout guards: the only administrator cannot be demoted or deleted, and no account can delete the one it is signed in as. Recovering from either would mean editing the database by hand.
- `yeollin plugin add` registers a plugin with an application, editing both its `Cargo.toml` dependency and the `yeollin_app!` list. `yeollin plugin doctor` reports plugins that are declared on only one side. The workspace `members` list is globbed, so creating a plugin no longer requires editing it.
- `Authorize` on `CurrentUser` (`require_role`, `require_any_role`, `has_role`) for guarding routes that authentication alone does not protect. `GET /api/auth/users` uses it.
- `auth` plugin: users and sessions tables, `/api/auth/login`, `/api/auth/refresh`, `/api/auth/logout`, `/api/auth/me`, and first-administrator bootstrap from `YEOLLIN_ADMIN_USERNAME` / `YEOLLIN_ADMIN_PASSWORD`.

### Changed

- **The body of a page is formatted text now.** The API, also the public one, answers `fields.body` as `{"html": "<p>…</p>"}` instead of a string. **Breaking** for sites that show the string: put the HTML on the page, and resolve `media:` references in `<img src>` with the media endpoint. The HTML only has the formats of the editor and links to `https`, `http`, `mailto`, `tel`, or a path, so it needs no filter of its own. Bodies from before keep every character and line break, and a plain string is still accepted when saving. A body of empty paragraphs counts as empty and cannot be published. Collections of plugins can use the same type, `RichText`.
- Drafts of a page may lack a title and a body. Publishing needs both, and an alternative text for the image. **A published page that has an image without one can only be saved after `heroAlt` is filled in.**
- The first page of the admin belongs to the `dashboard` plugin. Applications get it with `yeollin plugin add dashboard`, and should delete their own `app/(dashboard)/page.tsx`, which would replace it. The example application lost that page and `/api/dashboard/stats`, which always answered zeros.
- `/content/pages?status=draft` opens the list with that filter.
- The admin shell follows the Figma design: a full-width header, a sidebar with sections, a scrolling top menu from 640 to 1023 pixels, and a drawer below 640. The interface language switches between Korean and English, and signing out revokes the session on the server.
- `route.meta.json` accepts `group` and `labelKo`, and content collections accept `label_ko`. A plugin root with `"menu": false` hands its place in the menu to its child pages.
- The sign-in page follows the Figma design in Korean, with separate messages for wrong credentials, a locked account, and an expired session. A visitor who is sent to sign in returns to the page they asked for: the redirect carries `next`, plus `reason=expired` when a session cookie is still present. `next` is honoured only for pages on the same origin.
- Responsive breakpoints are now 640 and 1024 pixels, so the sidebar becomes the top menu below 1024 instead of 768.
- The admin theme now follows the Figma design tokens: 32 light and dark colors, including the shared shadow, and 13 text styles. Pretendard ships with the app instead of relying on an installed font. **Breaking for plugins:** `$backgroundSecondary` is now `$background`, and the old `$background` is `$containerBackground`; `$textSecondary` and `$textTertiary` are `$caption`; `$primaryHover` is `$primaryDark`; and the `heading`, `subheading`, and `label` text styles are `h1`, `h3`, and `caption`.
- Dependencies moved to their latest releases, including vinext 1.4, devup-ui 1.1, Vespera 0.10, and jsonwebtoken 12. Vespera now writes `openapi.json` next to the crate that declares it (`apps/<app>/openapi.json`) instead of the workspace root.
- A handler declared with `path = "/"` is served without a trailing slash, so `/api/example-plugin/items/` is now `/api/example-plugin/items`.
- Deferred outbox failures now retry with exponential backoff capped at five minutes instead of a fixed polling delay.
- Passwords must be at least 12 **characters** — counted as characters, not bytes, so a short multi-byte password cannot pass. This applies to the bootstrap administrator too, so a deployment whose `YEOLLIN_ADMIN_PASSWORD` is shorter now fails at startup with the reason rather than seeding a weak account.
- Changing or resetting a password ends every session for that account. A refresh token minted before the change stops working, which is what makes a password change useful for containing a compromise.
- Access tokens stop working as soon as their session ends, and role changes apply to open sessions at once. Tokens issued before this release carry no session, so everyone signs in again after the upgrade.
- `POST /api/auth/password` now answers with a new token pair, so the device that changed the password stays signed in, and refuses with `429` for five minutes after five wrong current passwords.

### Fixed

- An error message closes when someone goes to another screen instead of following them there.
- Paragraphs, headings, and lists in the editor for formatted text have space between them, as they were meant to.
- The page editor follows the design more closely: spacing, the delete button, the marks on the language tabs, and on mobile one row of tools that scrolls sideways instead of three.
- On mobile, messages appear 16 pixels above the buttons at the bottom of the page editor instead of over them.
- The list of pages and the dashboard show a page as it was just saved, published, or deleted. They could show the old title and state for up to a minute.
- The help below the address of a page says that every language uses it only if the site has more than one language.
- Pages in the online demo have two languages, a changed original, an old address, images, and formatted text, so every state of the editor can be tried.
- The default language field has a red border when its change is refused, like every other field.
- `auth recover-admin` no longer fails with "database is locked" when the server writes at the same moment. Saving in the admin could fail the same way. Both now wait for their turn.
- Standard administrators no longer see the menu of administrators for a moment after signing in.
- A redirect can no longer take over a page of the admin. A rule for `/signin` locked everyone out, because it ran before the sign-in page. Such rules are refused now, and existing ones no longer apply.
- Placeholder text in every form field now uses the caption color, which reaches 4.5:1 contrast. It was 2.5:1.
- The example application now embeds and serves its exported frontend. The build produced the pages, but the binary never registered them, so every page answered 404 without a separate dev server.
- The authenticated application shell now changes its sidebar into a horizontally scrollable top navigation on narrow screens, keeping plugin pages usable without horizontal page overflow.
- Plugin `dependencies` from `package.json` are merged into the generated frontend. Previously only the host application's were, so a plugin's JavaScript dependency was never installed and its pages resolved against whatever the workspace happened to hoist. Conflicting requirements now fail the build instead of resolving silently; `devDependencies` stay local to each crate.
- `api_base` on `yeollin_plugin!` for plugins whose URL namespace should differ from their name. It must not contain `api`, which is always prepended.
- `route-manifest.json` generated at prebuild alongside `menus.json` and `plugins.json`.

### Changed

- The frontend template migrated from Next.js to vinext.
- Updated `argon2` to 0.6.
- `SuperadminConfig` and `AuthConfig::superadmin` were removed. Applications register the `auth` plugin instead.
- Metadata export replaced `YEOLLIN_EXPORT_MENUS` / `YEOLLIN_EXPORT_PLUGINS` with a single `YEOLLIN_EXPORT` envelope on stdout. Application logs must go to stderr.
- `YeollinAppBuilder::with_database_url` connects lazily so metadata exports no longer create a database.
