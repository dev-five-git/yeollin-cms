# YEOLLIN CMS - PROJECT KNOWLEDGE BASE

## OVERVIEW

Tauri-inspired CMS framework: Rust/Axum backend + vinext/Vite frontend. Plugins bundle API routes + frontend UI in single crates.

## STRUCTURE

```
yeollin-cms/
├── crates/           # Rust workspace (core, plugin, app, cli)
├── packages/         # Node workspace (app = vinext frontend template)
├── plugins/          # Plugin crates (example-plugin)
├── apps/             # Standalone app crates (example-app)
└── .yeollin/         # Generated at prebuild (gitignored)
```

## APP/PLUGIN STRUCTURE (NEW)

Both apps and plugins now use the same flat structure with Cargo.toml at root:

```
my-plugin/            # or my-app/
├── Cargo.toml        # Rust crate manifest at root
├── src/              # Rust source code
│   ├── lib.rs        # Plugin: yeollin_plugin! macro
│   └── main.rs       # App: entry point
├── app/              # Frontend (vinext App Router pages)
│   └── (group)/      # Route group
├── ui/               # Components, words, API calls of the pages
├── package.json      # Node deps for TypeScript DX
└── tsconfig.json     # TypeScript config
```

## WHERE TO LOOK

| Task | Location | Notes |
|------|----------|-------|
| Plugin interface | `crates/plugin/src/metadata.rs` | PluginMetadata struct, builder pattern |
| App builder | `crates/app/src/app.rs` | YeollinAppBuilder, plugin registration |
| CLI commands | `crates/cli/src/commands/` | dev, build, prebuild, init |
| Frontend template | `packages/app/` | Extracted to `.yeollin/app/` at prebuild |
| Plugin example | `plugins/example-plugin/` | Library plugin (lib.rs only) |
| Standalone app | `apps/example-app/` | Complete CMS with main.rs |

## TECH STACK

| Layer | Stack |
|-------|-------|
| Backend | Rust, Axum 0.8, Vespera (OpenAPI), sea-orm |
| Frontend | vinext, Vite 8, React 19, @devup-ui/react, @devup-api/fetch |
| Build | Cargo workspace, bun workspaces |
| Dev | yeollin-cli (prebuild, dev, build) |

## KEY PATTERNS

### Plugin Registration
```rust
// plugins/my-plugin/src/lib.rs
yeollin_plugin::yeollin_plugin! {
    name: "my-plugin",
    author: "...",
    description: "...",
}
```

### Transactional Events
- Implement `Event` with a stable `NAME`, then write and emit through one `EventTransaction`
- Inline subscribers share that transaction; failure aborts it, and nested emission is refused
- Deferred subscribers run from the `events` outbox after commit; delivery is at-least-once
- Inline is database-only. Network and filesystem work is always Deferred
- Audit history is explicit: set `Event::AUDIT = true`; the default is false
- Audit retention deletes only processed marked rows, never pending outbox delivery

### Dev Mode (Single Port)
- Port 3001: Rust API + dev proxy
- Port 3000: Internal vinext dev server (proxied)
- WebSocket proxy for Vite HMR at `/__vite_hmr`

### Build Flow
1. `cargo build` → binary that answers `YEOLLIN_EXPORT=1`
2. `yeollin prebuild` → extract template, copy `app/` and `ui/` of the plugins, generate menus.json / plugins.json / plugin-parts/; fails if a route has no page
3. `bun run --bun build` → vinext emits `.yeollin/app/dist/client/`
4. CLI copies the static client output to `.yeollin/app/out/`
5. `cargo build --release` → embeds static files via include_dir!

## CONVENTIONS

- **Design tokens**: colors and typography in `packages/app/devup.json` mirror the Figma file. Typography: `display`, `h1`-`h3`, `bodyLg`, `body`, `bodySm`, `caption`, `code`, plus weight suffixes such as `body600`
- **Plugin frontend**: pages in `plugins/<name>/app/` with `(group)/` route groups; what they are made of in
  `plugins/<name>/ui/`, imported as `@/plugins/<name>/...`
- **What other screens show of a plugin**: `ui/account.tsx`, `activity.ts`, `consent.tsx`, `demo.ts`, `home.ts`, `images.ts`, `member.tsx`, `menu.ts`
  (types in `packages/app/src/lib/plugin-parts.ts`). Prebuild collects them into `src/plugin-parts/`
- **Route metadata**: `route.meta.json` next to `page.tsx`. `access` is `authenticated`
  (default) / `public` / `guest`. Directory names grant nothing
