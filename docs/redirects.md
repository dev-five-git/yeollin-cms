# Redirects plugin

`redirects` provides the administrator screen at `/redirects` for replacing
legacy page URLs without changing application routes. Register it from an app
directory in the usual way:

```bash
cd apps/my-app
yeollin plugin add redirects
yeollin plugin doctor
```

## Behavior

Each enabled rule has one exact, canonical source path and one destination.
The application evaluates redirects for `GET` and `HEAD` requests before
authentication and static-file fallback, and returns HTTP `308 Permanent
Redirect`. This lets a legacy page URL continue to work even when that page is
not publicly accessible. Query strings do not affect matching and are not
carried to the destination.

Sources must be root-relative paths such as `/old-pricing`; they cannot include
query strings, fragments, `..`, duplicate slashes, whitespace, or backslashes. A
slash at the end makes no difference, neither in a rule nor in a visit. Letters
outside of ASCII can be entered as they read, such as `/공지`, or as browsers copy
them, such as `/%EA%B3%B5%EC%A7%80`. Both are the same address: rules keep it as it
reads, and searching finds it either way. Rules of earlier versions are brought into
this form when the server starts. If two of them turn out to be for one address, the
one in use stays, and the server log names the other. If they would send visitors in
circles, one of them is turned off and stays in the list. The site root, API routes, health checks, Vite/framework assets,
and the favicon are reserved and cannot be sources. Neither can the pages of the
admin, such as `/signin` or `/media`; a rule for one from an earlier version stays
in the list but no longer applies. Destinations are either a
path of this server, with or without a query string, or an `https://` URL with a
host. A rule is refused when it, together with the others that are on, would send
visitors back to where they came from.

Disabling a rule preserves it for later reuse and falls through to the normal
application response. The answer has `Cache-Control: no-store`, so a change also
applies to browsers that have followed the rule before. Rules are exact matches: `/old-pricing` does not match
`/old-pricing/archive`.

## API

All endpoints require an authenticated administrator.

| Method | Path | Purpose |
|---|---|---|
| `GET` / `POST` | `/api/redirects` | List or create rules |
| `GET` / `PATCH` / `DELETE` | `/api/redirects/{id}` | Read, change, or remove a rule |

The list takes `page`, `pageSize` (20, at most 100), and `search`, which looks into
both addresses. Request fields use camel case: `sourcePath`, `destinationPath`, and
`enabled`. `PATCH` keeps what is left out, so two people can change different parts
of a rule. A rule that is refused comes back with one of these codes:

| Code | Meaning |
|---|---|
| `SOURCE_INVALID` | The old address is not a path, or has `?` or `#`. |
| `SOURCE_HOME` | It is the first page. |
| `SOURCE_RESERVED` | The server answers it itself, such as `/api`. |
| `SOURCE_ADMIN_PAGE` | The admin has a page there. |
| `SOURCE_TAKEN` | Another rule has it. `usedBy` is the address as that rule keeps it. |
| `DESTINATION_INVALID` | The new address is neither a path nor an `https` address. |
| `SAME_ADDRESS` | Both addresses are the same. |
| `REDIRECT_LOOP` | Other rules lead from the new address back to the old one. |

Identifiers are opaque lowercase hexadecimal strings. Every create, update,
and deletion emits an audit-marked redirect event with configuration metadata;
there is no public redirect-management API.
