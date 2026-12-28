# Security Policy

## Project status

Yeollin CMS is at v0.1 and has not been through an independent security audit.
Before you store personal data, go through the
[checklist](docs/deployment-and-security.md#deployment-checklist) in the deployment guide.

Credentials live in the `auth` plugin. It creates the first administrator
from `YEOLLIN_ADMIN_USERNAME` and `YEOLLIN_ADMIN_PASSWORD` only while the users
table is empty, stores the password as an Argon2 hash, and never compares a
password in plaintext. The server refuses to start unless `JWT_SECRET` is at
least 32 bytes. Once the first administrator exists, unset the two bootstrap
variables so no plaintext password remains in the environment.

## Supported versions

Only the latest release is supported. Fixes come in a new version; there are no
backports.

## Reporting a vulnerability

Report privately. Do not open a public issue and do not describe the problem in
a pull request.

Open a private security advisory on the
[`dev-five-git/yeollin-cms`](https://github.com/dev-five-git/yeollin-cms)
repository, under the Security tab, using "Report a vulnerability".

Please include:

- What the issue is and which component is affected.
- The version or commit you observed it on.
- Steps to reproduce, ideally minimal.
- What an attacker could achieve with it.

Keep the details in the advisory until a version with the fix is out.
