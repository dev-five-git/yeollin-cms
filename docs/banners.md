# Banners on your site

Administrators make banners in the CMS: images with a link, for one place of the site and
from one day to another. Your site asks for a place and gets what it shows today, in the
order that they chose. It needs no account.

```http
GET /api/banners/public?position=main-top&locale=en
```

| Parameter | Meaning |
|-----------|---------|
| `position` | Slug of the position. Administrators see it at *Banner settings*. It never changes, even when they rename the position. |
| `locale` | Language code. The default language when left out. |

```json
{
  "banners": [
    {
      "id": "8c1d…",
      "image": "media:0123…",
      "mobileImage": null,
      "alt": "Citizen culture festival, Nov 8–9",
      "link": "/news/festival-2026",
      "newWindow": false,
      "locale": "en",
      "translated": true
    }
  ]
}
```

- **Images.** `image` is for wide screens and `mobileImage` for phones. At least one of them
  is there. If it is the only one, show it on every screen, cut around its middle.
  `/api/media/file?reference=media:<id>` serves the file `media:<id>`.
- **Description.** `alt` is for people who cannot see the images. It can only be empty if
  the settings of the media library allow that.
- **Link.** Empty for a banner that leads nowhere. If `newWindow` is true, tell people who
  use a screen reader that the link opens a new window.
- **Languages.** Without a finished translation, the banner comes in the default language
  with `"translated": false`. If the site is set to leave missing translations empty, it is
  left out.

A position that does not exist answers `404`. One without a banner answers an empty list.

## Days

A banner is there from the beginning of its first day until the end of its last one, by
the time zone of the site. Without a last day it stays. Administrators can take a banner
off the site at once with *Stop showing*. It then stays away, whatever its days are, until
someone presses *Show again*. So does a banner that comes back from the trash.

If your site keeps answers, ask again at least every few minutes, or let a webhook tell
you.

## Webhooks

Banners send the events of content, with `"collection": "banners"` and the `position`:
`content.published` when a banner appears, `content.unpublished` when its last day is over
or someone takes it off the site, and `content.updated` and `content.deleted` while it is
there. `content.updated` also comes when someone moves a banner up or down. If it went to
another position, `previousPosition` has the slug of the one that it left. Read both
again.

They have the name that administrators gave the banner in `title`, which the
public API does not tell. Do not show it to visitors.
