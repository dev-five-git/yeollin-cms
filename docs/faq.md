# Frequent questions on your site

Administrators write the questions that visitors ask again and again in the CMS, with
their answers, and put them into categories and in order. Your site gets all public ones at
once. It needs no account.

```http
GET /api/faq/public?locale=en
```

`locale` is a language code. The default language when left out.

```json
{
  "categories": [{ "id": "5f0a…", "name": "Visiting" }],
  "questions": [
    {
      "id": "8c1d…",
      "categoryId": "5f0a…",
      "question": "Is there an admission fee?",
      "answer": { "html": "<p>The permanent exhibition is free.</p>" },
      "locale": "en",
      "translated": true
    }
  ]
}
```

- **Order.** Both lists are in the order that administrators chose. Questions come by
  category, and those without one, whose `categoryId` is `null`, come last.
- **Categories.** One can be without a public question. If there are none at all, show the
  questions as one list. A category without a name in the language comes with the one of the
  default language.
- **Answer.** `answer.html` only has the formats of the editor and is safe to put on a page.
  Its images refer to files as `media:<id>`, which `/api/media/file?reference=media:<id>`
  serves.
- **Languages.** Without a finished translation, the question comes in the default language
  with `"translated": false`. If the site is set to leave missing translations empty, it is
  left out.

There are no pages, so your site can search and filter by itself.

If your site keeps answers, ask again at least every few minutes, or let a webhook tell
you.

## Webhooks

Questions send the events of content, with `"collection": "faq"`: `content.published` when
a question becomes public, `content.unpublished` when it becomes private, and
`content.updated` and `content.deleted` while it is public. `content.updated` also comes when
someone moves a question up or down or to another category.

No webhook tells when administrators rename, move, or delete a category. Read the questions
again every few minutes, also if you wait for webhooks otherwise.
