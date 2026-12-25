# Policies on your site

Administrators write terms of service, privacy policies, and the like in the CMS, and set
the day when each version takes effect. Your site gets the version in force, the ones before
it, and the one that comes next. It needs no account.

## All policies

```http
GET /api/policies/public?locale=en
```

`locale` is a language code. The default language when left out.

```json
{
  "policies": [
    {
      "slug": "terms",
      "name": "Terms of service",
      "current": { "version": 3, "effectiveOn": "2025-06-01", "endedOn": null },
      "next": { "version": 4, "effectiveOn": "2026-11-15", "endedOn": null }
    }
  ]
}
```

A policy is in the list as soon as its first version has a day. Until that day `current` is
`null`. `next` is `null` unless a version waits for its day, so your site can tell people of a
change before it takes effect.

## One policy

```http
GET /api/policies/public/policy?slug=terms&locale=en
```

```json
{
  "slug": "terms",
  "name": "Terms of service",
  "version": 3,
  "status": "inForce",
  "effectiveOn": "2025-06-01",
  "endedOn": null,
  "body": { "html": "<h2>1. Purpose</h2><p>…</p>" },
  "locale": "en",
  "translated": true,
  "next": { "version": 4, "effectiveOn": "2026-11-15", "endedOn": null },
  "versions": [
    { "version": 3, "effectiveOn": "2025-06-01", "endedOn": null },
    { "version": 2, "effectiveOn": "2024-09-01", "endedOn": "2025-05-31" }
  ]
}
```

- **Slug.** It cannot change once a version has taken effect.
- **Version.** Add `version=2` for an earlier one, or the number in `next` for the one to come.
  `status` is `planned`, `inForce`, or `past`. Without `version` the answer is `404` until the
  first one is in force. `versions` has those that have taken effect, the latest first.
- **Days.** They begin at midnight in the time zone of the site. `endedOn` is the last day.
- **Body.** `body.html` only has the formats of the editor and is safe to put on a page. Its
  images refer to files as `media:<id>`, which `/api/media/file?reference=media:<id>` serves.
- **Languages.** Without a finished translation, the text comes in the default language with
  `"translated": false`, or empty if the site is set to leave missing translations empty. Unlike
  other content, a translation that is older than the text in the default language does not
  count until someone has looked at it again. `locale` in the answer is the language of the
  text. A version from before the site got another default language can come in the one of then.

Nobody can change a version once it has taken effect. Only translations that your site has not
got yet can still follow, which goes for all of them in a language that is not public.

If your site keeps answers, ask again at least every few minutes, or let a webhook tell you.

## Webhooks

Versions send the events of content, with `"collection": "policies"` and the `slug` and
`version` to ask for: `content.published` when a version gets its day, `content.updated` when
someone changes it before that day and when it takes effect, `content.unpublished` when someone
takes the day away, and `content.deleted`.

No webhook tells when administrators rename a policy. Read the policies again every few minutes,
also if you wait for webhooks otherwise.
