# Members

The `members` plugin lets people join a site, sign in, and leave. They do all of it on the site
itself, through the public API. Administrators of the CMS are no members, and members cannot
open the admin.

Applications with it need runtime storage and three other plugins: `mail` for people who forget
their password, `policies` for what they agree to, and `audit_log` for who looked at them.

## Before anyone can join

`PATCH /api/members/settings` turns it on:

| Setting | Meaning |
|---------|---------|
| `passwordSignUp` | Whether people can join with a password. |
| `resetUrl` | Page of the site where people choose another password, with `https://`. Mails lead there with `token` in the query. |
| `usernames` | `chosen`, or `email` to sign in with that. Nobody can change it once there are members. |

## The public API

Everything is below `/api/members/public`. `GET` tells how people can join. Send the token of a
session as `Authorization: Bearer …`.

| Request | Purpose |
|---------|---------|
| `POST /join` | Join, and be signed in. |
| `POST /sign-in`, `POST /sign-out` | With `stays` a session lasts for 30 days after the last visit, otherwise for 12 hours. |
| `GET /me`, `PATCH /me` | What is known about the person. |
| `POST /email`, `POST /password`, `POST /leave` | With the password once more. |
| `POST /forgot`, `POST /reset` | A link by mail that works once, for 30 minutes. |

What someone enters can be wrong in several fields. `INVALID_FIELDS` has all of them in
`problems`: `missing`, `format`, `tooShort`, `tooLong`, `obvious`, `sameAsAccount`, or `taken`.

- **`taken` for an email has two reasons.** Someone else is a member with it, or the person has
  left while restricted and cannot come back yet. The API does not tell which, as anyone could
  find out that someone was restricted. Use words that are right for both, such as "You cannot
  join with this email. If you are a member already, sign in. If you cannot, contact us."
- Nobody joins without `isFourteenOrOlder`. Ask people on your page whether they are 14 or older: below
  that, Korean law wants the consent of a parent.
- `POST /sign-in` answers with `restriction` instead of a token for someone who is restricted. Whether to
  show the `reason` is up to the site. `until` is the last day of it, or nothing without an end.
- Five wrong passwords lock the member for 5 minutes. They count for the member and not for the
  address of the caller, so your server can ask for all of its visitors.
- `POST /forgot` always answers the same. At most three mails an hour go to one member.

## What stays of someone who has left

Everything known about the person is deleted, with every mail to the person in the history. The username cannot be used again, for which a
value stays that does not tell what it was. Someone who was restricted cannot join again before
the restriction ends, or for a year at most.
