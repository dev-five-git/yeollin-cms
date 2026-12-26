# Inquiries

Visitors ask something on your site, and administrators answer by mail. Nobody has to be a member
for that.

## What people agree to

An inquiry has a name and an email, so everyone has to agree first. A new site has a text for it
from the beginning, with the period after which inquiries are erased. That text follows the period
until you write one of your own. From then on, change it yourself whenever you change the period.

You can write one language and leave the others. A language that lacks the short text or the details
shows both in the default language. As long as nobody has written that one, it shows the first text,
which is in English for people who do not read Korean. Once you have written the text of the default
language, it needs both parts. Each inquiry keeps the texts that the person agreed to.

## Answers

An answer goes out as a mail with the title of the inquiry, and without what the person wrote: with
a wrong address someone else reads it. The inquiry is done then. You can also save an answer and
send it later. All administrators see the same one.

- **Someone else was faster:** if another administrator has sent an answer in the meantime, yours
  is not sent. You see the other one first, and what you wrote stays.
- **The mail does not arrive:** the inquiry is open again, and the text is back in the editor. If
  you have written another answer since then, it follows the one that failed. Nothing goes out
  until you send it.
- **An earlier one failed:** you can send it again as it was, below its text. What you have saved
  stays, and so does the state of the inquiry as long as the last answer has not gone out either.

The history of mails has them as well. A mail that failed can go out again from there for 7 days,
and from the inquiry as long as that stays.

## How long inquiries stay

An inquiry goes some time after it is done, 3 years at first. The person has agreed to the period
that the site had when the inquiry came in, so that one counts, whatever you choose later. Another
period is for inquiries that come in after you save it. Those that came in while there was no
period get the next one that you choose, and keep it.

An inquiry that you open again has no day until it is done once more. When it goes, its files,
answers, notes, and mails go as well, and answers that have not gone out yet are not sent.

## The public API

| Request | Purpose |
|---------|---------|
| `GET /api/inquiries/public?locale=en` | The `consent` to show, with `label` and `details`. |
| `POST /api/inquiries/public/submit` | Send an inquiry. |
| `POST /api/inquiries/public/submit-files` | Send one with files. |
| `GET /api/inquiries/public/mine` | What the member who is signed in has asked, with the answers. |

```json
{
  "name": "Sky Lark",
  "email": "visitor@example.com",
  "title": "Opening hours",
  "body": "Are you open on Sunday?",
  "agreed": true,
  "locale": "en"
}
```

Everything but `locale` is needed. The answer goes out in that language. `INVALID_FIELDS` has
everything that is wrong in `problems`: `missing`, `tooLong`, or `format`.

With files, send `multipart/form-data`. The first part is `inquiry` with the JSON from above, and
every other part is a file called `files`. An inquiry takes 3 files in the formats of the media
library, each with up to 10 MB, and 20 MB together.

- **A site takes 100 inquiries within an hour, and 500 MB of files.** After that the answer is
  `429`. Ask people to try again later, and keep what they have written. Nobody can change these
  numbers, so put a limit for each visitor in front of the API if you expect abuse.
- **Send an `Idempotency-Key`**, a random one for every form that someone opens. If only the answer
  gets lost and the same inquiry comes again, it counts once. Another text or another file makes a
  new inquiry.

### Members

Send the token of a session as `Authorization: Bearer …`, and the inquiry belongs to the member.
`401` with the code `SIGNED_OUT` means that the session is over and that nothing was received:
the person would look for the inquiry in vain otherwise.

- Keep what the person has written.
- Offer both to sign in again and to send it without signing in. People who are restricted cannot
  sign in, and may want to ask why.
- For the latter, send the same again without `Authorization`. Say that the answer comes by mail
  only.

`GET /mine` needs the token. An answer is there as soon as an administrator sends it, also if the
mail does not arrive. Images in it refer to the media library, as in the content of the site.
