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
| `maskList` | Whether the list of members hides parts of names, emails, and phone numbers. It does unless you turn it off. |

## What people agree to

The texts are the versions of the `policies` plugin. What members are asked about each kind is
here, below `/api/members/documents`, for administrators with the role `admin`:

| `asks` | Meaning |
|--------|---------|
| `required` | Nobody is a member without agreeing. The terms begin with this. |
| `optional` | People can refuse, and take it back later, such as for news by mail. |
| `nothing` | They only have to know of it. The privacy policy and new kinds begin with this. |

- Nobody is asked before a version is in force.
- `asks` cannot change once someone has answered (`HAS_ANSWERS`).
- A new version asks everyone again who has to agree. For a corrected typo, send
  `{ "asksAgain": false }` to `PATCH /api/members/documents/versions/{id}` before the version is in
  force. Afterwards it answers `ALREADY_STARTED`. A version that is saved with a day that has come
  is in force at once, so save it without a day first.
- Members who never agreed to a required policy are asked the next time they sign in: after
  a new policy, and after an import.

Every answer stays in the database with its version and time until the member is erased.

## Looking after members

Administrators and standard administrators do this below `/api/members`. Only administrators end a
membership.

| Request | Purpose |
|---------|---------|
| `POST /accounts/search` | Find members. The conditions are in the body, so that names and emails do not end up in logs. |
| `GET /accounts/{id}` | Everything about someone. The activity log keeps who looked. `UNKNOWN_MEMBER` may also mean someone who is erased. |
| `POST /accounts/export` | Everyone who fits the conditions, with a reason for the activity log. |
| `POST /accounts/{id}/leave` | End a membership, with a reason for the activity log. |
| `POST /restrictions`, `POST /restrictions/lift` | Keep up to 100 members from signing in until a day or without an end, and let one in again. |
| `GET` and `PUT /kinds` | Kinds of members, only for administrators. Sites know one by its `slug`, which stays as it is. |
| `POST /kinds/members` | Make up to 100 members of another kind. |
| `POST /notes`, `PATCH` and `DELETE /notes/{id}` | Notes for each other. Only the author changes one. |

### Many at once

Members of an older site can come from a file. Send its rows to `POST /imports`, each with its
`line`, `username`, `name`, `email`, and `phone`. It answers at once with an `id`, and
`GET /imports/{id}` tells how far the check is and what is wrong with which line. Then
`POST /imports/{id}/register` makes everyone whose row was right a member, or nobody if anything
goes wrong.

- The server keeps the rows in its memory only, for 30 minutes, and only for whoever sent them.
  `DELETE` forgets them at once. `IMPORT_OVER` means that they are gone.
- `outdated` after registering means that someone in the file has joined since the check. Nobody is
  registered then. `POST /imports/{id}/check` checks the same rows again.
- `returning` has the lines of people who left while they were restricted. Registering them lets them
  back before the time is over, so make sure that you want to.
- They get no mail. They choose a password with `POST /public/forgot`, and `pending` asks for their
  consent and their age when they sign in for the first time.

The activity log knows members by their ID, which says nothing once someone is erased. Keep names
out of the reasons, too.

## The public API

Everything is below `/api/members/public`. `GET` tells how people can join. Send the token of a
session as `Authorization: Bearer …`.

| Request | Purpose |
|---------|---------|
| `POST /join` | Join, and be signed in. |
| `POST /sign-in`, `POST /sign-out` | With `stays` a session lasts for 30 days after the last visit, otherwise for 12 hours. |
| `GET /me`, `PATCH /me` | What is known about the person. |
| `POST /consents` | Agree, refuse, or take back what was agreed to freely. |
| `POST /email`, `POST /password`, `POST /leave` | With the password once more. |
| `POST /forgot`, `POST /reset` | A link by mail that works once, for 30 minutes. |

What someone enters can be wrong in several fields. `INVALID_FIELDS` has all of them in `problems`:
`missing`, `format`, `tooShort`, `tooLong`, `obvious`, `sameAsAccount`, `taken`, or `outdated`.

- **`taken` for an email has two reasons.** Someone else is a member with it, or the person has left
  while restricted and cannot come back yet. The API does not tell which, as anyone could find out
  that someone was restricted. Use words that are right for both, such as "You cannot join with this
  email. If you are a member already, sign in. If you cannot, contact us."
- `GET` has `documents` to ask about. Send an answer for each in `consents` when someone joins, as
  `{ "slug": "terms", "version": 1, "agreed": true }`. `outdated` means that another version has
  come into force since: show that one and ask again.
- `POST /sign-in` and `GET /me` have `pending`, what the person still has to agree to. The person is
  signed in already. Show it before anything else, and send the answers to `POST /consents`.
- Nobody joins without `isFourteenOrOlder`. Ask people on your page whether they are 14 or older:
  below that, Korean law wants the consent of a parent.
- `POST /sign-in` answers with `restriction` instead of a token for someone who is restricted.
  Whether to show the `reason` is up to the site. `until` is the last day of it, or nothing without
  an end.
- Five wrong passwords lock the member for 5 minutes. They count for the member and not for the
  address of the caller, so your server can ask for all of its visitors.
- `POST /forgot` always answers the same. At most three mails an hour go to one member.

## What stays of someone who has left

Everything known about the person is deleted, with every mail to the person in the history. The
username cannot be used again, for which a value stays that does not tell what it was. Someone who
was restricted cannot join again before the restriction ends, or for a year at most.