- **Plugin API namespace**: `/api/<name>`, overridable with `api_base`. Handler file
  location does not affect the URL; `src/routes/mod.rs` sits at the namespace root
- **URLs use hyphens**: underscores in path segments are converted to `-`
- **Routes**: Vespera macros `#[vespera::route(get, path = "...", tags = ["..."])]`
- **State**: Extension layer for SharedMenus, SharedPlugins
- **Events**: `EventBus` extension; action work and `emit` use the same `EventTransaction`
- **Audit**: event payloads are admin-visible only when their type opts in with `AUDIT = true`
- **Logs go to stderr**: stdout is reserved for the `YEOLLIN_EXPORT` envelope
- **Authorization is opt-in per handler**: the middleware authenticates, it does not
  authorize. Guard admin/destructive routes with `current.require_role("admin")?`
  (`Authorize` on `CurrentUser`). Refusals are always a bare 403; matching is exact
- **Plugin registration**: `yeollin plugin add <name>` from the app dir. Never hand-edit
  the two sites; `yeollin plugin doctor` verifies them. `members` is globbed

## ANTI-PATTERNS

- **NO** color or typography token that is missing from `devup.json`; an unknown token renders nothing
- **NO** screen, word, or name of a plugin in `packages/app/`, and **NO** import from the `ui/` of another plugin. An app
  without the plugin must not show a trace of it; assemble one without it to check
- **NO** fetch() in SSG pages (use file reads for build-time data)
- **NO** direct edits to `.yeollin/` (regenerated at prebuild)
- **NO** symlinks in dev mode (use proxy or copy mode)
- **NO** deriving access from `(public)` / `(guest)` directory names — declare it in `route.meta.json`
- **NO** backend routes outside `/api`, and **NO** `api` inside `api_base`
- **NO** prefix matching for public/guest routes — matching is whole-path exact
- **NO** work before the export branch in `YeollinApp::run` (no DB, no secrets)

## COMMANDS

```bash
# Plugins (from app dir)
yeollin init my-plugin              # scaffold plugins/my-plugin
yeollin plugin add my-plugin        # register with the app (Cargo.toml + yeollin_app!)
yeollin plugin doctor               # verify both sites agree, non-zero on drift
yeollin plugin catalog --lang ko    # what the plugins do, need, and bring (--json for tools)

# Development (from app dir)
cd apps/example-app
cargo run -p yeollin-cli -- dev     # Single port dev server

# Build
cargo run -p yeollin-cli -- build   # Full production build

# Check
cargo check --workspace             # Rust
bun tsc --noEmit                    # TypeScript (in packages/app)
```

## DOCS

- Guides are in English in `docs/` and in Korean in `docs/ko/`. Change both in the same PR. `apps/example-app/tests/docs.rs` compares the Korean ones with the application.
- Put every change that someone notices into `CHANGELOG.md` below `[Unreleased]`, and what an existing site has to do below *Upgrading*.
- `docs/ko/admin-guide.md` is the manual for administrators, in Korean only. The chapters of a plugin stand between `<!-- plugin: name -->` and `<!-- /plugin: name -->`, so that a site without it can leave them out. Buttons are in square brackets with the words of the screen: change both together.
- `docs/ko/standards.md` answers the Korean rules for personal data, security weaknesses, and accessibility one by one, and customers hand it in as evidence. A change that makes one of its lines wrong changes the line too. Only write 됨 for what somebody has checked.
- `docs/ko/changelog.md` is for administrators and customers. Write it when a version comes out: *올릴 때 할 일* first, with what to do and what happens otherwise, then what is new and what is fixed. Leave out names of APIs and types unless the reader has to do something with them.

## ENV VARS

| Var | Purpose |
|-----|---------|
| `PORT` | API server port (default: 3001) |
| `JWT_SECRET` | **Required to serve.** Min 32 bytes; startup fails otherwise. `yeollin dev` injects an ephemeral one |
| `YEOLLIN_DEV_PROXY` | Enable dev proxy to vinext port. Also gates the dev-asset auth exemption |
| `YEOLLIN_BACKUP_DIR` | Folder for backups, best on another disk. Default: `backups/` below the storage root |
| `YEOLLIN_EXPORT` | Print one `ExportEnvelope` JSON on stdout and exit (used by prebuild) |

## NOTES

- `packages/app/` is the TEMPLATE, not the running app
- Actual frontend runs from `.yeollin/app/` after prebuild
- Plugin frontend paths: `concat!(env!("CARGO_MANIFEST_DIR"), "/app")`
- menus.json and plugins.json generated at prebuild time
