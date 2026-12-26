# Boards on your site

Administrators make boards and write posts in the CMS. Your site reads them from three
addresses that need no account. They only have what visitors may see: published posts of
public boards, from the time that they are planned for until the end of their last day.
Everything else answers `404`, exactly like something that does not exist.

| Method | Path | Answers with |
|--------|------|--------------|
| `GET` | `/api/boards/public` | Every public board with its categories. |
| `GET` | `/api/boards/public/posts?board=notice` | The posts of a board, without their body. |
| `GET` | `/api/boards/public/post?number=12` | One post. |

All three take `locale`, such as `en`. Without it they answer in the default language.

## Boards

```json
{
  "boards": [
    {
      "slug": "notice",
      "name": "공지사항",
      "categories": [{ "id": "5f0c…", "name": "행사" }]
    }
  ]
}
```

`categories` is empty for a board that does not use them. A name that nobody has written
in the language comes in the default one.

## A list of posts

| Parameter | Meaning |
|-----------|---------|
| `board` | Slug of the board. |
| `category` | ID of one of its categories. |
| `search` | Words to look for, 2 to 200 letters in all. |
| `locale` | Language code. |
| `page`, `pageSize` | 20 on a page, at most 100. |

```json
{
  "posts": [
    {
      "number": 12,
      "title": "2026 시민 문화 축제 참가 안내",
      "category": { "id": "5f0c…", "name": "행사" },
      "pinned": true,
      "heroImage": "media:0123…",
      "heroAlt": "앞마당에서 열린 축제",
      "publishedAt": "2026-10-24T00:00:00+00:00",
      "updatedAt": "2026-10-26T04:42:00+00:00",
      "locale": "ko",
      "translated": true
    }
  ],
  "total": 128,
  "page": 1,
  "pageSize": 20
}
```

Pinned posts come first, also within a category, and then the newest. Mark them with
`pinned` if your list looks different for them.

`search` finds posts that have every one of the words in the title or the text, also as a
part of a longer word. It looks into what the list answers with in the language, so a post
whose translation is missing is found by its text in the default one. The newest come
first then, and pinned posts have no place of their own. An empty `search` counts as none,
and a single letter answers `400`.

If the board has another slug by now, the answer is `410` with the code `MOVED` and the
present slug in `movedTo`. Send your visitor there.

## One post

`number` names a post for as long as it exists, also if its board gets another slug. No
other post ever gets the number. Use it in the addresses of your site.

`attachments` lists the files of the post in order, each with its `name`, `mimeType`,
`sizeBytes`, and the `url` to download it from. The address answers `404` as soon as
visitors cannot see the post any more.

`previous` is the post of the board that was published right before this one, and `next`
the one right after it, each with its `number` and `title`, or `null` at either end. Pinned
posts stand where their date puts them. Both skip what a list in the same language would
leave out.

The answer has `fields` with the `body` as HTML that is safe to show, `heroImage`, and
`heroAlt`, and `board` with the present slug of its board. Images refer to the media
library as `media:<id>`, which `/api/media/file?reference=media:<id>` serves.

## Languages

A translation is public once someone has marked it as complete and the language is public.
Without one, the site setting "번역이 없을 때" decides:

- **The default language stands in.** `locale` tells which language you got, and
  `translated` is `false`.
- **Nothing.** A list leaves the post out and does not count it. One post answers with an
  empty title and body and `translated: false`.

## Learning of changes

Subscribe a webhook to `content.published`, `content.updated`, `content.unpublished`, and
`content.deleted`. For posts `collection` is `posts`, and `board` and `number` take the
place of `slug`. Planned posts and posts whose last day is over are told as well, at most
ten seconds later. The public API itself is always exact.

When a board becomes public or private, a webhook tells it of each of its posts. No webhook
tells when administrators rename or move a board, give it another slug, or change its
categories. Read the boards again every few minutes, also if you wait for webhooks otherwise.
