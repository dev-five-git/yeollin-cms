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
yeollin-app = { git = "https://github.com/dev-five-git/yeollin-cms", tag = "v0.1.2" }
yeollin-plugin = { git = "https://github.com/dev-five-git/yeollin-cms", tag = "v0.1.2" }
vespera = "0.11"
serde = { version = "1", features = ["derive"] }
serde_json = "1"
```

Commit `Cargo.lock`. It holds the exact commit of the framework, and `yeollin plugin add` takes a
plugin from that same commit. If it is not there, nothing changes, and you upgrade first.

## Upgrade

1. Read *Upgrading* in the [changelog](../CHANGELOG.md) for everything after your version.
2. Change `tag` to the new version in every `Cargo.toml` that names the framework: the one of the
   workspace, and that of the application with its plugins. **If one keeps the old version, Cargo builds
   the framework twice and the types do not match.**
3. Install the command of the new version, as below. `bun yeollin` in service-template does this on its
   own.
4. Run `cargo update -p yeollin-app`, delete `apps/admin/yeollin.lock`, and build.

`cargo update` alone does not upgrade the framework. It only takes later versions of other crates.

## The command

The CLI brings the frontend template with it, so it has to be of the same commit as the
framework in `Cargo.lock`:

```bash
cargo install --locked --git https://github.com/dev-five-git/yeollin-cms --tag v0.1.2 yeollin-cli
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
