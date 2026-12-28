# Deployment and security

What a Yeollin CMS deployment needs, what the framework guarantees, and what it
does not guarantee yet.

[In Korean](ko/deployment-and-security.md): how to install, upgrade, and go back, step by step.

See also: [Getting started](getting-started.md),
[Plugin authoring](plugin-authoring.md),
[Architecture overview](architecture.md),
and the [README](../README.md).

> Yeollin CMS is at v0.1. Until 1.0.0, any version can change how things work. Read the
> [Known limitations](#known-limitations) before deciding where to run it.

## What you deploy

`cargo run -p yeollin-cli -- build` produces a single executable. The frontend
has already been statically exported and embedded with `include_dir!`, so the
binary serves both the API and the UI. There is no separate Node process to run
and no static file directory to ship alongside it.

## `JWT_SECRET`

The signing secret for access tokens. It has one hard requirement: at least 32
bytes.

`AuthConfig::validate` rejects anything shorter, and `YeollinApp::run` calls it
before serving traffic. A short or empty secret is a startup failure, not a
degraded mode, because the alternative is quietly issuing forgeable sessions. The
32-byte floor matches the HS256 output size, below which the key rather than the
signature becomes the weak link.

Generate one and keep it out of the repository:

```bash
export JWT_SECRET="$(openssl rand -base64 48)"
```

Deployment notes:

- A deployed binary is never given a secret automatically. `yeollin dev` mints an
  ephemeral secret for local sessions only; that path does not exist in
  production.
- Rotating the secret invalidates every outstanding access token, but signs nobody out: refresh
  tokens keep working, and browsers get a new access token with them. It also disconnects
  authenticator apps, and [secrets in the database](#secrets-in-the-database) have to be
  entered again.
- Keep it in your platform's secret store, not in a shell profile or an image
  layer.

Default token lifetimes are one hour for access tokens and seven days for refresh
tokens. Both are configurable on `AuthConfig` through `access_token_expiry` and
`refresh_token_expiry`. The admin renews a session while it is in use, and
[unused sessions end earlier](#sessions).

## Credentials live in the `auth` plugin

The framework has no credential store. the `auth` plugin owns the `users`
and `sessions` tables and exposes the auth endpoints. Remove the plugin and there
is no way to sign in; the framework does not fall back to anything.

| Endpoint | Method | Reachable without an access token |
|----------|--------|-----------------------------------|
| `/api/auth/login` | POST | yes |
| `/api/auth/refresh` | POST | yes |
| `/api/auth/logout` | POST | yes |
| `/api/auth/me` | GET, PATCH | no |
| `/api/auth/password` | POST | no |
| `/api/auth/otp` | POST | no |
| `/api/auth/otp/start` | POST | no |
| `/api/auth/otp/disable` | POST | no |

`logout` is deliberately reachable without a valid access token: it authenticates
with the refresh token it carries, so a client whose access token has already
expired can still revoke its session. `/health` is public as well.

### Password storage

Passwords are stored as Argon2 PHC hashes in `users.password_hash` and are never
compared in plaintext. Login looks the account up by trimmed, lowercased
username, then verifies the presented password against the stored hash.

A failed login returns the same `401 INVALID_CREDENTIALS` response whether the
username does not exist or the password is wrong, so the endpoint cannot be used
to enumerate valid usernames.

### Accounts and temporary passwords

Administrators create accounts at `/auth` with a username, a name, and a role. The
server makes the password and shows it once; it only keeps a hash. The person signs in
with it within 7 days and has to choose a password of their own before anything else
opens. Resetting a password works the same way and ends every session of that account.
Nobody chooses, resets, or sees the password of someone else.

New usernames have 4 to 32 lowercase letters or digits. The username of a deleted
account cannot be taken again while the activity log may mention it. Its username and
last name are forgotten when the longest retention in the audit log settings is over. What
the person has written then says "Deleted account", in the trash as well, so that nobody who
gets the username later is taken for them.
Accounts from before keep the username they have.

People change their own password at `/account`, and their name with
`PATCH /api/auth/me`; the activity log keeps both names. Nobody can change their own
role or delete their own account, and the last administrator stays one.

### Changing a password

`/api/auth/password` asks for the current password, so a stolen access token
cannot take the account over. Five wrong answers lock the change for five minutes
without affecting sign-in.

A change ends every session of the account at once and returns a new token pair for
the device that made it.

### Two-step verification

Anyone can connect an authenticator app (TOTP, RFC 6238) at `/account/two-step`.
From then on `/api/auth/login` answers a correct password with
`401 OTP_REQUIRED`, and the client repeats the request with `otpCode` or
`recoveryCode` added.

| Property | How |
|----------|-----|
| No secret at rest | The database holds a random nonce. The app's secret is derived from it with `JWT_SECRET`, so a leaked database or backup is not enough to produce codes. |
| Single-use codes | The time step of the last accepted code is stored, so a code that was seen or intercepted cannot be used again. |
| Recovery codes | Ten codes, stored as Argon2 hashes and deleted when used. Connecting a new app replaces them. |
| Limited guesses | Five wrong codes lock the second step of that account for five minutes, whatever address they came from. |
| Changes need the password | Replacing or turning off the app asks for the current password again. |

**Changing `JWT_SECRET` disconnects every authenticator app.** Recovery codes keep
working, so tell people to have one ready. Signing in answers `401 OTP_DISCONNECTED`
for these accounts instead of `OTP_REQUIRED`: the page asks for a recovery code at once,
and codes of the app do not count as wrong guesses. After that it leads to where people
connect the app again, as each sign-in takes another code until then. If everyone needs
two-step verification, the same request has to connect the app, and the recovery code is
only used up once that is done. The old secret makes the apps work again.

The server can only tell for apps that were connected, or have signed in once, since this
version. Others get the usual page, and choose the recovery code there. `yeollin dev` makes a new secret on every run unless `JWT_SECRET` is set, so
set one while you test this.

An administrator can reset the second step of another account from the **Users**
page. The audit log records who did it.

### Secrets in the database

Some secrets are needed again as they are: the password of the [server for mails](mail.md) and
the signing secrets of webhooks. The database has them encrypted with AES-256-GCM. The key is
derived from `JWT_SECRET`, so a leaked database or backup is not enough to read them.

**After changing `JWT_SECRET`, enter them again.** The same goes for a backup that is restored
on a server with another one. Until then mails fail and webhooks stop, both with that reason in
their history. Nothing is sent without a password or signature instead.

Versions before this one stored the secrets of webhooks as they are. They are encrypted when the
server starts for the first time after the upgrade. Older backups still have them readable, so
change the secrets if someone else may have such a backup.

### Recovering a locked-out administrator

When no administrator can sign in, run the server binary with this command, in the
directory the server runs in:

```bash
./example-app auth recover-admin
```

It prints a temporary password, turns off two-step verification, and ends every
session of that account. Sign in with it within seven days; the sign-in page then
asks for a new password before anything else. With more than one administrator, add
the username: `auth recover-admin haneul`.

- The site can keep running. The command needs the database, not `JWT_SECRET`.
- Anyone who can run it can already read the database, so protect access to the
  server itself.
- The audit log records it as `auth.admin.recovered`, without the password.
- Every device that was signed in to the account is signed out at once.

### Limiting where administrators sign in from

*Access security* in the admin menu (`/auth/security`, or `PATCH /api/auth/security`) can
limit the admin to a list of addresses and ranges.
The limit covers signing in and every admin page and API, also for people who are
signed in already: the next request from another address answers
`403 ADDRESS_NOT_ALLOWED` with the `address`, and the sign-in page tells it to whoever
is refused. Public APIs stay open, so the site keeps working.

Behind a proxy, name it in `YEOLLIN_TRUSTED_PROXIES` first. Otherwise everyone has
the address of the proxy. The screen tells your address as the server sees it
(`yourAddress`); check it before you turn the limit on. A change that would lock out
whoever makes it is refused with `OWN_ADDRESS_NOT_ALLOWED` unless it says
`lockMeOut`.

If nobody can sign in from an allowed address anymore, turn the limit off on the
server:

```bash
./example-app auth allow-every-address
```

It applies at once without a restart, keeps the list, and is recorded in the audit
log. `auth recover-admin` does not do this, so a lost password does not open the
admin to every address.

The same settings hold after how many wrong passwords or codes signing in is locked
(3 to 10, 5 at first), for how long (5, 10, 30, or 60 minutes since the last
attempt), and how long people may be away before they are signed out.

### Requiring two-step verification

*Access security* can require two-step verification of everyone (`requireOtp`). People
who have not set it up do so the next time they sign in; whoever is signed in already
is not interrupted. Until then `POST /api/auth/login` answers `401 OTP_SETUP_REQUIRED`
with an `enrollment` and the `secret` for an authenticator app, and there is no session
that could be used for anything else. Sending both the `enrollment` and the first
`otpCode` with the credentials connects the app, signs in, and answers
`recovery_codes` once. Sending the `enrollment` alone answers the same `secret` again,
which the sign-in page does for ten minutes in the browser that started. Anyone else
who knows the password gets a secret of their own.

While it is required, nobody can turn off their own (`409 OTP_MANDATORY`). An
administrator can still reset it for someone who lost their phone, who then sets it up
again. `auth recover-admin` works as before.

### Sessions

Every request looks up the session behind its access token, so a valid signature is
not enough. These take effect with the next request, not when a token expires:

- signing out, which ends that session only
- changing or resetting a password, and recovering an administrator
- deleting an account
- changing a role, which open sessions keep working with

A page left unused for 30 minutes, or for the 10, 20, or 60 minutes that the
settings say, signs the person out. It warns them one minute
before, and signing in again returns them to the page they were on. Clicks, keys,
touches, and scrolling count as use, and so does sending a file; moving the mouse
does not. Working in one tab keeps the others signed in, and signing out in one
ends them all. The server ends a session that has made no request
for ten minutes longer than that, which covers a closed browser and a copied token.

If the session cannot be looked up, for example because the database is locked, the
API answers `503 UNAVAILABLE` and nobody is signed out.

### Refresh tokens

Refresh tokens are deliberately not JWTs.

| Property | How |
|----------|-----|
| Opaque | 32 bytes of randomness, hex-encoded. They carry no claims. |
| Hashed at rest | Only the SHA-256 digest is stored, in `sessions.refresh_token_hash`. A database leak exposes no usable token. |
| Single-use | `/api/auth/refresh` revokes the presented token *before* minting the replacement, so replaying it can never yield a second valid pair. |
| Revocable | `/api/auth/logout` sets `revoked_at` on the whole session, including a token that has just replaced the presented one. A self-contained signed token could not express revocation, which is the reason for the design. |
| Expiring | `sessions.expires_at` is checked on every refresh alongside `revoked_at`. |

The pages of the admin never see a token. They send `Yeollin-Session: cookie` when they start a
session, and the server puts both into `HttpOnly` cookies, which are `Secure` if the page came over
HTTPS and end with the browser. `/api/auth/refresh` and `/api/auth/logout` take the token from there if
the body has none. Scripts of your own leave the header out and get the tokens in the answer.

SHA-256 rather than Argon2 is the right choice here: the input is 256 bits of
uniform randomness, so there is nothing to brute-force, and lookup needs a
deterministic digest.

`logout` always reports success, whether or not the presented token existed.
Whether a token was valid is not the caller's business.

## Bootstrapping the first administrator

While the `users` table is empty, `/setup` creates the first administrator. The
page is public by necessity, so it asks for a one-time key that only someone with
access to the server can read:

- The key is printed to the server log at startup, or taken from
  `YEOLLIN_SETUP_KEY` (at least 12 letters or digits) when that is set.
- It is held in memory as a hash. A restart mints a new one.
- Five wrong keys from one address lock that address out for five minutes.
- It stops working the moment the account exists, and `/setup` answers with the
  sign-in page from then on.

`auth` can also seed the administrator from the environment, which keeps setup
closed:

| Variable | Purpose |
|----------|---------|
| `YEOLLIN_ADMIN_USERNAME` | Username. Trimmed and lowercased. |
| `YEOLLIN_ADMIN_PASSWORD` | Password, at least 10 characters. Hashed with Argon2 on insert. Startup fails with the reason if it is shorter or easy to guess, rather than seeding a weak administrator. |

Behaviour worth knowing:

- The seed runs only when the user count is zero. It cannot silently reset an
  existing account or resurrect a deleted one.
- If either variable is set to an empty value, startup fails rather than creating
  an account nobody intended.
- If no users exist and the variables are unset, setup opens as described above.
- The seeded account gets the role `admin`.

**Unset both variables after the first successful start.** Leaving a plaintext
password in the process environment, the unit file, or the container spec keeps
it readable by anything that can inspect the process, for no further benefit.
Sign in, change the password if your deployment process handed it around, then
remove the variables from the environment and restart.

There are no `SUPERADMIN_USERNAME` or `SUPERADMIN_PASSWORD` variables and no
framework-level superadmin account.

## Managing accounts afterwards

Administrators manage accounts from the **Users** page at `/auth`, or over the
API under `/api/auth/users`. Three refusals are deliberate and will look like
bugs if you do not expect them:

- **The only administrator cannot be demoted or deleted.** Promotion requires the
  administrator role, so there would be nobody left able to grant it back and
  recovery would mean editing the database by hand. Promote a second account
  first.
- **An account cannot delete the one it is signed in as**, even when other
  administrators exist, since the caller's own session would die mid-request.
- **An unrecognised role is refused rather than stored.** Role matching is exact,
  so a typo like `Admin` would be a role that grants nothing while looking
  deliberate. The accepted values are `admin` and `user`.

Changing or resetting a password deletes every session for that account, so the
holder of a stolen refresh token loses access at the moment the password changes.
The person who changed it signs in again.

## Route access is deny-by-default

Page routes are discovered from the App Router directory tree, but nothing
security-relevant is inferred from directory *names*.

- Every route is `authenticated` unless a `route.meta.json` sidecar beside its
  `page.tsx` says otherwise.
- `access` accepts `authenticated` (the default), `public`, or `guest`.
- Route groups such as `(public)` and `(guest)` organise files and **grant
  nothing**. A page under `(public)` without `"access": "public"` still requires
  a session.
- `menu` controls navigation only, never authorization. Hiding a page from the
  menu does not protect it.
- Unknown fields, invalid values, duplicate route paths, and `menu: true` on a
  dynamic route all fail the build. There is no silent fallback to a default.

At runtime, unauthenticated requests to `/api/*` get `401 UNAUTHORIZED` as JSON;
everything else is redirected to the sign-in page. An authenticated request to a
guest route gets `403 ALREADY_AUTHENTICATED` for `/api/*`, or a redirect to the
dashboard otherwise.

Public and guest route matching compares whole paths, after collapsing trailing
slashes. `/health` matches, `/healthz`, `/health-check`, and `/health/details` do
not. A prefix can never widen access. Any path containing `..` is refused
outright rather than normalised, so a traversal attempt cannot resolve into a
route that was declared public.

## Dev-only asset paths

The auth middleware exempts frontend assets from authentication. Two groups
behave differently:

| Group | Paths | Exempt when |
|-------|-------|-------------|
| Built output | `/_next/`, `/static/`, and the exact file `/favicon.ico` | always |
| Vite dev server | `/@`, `/__vite_hmr`, `/node_modules/`, `/src/`, `/df/` | only while `dev_mode` is on |

`dev_mode` is off by default and is turned on only when the dev proxy is active,
which is gated by `YEOLLIN_DEV_PROXY`. Those dev paths do not exist in a release
binary, so exempting them in production would only widen the bypass surface for
routes the application itself might still answer.

Do not enable the dev proxy in production.

Exempt files are matched exactly, never by suffix. Matching `.ico` as a suffix
would have let `/api/example-memo-plugin/1.ico` reach a handler unauthenticated; the tests in
`crates/auth/src/middleware.rs` lock that behaviour down, along with the
traversal and prefix cases above.

## Persist runtime media storage

The executable embeds frontend assets, but uploaded files are mutable and cannot
live inside `include_dir!`. `apps/example-app` configures
`with_storage_dir(YEOLLIN_STORAGE_DIR)`, defaulting to `./storage`. The `media`
plugin writes objects below:

```text
<storage-root>/media/objects/<first-two-ID-characters>/<32-character-ID>
```

The object name contains no original filename or extension. The database keeps
the filename, detected MIME, byte count, owner, and the stable
`media:<32-lowercase-hex>` reference. `/api/media/file?reference=...` is the one
exact public serving path; neighbouring paths remain protected. Responses use
the detected MIME, `nosniff`, and an ETag derived from the never-reused ID.
Browsers and proxies may keep a copy but ask the server every time they show it
(`no-cache`), so a deleted file can no longer be opened. An unchanged file
answers `304` without its content. Do not let a proxy or CDN override this. A deleted
file stays below the storage root for 30 days, in case someone restores it from the
trash, and counts as used space until then. Browsers show images and PDF files and save other documents,
under a name whose extension fits the detected MIME.

In production, set `YEOLLIN_STORAGE_DIR` to a dedicated persistent volume and
pin its absolute path. The process user needs read/write access. Do not point it
at `.yeollin/`, which prebuild regenerates, or at the embedded frontend output.
Back up the storage root together with SQLite: the database is the index and the
directory holds the bytes, so restoring only one produces missing metadata or
orphaned objects. The [`backup` plugin](backup.md) does both every night.

These files in the storage root are about the server and not about the site. The plugin leaves
them alone. **If you restore a copy that you have made by other means, keep the current ones:**

- `erasures.jsonl` lists what must stay gone, such as members who have left, by random IDs and
  without personal data. A backup still has those records.
- `server.json` tells this server apart from others that may use the same folder for backups.
- `backup-record.json` has what the server knows of its backups.

## Run behind TLS

The binary speaks plain HTTP. Terminate TLS in front of it with a reverse proxy
such as nginx or Caddy, or with your platform's load balancer, and do not expose
the application port directly.

This matters more than usual here because tokens travel in cookies. Without TLS
they cross the network in the clear, and the browser gets them without `Secure`. The server
tells by the `Origin` that a browser sends with a sign-in, so the proxy has nothing to add.

No other site can show the admin in a frame, so nobody is tricked into pressing its
buttons. If a proxy sets `X-Frame-Options` or `Content-Security-Policy` as well, it has to
leave those of the server in place.

Bind the application to an address your proxy can reach and nothing else.
`apps/example-app` binds `0.0.0.0` and reads its port from `PORT`, defaulting to
3001; adjust the host for your own application if it should only accept traffic
from the proxy.

Let request bodies of 51 MB through, as documents in the media library may have
up to 50 MB. nginx stops at 1 MB unless `client_max_body_size` says otherwise.

### Tell the server about the proxy

Behind a proxy every connection comes from the proxy. **Without this step the
server takes everyone for one address**, and five wrong passwords for an account
lock it for people everywhere. Name the proxy as the server sees it, and let the
proxy pass on who it is called by:

```bash
export YEOLLIN_TRUSTED_PROXIES="127.0.0.1"
```

```nginx
location / {
    proxy_pass http://127.0.0.1:3001;
    proxy_set_header Host $host;
    proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
}
```

The value takes several addresses and ranges, such as `127.0.0.1, 10.0.0.0/8`.
With a load balancer in front of nginx, name both. In a container, the proxy
usually has an address of the container network, not `127.0.0.1`.

Name only your own proxies. The server believes `X-Forwarded-For` from these
addresses and nobody else, because anyone can send that header. It reads the
header from the end and stops at the first address that is not a proxy, so what
a visitor adds in front changes nothing. The server does not start if the value
is not an address, and logs a warning once if requests seem to come through a
proxy that is not named.

## Back up the SQLite file

`apps/example-app` stores everything in one SQLite file:
`sqlite://./db.sqlite?mode=rwc`. `mode=rwc` creates it on first run, relative to
the process working directory. Vespertide provisions the schema during plugin
initialisation.

That file holds your users, your Argon2 password hashes, your active sessions,
typed plugin settings, the transactional event outbox, and plugin metadata.
Treat it and any configured runtime storage root as the application state:

- Back it up on a schedule, and test a restore. The [`backup` plugin](backup.md) makes a
  backup of the database and all files every night, and puts the site back to one.
  **Set `YEOLLIN_BACKUP_DIR` to a folder on another disk**, or the backups are lost together
  with the site.
- If you copy it by other means, use a SQLite-aware method rather than a naive file copy of
  a live database, so you do not capture a torn write. Going back to such a copy brings back
  what was erased since, and sends what waited at that time once more.
- Store what leaves the server encrypted. They contain password hashes and refresh-token
  hashes. Do not keep `JWT_SECRET` beside them, as it opens the
  [secrets in the database](#secrets-in-the-database).
- Pin the working directory in your service definition. A relative path means a
  different launch directory silently creates a second, empty database.

Committed but unprocessed event rows are recovery state, not disposable logs.
Do not delete them during a deployment. The Deferred drainer polls after startup
and may deliver a row more than once if the previous process stopped after the
subscriber succeeded but before it marked the row processed; Deferred consumers
must therefore be idempotent.

The `audit-log` plugin exposes only events whose type explicitly sets
`Event::AUDIT = true`, and its API requires the exact `admin` role. Treat those
JSON payloads as sensitive operational data: event producers must omit secrets
and minimise personal data. Sign-ins and the use of personal data stay on record
for 1 year, and changes for 3 years. Both can be longer, up to 10 years, but not
shorter; set them at `/audit-log/settings`. The retention pass runs
at startup, after event delivery, and before reads, but removes only processed
audit rows; pending outbox work and non-audit events are preserved.

Every sign-in, failed attempt, lock, refused address, and sign-out is recorded
with the IP address and the browser. A username that does not exist is not
written down, because people type their password there by mistake. Someone who
keeps trying is recorded once in five minutes: for each account and address while
locked out, and for each address that is not allowed or tries usernames that do
not exist. Set `YEOLLIN_TRUSTED_PROXIES` behind a reverse proxy,
or every record shows the address of the proxy.

## Where it runs

Yeollin CMS is made for and tested on **Linux**, directly or in a container. macOS works for
development. Windows is not supported: nobody tests it, and [restoring a backup](backup.md) on the
page does not work there.

**An executable does not start on a Linux with an older glibc than where it was built.** Compare
`ldd --version` of both. For an older server, make the frontend with `yeollin build --locked
--skip-backend`, and run `cargo build --release --locked` in a container with that Linux or an older
one. The [Korean guide](ko/deployment-and-security.md#오래된-리눅스에서도-켜지게-만들기) has a Dockerfile for that.
What it builds on Ubuntu 18.04 starts on AlmaLinux 8.

## Servers without internet

The admin asks for nothing from outside, fonts included, and the server needs no packages. Build the
executable where there is internet, and bring it over as a file together with its `sha256sum`.

These need a connection to somewhere:

- **Social sign-in** needs the services that are on: Naver, Kakao, Google, or Apple.
- **Mails** need a server, which may be one in the private network.
- **Webhooks** reach addresses in the private network if the webhook allows it.

Leave `docs_url` and `redoc_url` out of the `yeollin_app!` of what you deliver. These pages load their
scripts from a CDN, so they stay empty without internet, and they list the APIs of the admin too.

## Upgrade

Replace the executable. The new version changes the database by itself when it starts for the first
time, and nothing changes it back.

1. Read *Upgrading* in the [changelog](../CHANGELOG.md) for everything after your version.
2. Make a [backup](backup.md), and go on as soon as it is done. Its ID is in `backup list`.
3. Stop the server, keep the old executable, put the new one in its place, and start the server.
4. Sign in, and look for `ERROR` in the log.

### Go back to the version before

**Put back both the executable and the data.** If the new version has changed the database, the old
one does not start with it, and says so. It leaves the database alone, so putting the new version back
loses nothing.

1. Stop the server and put the old executable back.
2. With the old one, run `backup restore <ID> --yes` for the backup from right before the upgrade, as
   the account of the server, in its working directory, and with its environment.
3. Start the server. It goes back to that backup, and everyone signs in again.

What people have written since the upgrade is not on the site anymore. It stays for 30 days in the
backup from right before the restore, but the old version cannot restore that one, as the new one
has made it. Go back only if the site is down or its data is wrong, and download what you need as Excel
files first.

## Known limitations

The following are known gaps, not oversights in this document.

- **Before 1.0.0, any version can change** public interfaces, the layout of files, CLI flags,
  and API fields. *Upgrading* in the [changelog](../CHANGELOG.md) says what to do.
- **No independent security audit.** Nobody from outside has examined it yet.
- **Login throttling is per-process and in-memory.** `/api/auth/login` allows 5
  failed attempts per username and source address, then answers
  `429 TOO_MANY_ATTEMPTS` until 5 minutes after the last one. Both numbers can be
  changed. The counters live in the
  process, so they reset on restart and are not shared between instances. Run a
  single instance, or add rate limiting in the reverse proxy as well. There is no
  backoff and no CAPTCHA.
- **Authorization is opt-in per handler.** The middleware authenticates; it does
  not decide what a caller may do, so every signed-in account reaches every
  protected route until a handler says otherwise. `Authorize` on `CurrentUser`
  provides `require_role`, `require_any_role`, and `has_role`, but a plugin that
  forgets to call one leaves its endpoint open to any authenticated user. Audit
  administrative and destructive endpoints for a role check.
- **A capability check is not a sandbox.** Plugins are statically linked, so
  third-party plugin code runs with full process privileges. `require_role`
  enforces *user* authorization; it does not isolate the plugin itself. Only
  install plugins you trust as much as the application.
- **No browser test coverage in CI.** CI runs clippy, `cargo test`, `cargo doc`,
  oxlint, `tsc --noEmit`, and a frontend build. HTTP system tests boot the real
  binary, but browser QA is still a release-process step rather than an
  automated CI job.

## Deployment checklist

1. Build the release binary with `cargo run -p yeollin-cli -- build`. With an application of
   your own, add `--locked` to get the packages of its [`yeollin.lock`](your-own-repository.md#build-the-same-admin-again).
2. Set `JWT_SECRET` to at least 32 bytes from a secret store.
3. Set `PORT`, and a working directory that pins the SQLite file location.
4. Set `YEOLLIN_STORAGE_DIR` to a persistent volume and verify it is writable.
5. Confirm `YEOLLIN_DEV_PROXY` is **not** set.
6. Start the server and finish `/setup` with the key from the log, or seed the
   first administrator with `YEOLLIN_ADMIN_USERNAME` and `YEOLLIN_ADMIN_PASSWORD`.
7. If you used the bootstrap variables, unset both and restart.
8. Put a TLS-terminating reverse proxy in front and name it in
   `YEOLLIN_TRUSTED_PROXIES`. Add rate limiting on
   `/api/auth/login` there too if you run more than one instance, since the
   built-in throttle is per-process.
9. Set `YEOLLIN_BACKUP_DIR` to a folder on another disk that no other server uses, make a
   [backup](backup.md), and go back to it once before people work with the site. Without the
   `backup` plugin, schedule and verify coordinated backups of SQLite and runtime storage.
10. Review every `route.meta.json` with `"access": "public"` or `"guest"` and
   confirm each one is deliberate.
