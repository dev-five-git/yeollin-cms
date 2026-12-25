# Who is behind your site

Administrators write the name of the site, the organization behind it, and how to reach it
in the CMS. Your site asks for that to make its footer and its search results. It needs no
account.

```http
GET /api/site/public?locale=en
```

`locale` is a language code. The default language when left out, or when visitors cannot
choose that one.

```json
{
  "name": "Hanbit Foundation",
  "names": { "en": "Hanbit Foundation", "ko": "한빛문화재단" },
  "locale": "en",
  "defaultLocale": "ko",
  "languages": [{ "code": "en", "public": true }],
  "timeZone": "Asia/Seoul",
  "info": {
    "organization": "Hanbit Foundation",
    "representative": "Haneul Kim",
    "registrationNumber": "123-82-12345",
    "address": "12 Jongno, Jongno-gu, Seoul",
    "phone": "02-123-4567~8",
    "fax": "02-123-4569",
    "email": "help@example.org",
    "copyright": "© Hanbit Foundation",
    "note": "Open from 9 a.m. to 6 p.m.\nClosed on weekends"
  },
  "search": {
    "title": "Hanbit Foundation",
    "description": "Exhibitions and classes for everyone in Seoul."
  }
}
```

The answer also has `adminName`, `logoLight`, and `logoDark`, which the admin uses.

- **Empty values.** Only the name of the site is always there once someone has set it up.
  Everything else in `info`, and the description, can be empty. Leave out what is.
- **Languages.** The default language stands in for whatever nobody has written in the one
  you asked for, whatever the site does with other missing translations. `names` only has
  names that someone has written.
- **Phone and fax.** They are as people write them, such as `02-123-4567~8` or two numbers in
  one line. Take the first number if you make a link to call.
- **Note.** Anything else for the footer. It is plain text that can have several lines.
- **Search engines.** Use `search` on pages without a title or a description of their own. The
  title is the name of the site if nobody has written one.

Everyone can read this answer, so it is no place for anything private.

No webhook tells when it changes. If your site keeps the answer, ask again every few minutes.
