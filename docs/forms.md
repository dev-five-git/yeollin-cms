# Forms plugin

`forms` supplies the list of forms at `/forms` with an editor at `/forms?edit=<ID>`,
an inbox at `/forms/submissions`, a public form-definition endpoint, and a public
submission endpoint. It is registered in
`apps/example-app`; another application registers it in the usual way:

```bash
cd apps/my-app
yeollin plugin add forms
yeollin plugin doctor
```

## Administrator workflow

Administrators create forms in the **Forms** screen. A form has a display name,
description, success message, enabled switch, hourly submission limit, and 1–20
fields. Fields are put in order by dragging or with the arrow keys. A field gets
a stable lowercase kebab-case ID when it is added and keeps it when it is renamed
or moved; answers are stored under it. The editor warns before it saves a form
that asks for an email address, a phone number, or files without a consent field.

| Kind | Asks for | Answer |
|---|---|---|
| `text`, `textarea` | Short or long text | Text of up to 500 or 5,000 characters |
| `email`, `phone` | An address or a number | Text |
| `number` | A number | JSON number |
| `date` | A day | Text such as `2026-12-24` |
| `select`, `multiselect` | One or several of up to 50 `options` | Text, or a list of texts |
| `file` | One to three files (`maxFiles`) | See [Files](#files) |
| `consent` | Agreement to its `label` and `details` | `true` or `false` |
| `checkbox` | Only in forms that had one before `consent` | `true` or `false` |

Write into `details` why the data is collected, which data, how long it is
kept, and what follows from refusing. The response keeps the text as it was
shown, and `false` if someone did not agree to an optional one. A response
without a required consent is refused.

The success message is written in the default language of the site
(`successMessage`) and in the others (`successMessageTranslations`, by code).

`PUT /api/forms/{id}` changes what it is given and leaves the rest as it is. A form
answers `edits`: who last changed each part, when, and its `revision`. Send the
revisions that were on screen back as `base`. If someone else has changed one of
the same parts since, nothing is saved and the answer is `409 EDIT_CONFLICT` with
their edits. Changes of different parts are both kept. The parts are `name`,
`description`, `fields`, `enabled`, `maxSubmissionsPerHour`, `notify`, `period`, and the success
message of each language, such as `successMessage.ko`. A form that someone deleted answers
`410 DELETED` with who did it and when; visitors only learn that there is none.

The submission inbox stores the exact field definition that accepted every
submission. Editing a form therefore never changes the labels or interpretation
of a historic response. Deleting a form deliberately deletes its submission
inbox in the same transaction.

Every administrator of the site can use these routes, standard ones included:

| Method | Path | Purpose |
|---|---|---|
| `GET` / `POST` | `/api/forms` | List or create forms |
| `GET` / `PUT` / `DELETE` | `/api/forms/{id}` | Read, replace, or remove a form |
| `GET` | `/api/forms/{id}/outlook` | Look what another `period` would do to the responses that are there |
| `GET` | `/api/forms/submissions` | List responses of one form (`formId`) or of all, by `days` or `from` and `to`, and by `search` |
| `GET` / `DELETE` | `/api/forms/submissions/{id}` | Open or delete one response |
| `GET` | `/api/forms/files/{id}` | Download a file of a response |
| `POST` | `/api/forms/submissions/export` | Take out every response that fits, with a `reason` |

Responses are numbered from 1 in every form, and a deleted number stays unused.
A list shows the first two answers. Opening, exporting, and deleting responses
and downloading their files is recorded in the activity log with the form, the number, and the person, but
never with the answers. An export also records its reason, its period, whether a
search narrowed it, and the numbers of the responses, such as `3, 8-15`. The reason `other` needs a
`reasonDetail`.

## How long responses stay

Responses stay until someone deletes them, unless an administrator has chosen a period in
[Erasing personal data](disposal.md) or in the form. **It has to fit the time that visitors agree
to** in the consent of the form.

`period` of a form is `{ "ofSite": true }` for the one of the site, which is in `siteMonths`. Its own
one is `{ "ofSite": false, "months": 3 }`, with 1, 3, 6, 12, 36, or 60 months from the day on which a
response comes in, or without `months` for no end.

Choose it below *How long responses stay* in the settings of the form. The activity log keeps who has
chosen another one.

A response gets its night when it comes in, and goes then at three with its files. Another period
does not move it. Responses without a night get one from the new period, and those whose time is over
go the next night. Ask `/outlook` with `ofSite` or `months` first and tell people: `overdue` is how
many go the next night, and `planned` how many keep the night that they have. `siteMonths` is what the
site has now, which may be another one than when someone opened the form. **Nobody can take that
back.** So once a form has responses, only administrators with the role `admin` change its period, and
others get `403 HAS_RESPONSES`.

## Public integration

Only the following three exact paths are public. A form ID is a 32-character,
lowercase hexadecimal opaque identifier, not a name or a filesystem path.

```text
GET  /api/forms/public?id=<form-id>&locale=en
POST /api/forms/submit
POST /api/forms/submit-files
```

The public definition contains only the fields needed to render the form:
`id`, `name`, `description`, `fields`, and `successMessage`. It never exposes
the creator or the submission quota. A client submits JSON in this shape:

```json
{
  "formId": "0123456789abcdef0123456789abcdef",
  "values": {
    "email": "visitor@example.com",
    "terms": true
  },
  "locale": "en"
}
```

`locale` may be left out. It chooses the language of `successMessage`, which
falls back to the default one.

The server rejects unknown field IDs, wrong JSON types, blank required values,
invalid email values, overlong text, and select values not declared by the
form. It trims text values before saving. The per-form hourly cap is a hard
global ceiling intended to keep a public endpoint bounded; a saturated form
returns `429`. For visitor-specific abuse controls, put a rate-limiting proxy
or CAPTCHA service in front of the public endpoint.

Send an `Idempotency-Key`, a random one for every form that someone opens. If only the answer gets
lost and the same response comes again, with the same files, it counts once and the answer is the
same. Other answers make a new response.

### Files

A response with files goes to `POST /api/forms/submit-files` as
`multipart/form-data`. The first part is `response` with the JSON from above, and
every other part is a file named after the ID of its field:

```js
const body = new FormData()
body.append('response', JSON.stringify({ formId, values }))
for (const file of input.files) body.append('attachment', file)
await fetch('/api/forms/submit-files', { method: 'POST', body })
```

Files have the formats of the media library, which are told by their content. A
file may have 10 MB, and the files of one response 20 MB together. A form takes
up to 500 MB of files in an hour and then answers `429`. Files stay temporary
until the whole response fits, so a refused one leaves nothing behind.

Only signed-in administrators can download a file, at
`GET /api/forms/files/{id}`. It has no public address, is not part of the media
library, and is deleted with its response or form.

## Privacy and events

Form definitions, form configuration changes, and inbox reads need a signed-in
administrator. **Standard administrators can read responses too**, and responses
often hold personal data, so create accounts only for people who may see it. A successful public submission stores its values only in
the form submission table. It emits `forms.submitted` transactionally with the
ID and name of the form and the ID and number of the response but **never
values**; the event is not audit-marked. This keeps PII out of `audit-log`.
Webhooks send only the name of the form and the number of the response.
