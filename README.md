# Yeollin CMS

Yeollin CMS is a Tauri-inspired, plugin-based CMS *framework* rather than a finished CMS product. A plugin is a single Rust crate that bundles its Axum/Vespera API routes, a vinext (Vite + RSC, Next-compatible) frontend under `app/`, and optionally sea-orm models with vespertide JSON migrations. The `yeollin-cli` binary assembles the registered plugins into one application: it extracts the frontend template, merges each plugin's pages, statically exports the result, and embeds it into the release binary via `include_dir!`, so a deployment is a single executable that serves both the API and the UI.

Try the serverless [interactive demo](https://dev-five-git.github.io/yeollin-cms/). It includes the example app's plugins and keeps all mock data inside the browser tab.

## Status

> **Status: v0.1.** Until 1.0.0, any version can change how things work. Read *Upgrading* in the
> [changelog](CHANGELOG.md) before you update.
>
> 1.0.0 전에는 버전마다 쓰는 방법이 바뀔 수 있습니다. 올리기 전에 [변경 기록](docs/ko/changelog.md)의 '올릴 때 할 일'을 읽으세요.

## Prerequisites

| Tool | Notes |
|------|-------|
| Rust (stable) | The workspace targets `edition = "2021"`. `cargo clippy` is used in CI, so install the `clippy` component. |
| Bun | Node workspace manager and script runner (`bun install`, `bun run lint`). |
| Node | Required by oxlint, which loads `oxlint.config.ts` through Node rather than Bun. |

## Repository map

| Path | Contents |
|------|----------|
| `crates/` | The Rust workspace crates: `core` (shared types), `auth` (JWT, Argon2, middleware), `plugin` (`PluginMetadata`, `FrontendAssets`), `plugin-macros` (`yeollin_plugin!`, `yeollin_app!`), `app` (`YeollinAppBuilder` runtime), `cli` (`init`, `prebuild`, `dev`, `build`). |
| `packages/` | The Node workspace. `packages/app` is the vinext frontend template that gets extracted into `.yeollin/app/` at prebuild time. It is a template, not the running app. |
| `plugins/` | Plugin crates. `auth` owns accounts and sessions; `audit-log` reads explicitly marked outbox events; `forms` owns validated public forms and a private submission inbox; `redirects` owns exact permanent legacy URL redirects; `media` owns runtime image uploads; `content` demonstrates compile-time typed draft/publish collections; `boards` makes boards such as notices, with approval if a board asks for it; `faq` has frequent questions by category; `banners` shows images with links by position and period; `popups` shows notices by period; `policies` keeps every version of the terms and policies; `members` lets people join and sign in to your site; `inquiries` takes questions of visitors and answers them by mail; `mail` connects a mail server and keeps what was sent; `search` finds content in every language of the site; `dashboard` arranges the widgets of the other plugins on the first page; `site` owns the site name, content language, and time zone; `trash` shows deleted pages and files and restores them; `disposal` shows when personal data is erased and lets administrators choose for how long it stays; `backup` copies the database and the files every night and goes back to such a copy; `webhooks` delivers signed events with retry and dead-letter history; `example-plugin` is a minimal library plugin; `example-memo-plugin` demonstrates database CRUD, typed settings, and audited events. |
| `apps/` | Standalone application crates. `apps/example-app` wires the example plugins together with `yeollin_app!` and is the entry point used for local development. |

`.yeollin/` is generated during prebuild and is gitignored. Never edit it by hand.

## Quick start

```bash
bun install
cd apps/example-app
cargo run -p yeollin-cli -- dev
```

`dev` serves everything on a single port (3001). The Axum router handles the API
routes and proxies everything else to an internal vinext dev server on port
3000, including the Vite HMR WebSocket at `/__vite_hmr`.

### Environment variables

| Variable | Purpose |
|----------|---------|
| `PORT` | API server port. `apps/example-app` defaults to 3001. |
| `JWT_SECRET` | Signing secret for auth tokens. The server refuses to start unless it is at least 32 bytes. |
| `YEOLLIN_ADMIN_USERNAME` / `YEOLLIN_ADMIN_PASSWORD` | Read once by the `auth` plugin to create the first administrator while the users table is empty. The password must be at least 10 characters and not easy to guess, is stored as an Argon2 hash, and is never compared in plaintext. |
| `YEOLLIN_SETUP_KEY` | Key that `/setup` asks for while no administrator exists. A one-time key is generated and logged when unset. |
| `YEOLLIN_TRUSTED_PROXIES` | Addresses or ranges of the reverse proxies in front of the server, such as `127.0.0.1` or `10.0.0.0/8`, with commas between them. Needed to tell visitors apart behind a proxy. See [deployment](docs/deployment-and-security.md#run-behind-tls). |
| `YEOLLIN_DEV_PROXY` | Enables the dev proxy to the vinext port. |
| `YEOLLIN_STORAGE_DIR` | Writable runtime-object root. `apps/example-app` defaults to `./storage`; mount and back it up when using `media`. |
| `YEOLLIN_BACKUP_DIR` | Folder for the backups, best on another disk. `backups/` below the storage root when unset. See [backups](docs/backup.md). |
| `YEOLLIN_EXPORT` | Makes the binary print one metadata JSON document on stdout and exit, which is how prebuild discovers its plugins, menus, and routes. |

## Build

```bash
cd apps/example-app
cargo run -p yeollin-cli -- build
```

The build runs in four stages:

1. `cargo build` produces a binary that can export plugin and menu metadata.
2. `yeollin prebuild` extracts the `packages/app` template into `.yeollin/app/`, copies each plugin's `app/` pages and the `ui/` they are made of, and writes `menus.json` and `plugins.json`.
3. `vinext build` statically exports to `.yeollin/app/dist/client/`, and the CLI copies the client output to `.yeollin/app/out/`.
4. `cargo build --release` produces the final binary, embedding the static files via `include_dir!`.

Pass `--locked` to install exactly the packages of `yeollin.lock`, for a deployment that
can be repeated. Pass `--skip-backend` to stop after the frontend export, which is what CI does on
pull requests.

## Local checks

These are exactly the commands CI runs, in order. Run them from the repository
root unless noted.

```bash
bun install --frozen-lockfile

cargo clippy --workspace --all-targets --all-features -- -D warnings

cargo test --workspace

bun run lint

for pkg in packages/app apps/example-app plugins/*/; do
  [ -f "$pkg/tsconfig.json" ] || continue
  (cd "$pkg" && bun x tsc --noEmit)
done
```

```bash
# from apps/example-app
cargo run -p yeollin-cli -- build --skip-backend
```

CI additionally builds the release binary with
`cargo build --release -p example-app`, but only on `main`.

## Further reading

- [시작하기 (Korean)](docs/ko/getting-started.md)
- [플러그인 목록과 안내 (Korean)](docs/ko/plugins.md)
- [공개 API (Korean)](docs/ko/api.md)
- [화면 패턴·컴포넌트 (Korean)](docs/ko/ui-patterns.md)
- [플러그인 만들기 (Korean)](docs/ko/plugin-authoring.md)
- [배포와 운영 (Korean)](docs/ko/deployment-and-security.md)
- [운영자 매뉴얼 (Korean)](docs/ko/admin-guide.md)
- [보안·개인정보·접근성 기준 대응표 (Korean)](docs/ko/standards.md)
- [변경 기록 (Korean)](docs/ko/changelog.md)
- [Architecture overview](docs/architecture.md)
- [Plugin authoring](docs/plugin-authoring.md)
- [Your own repository](docs/your-own-repository.md)
- [Boards on your site](docs/boards.md)
- [Frequent questions on your site](docs/faq.md)
- [Who is behind your site](docs/site.md)
- [Policies on your site](docs/policies.md)
- [Banners on your site](docs/banners.md)
- [Popups on your site](docs/popups.md)
- [Forms plugin](docs/forms.md)
- [Inquiries](docs/inquiries.md)
- [Mails](docs/mail.md)
- [Erasing personal data](docs/disposal.md)
- [Backups](docs/backup.md)
- [Redirects plugin](docs/redirects.md)
- [Contributing guide](CONTRIBUTING.md)
- [Security policy](SECURITY.md)
- [Changelog](CHANGELOG.md)

## License

MIT. See [LICENSE](LICENSE).
