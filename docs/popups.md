# Popups on your site

Administrators make popups in the CMS: notices that open for visitors from one day to
another. Your site asks for them and gets what it shows today, in the order that they
chose, together with how to show them. It needs no account.

```http
GET /api/popups/public?locale=en
```

`locale` is a language code. The default language when left out.

```json
{
  "display": { "atOnce": 1, "autoAdvance": true, "seconds": 5 },
  "popups": [
    {
      "id": "8c1d…",
      "title": "Closed on Monday",
      "kind": "text",
      "body": { "html": "<p>The museum is closed on Monday.</p>" },
      "image": null,
      "alt": "",
      "link": "",
      "newWindow": false,
      "locale": "en",
      "translated": true
    }
  ]
}
```

- **Kind.** Show `body` if `kind` is `text`, and `image` if it is `image`. The same popup
  can be a text in one language and an image in another.
- **Text.** `body.html` only has the formats of the editor and is safe to put on a page. Its
  images refer to files as `media:<id>`.
- **Image.** `/api/media/file?reference=media:<id>` serves the file `media:<id>`. `alt` is
  for people who cannot see it. It can only be empty if the settings of the media library
  allow that. `link` is empty for an image that leads nowhere. If `newWindow` is true, tell
  people who use a screen reader that the link opens a new window.
- **Languages.** Without a finished translation, the popup comes in the default language
  with `"translated": false`. If the site is set to leave missing translations empty, it is
  left out.

An application without a media library leaves out popups that show an image.

## Showing them

`display` is one setting for all popups.

| Field | Meaning |
|-------|---------|
| `atOnce` | How many wide screens show at once, 1 or 3. Always show one on phones. |
| `autoAdvance` | Whether the next ones come by themselves. |
| `seconds` | Seconds until they do, from 3 to 30. |

Your site decides on which pages popups open. Put *Do not show again today* and the button
to close once on the whole group and not on every popup. If the next ones come by
themselves, let visitors stop that, and do not do it for those who asked their device for
less motion.

## Days

A popup is there from the beginning of its first day until the end of its last one, by the
time zone of the site. Without a last day it stays. Administrators can take a popup off the
site at once with *Stop showing*. It then stays away, whatever its days are, until someone
presses *Show again*. So does a popup that comes back from the trash.

If your site keeps answers, ask again at least every few minutes, or let a webhook tell
you.

## Webhooks

Popups send the events of content, with `"collection": "popups"`: `content.published` when a
popup appears, `content.unpublished` when its last day is over or someone takes it off the
site, and `content.updated` and `content.deleted` while it is there. `content.updated` also
comes when someone moves a popup up or down.

No webhook tells when someone changes `display`. Read it again every few minutes, also if
you wait for webhooks otherwise.
