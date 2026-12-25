# Mails

The `mail` plugin sends the mails of all plugins. Administrators connect a server for them,
change what they say, and see which were sent. Applications without the plugin send none, and
everything else works as before.

## The server

`/api/mail/settings` has the server and the sender. Any server that speaks SMTP will do: one of
your own, also in a private network, or that of a service.

| Setting | Meaning |
|---------|---------|
| `host`, `port` | Where the server is. |
| `security` | `startTls` encrypts before anything else is said, mostly on port 587, and fails if the server cannot. `tls` encrypts from the beginning, mostly on port 465. `none` does not encrypt, so only use it inside of your network. |
| `username`, `password` | The account. Without a username there is none. |
| `fromAddress`, `fromName` | The sender. Without a name it is the one of the site. |
| `replyTo` | Where answers go, if not to the sender. |
| `adminUrl` | Address of the admin. The server does not know it by itself, and links in mails lead there. |

Nobody can read the password again. Another host or username needs it anew, or else someone
could have it sent to a server of their own. The database has it encrypted, and it has to be
entered again once the server gets another `JWT_SECRET`: see
[Secrets in the database](deployment-and-security.md#secrets-in-the-database). Until then mails
fail with the reason `noPassword`.

`POST /api/mail/test` sends one mail at once, with settings or words that are not saved yet.

## What mails say

Plugins bring a template for each kind of mail, in English and Korean, which is sent until someone
changes it. From then on it is content: it needs a finished translation before the site can get
another default language. `/api/mail` has the templates with
the values that they can have, such as `{{form-name}}`. People may write the name of a value in
either language instead of its key. A text with an unknown value, or without one that the mail is
of no use without, cannot be saved.

A mail is in the language of its recipient if someone has finished the template in it and the
site shows the language. Otherwise it is in the default language, whatever the site does with
other content that has no translation. If nobody has written that one either, it is in English.

## What happens to a mail

Mails go out within seconds. If the server cannot be reached or wants to be asked later, they
are tried again after 1 minute, 10 minutes, and 1 hour. Then they have failed, as they have at
once if trying again is of no use, such as with an address that does not exist.

`POST /api/mail/messages/search` has the history of the last 90 days. Addresses are only shown in
part. The whole address finds the mails of someone, in all of the 90 days unless `days` says less; it is in
the body of the request, so that it does not end up in logs.

What a mail said is forgotten as soon as it is sent. That of a failed mail is kept for 7 days, in
which `POST /api/mail/messages/{id}/send` sends it again. Mails that were of use for some time
only, such as those with a link to choose a new password, cannot be sent again.

If the server stops while it hands over a mail, that one may go out twice.

## Forms

A form has up to 10 addresses in `notify`. They get a mail for every response, with its number and
a link to it, but not with what the visitor wrote.

Everyone who writes forms can choose the addresses, but only administrators have to do with the
server. `GET /api/mail-state` therefore tells everyone who is signed in whether mails can go out:
`ready`, `notSetUp`, `needsPassword`, or nothing if no plugin sends mails.

## Mails of your own plugin

See [Mails](plugin-authoring.md#mails).
