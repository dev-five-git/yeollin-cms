# Use Yeollin CMS in your own repository

You do not need a fork. An application is a small crate of your own that takes the
framework and its plugins from git, and your features are plugins next to it.
[service-template](https://github.com/dev-five-git/service-template) is set up like this.

See also: [Plugin authoring](plugin-authoring.md) and
[Deployment and security](deployment-and-security.md).

## Layout

```
Cargo.toml              # workspace: apps/admin, plugins/*
apps/admin/
  Cargo.toml            # yeollin-app and the plugins from git
  build.rs              # as in apps/example-app
  src/main.rs           # yeollin_app! { plugins: [...] }
  src/routes/mod.rs     # may be empty, but has to be there
  app/                  # only if the application has pages of its own
plugins/<name>/         # your features
```

```toml
# Cargo.toml
[workspace.dependencies]
yeollin-app = { git = "https://github.com/dev-five-git/yeollin-cms", branch = "main" }
yeollin-plugin = { git = "https://github.com/dev-five-git/yeollin-cms", branch = "main" }
vespera = "0.10"
serde = { version = "1", features = ["derive"] }
serde_json = "1"
```

Commit `Cargo.lock`. It holds the exact commit of the framework, which only changes when you
run `cargo update` or add another plugin from git. Every entry has to name the same branch,
or Cargo builds the framework twice and the types do not match.

Until vespera 0.11, tell it where Cargo builds. Otherwise the API of a plugin from git is
written into the directory that Cargo has downloaded it to, and the application fails with
`failed to read child spec`:

```toml
# .cargo/config.toml
[env]
VESPERA_TARGET_DIR = { value = "target", relative = true }
```

## The command

The CLI brings the frontend template with it, so it has to be of the same commit as the
framework in `Cargo.lock`:

```bash
cargo install --locked --git https://github.com/dev-five-git/yeollin-cms --rev <commit> yeollin-cli
```

## Build the same admin again

`Cargo.lock` does not know the JavaScript packages of the screens. `yeollin build` and
`yeollin dev` write their versions to `apps/admin/yeollin.lock`. Commit it, and use it as it is
where nobody looks at the result first:

```bash
yeollin build --locked
```

This fails if the file is missing, or if the framework or a plugin needs a package that it does
not have. Build once without `--locked` then, and commit the change. To take the latest versions
that fit, delete the file and build.

## Add plugins

```bash
yeollin init orders          # from the root: plugins/orders
cd apps/admin
yeollin plugin add orders    # your own
yeollin plugin add boards    # one of the framework, from the same commit
yeollin plugin doctor
yeollin dev
```

While `dev` runs, a page or screen of your plugin that you save changes in the browser. Start
it again after a change in Rust, or in a `route.meta.json`.

Put packages that only your plugin needs in the `dependencies` of its `package.json`. What the
template already has, such as `react`, belongs in `devDependencies`, where it only serves your
editor: a different version in `dependencies` is refused.

Types come from the assembled app, so build or run it once before you check them:

```bash
cd apps/admin/.yeollin/app
bun x tsc --noEmit
```
