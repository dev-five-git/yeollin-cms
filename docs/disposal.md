# Erasing personal data

Personal data should not stay longer than people were told. Every kind of it has a period, and what
is over goes at three at night, by the clocks of the site. A server that was off then erases it once
it is on again.

Plugins with personal data do this by themselves, with or without the `disposal` plugin. That one
lets administrators choose the periods, see what comes, and erase something before its day. Until
someone chooses another one, every kind has the period that it begins with:

| Kind | Counts from | Begins with |
|------|-------------|-------------|
| `members` | The day on which someone leaves | At once |
| `forms` | The day on which a response comes in | Never by itself |

**Periods that administrators have chosen stay when you take the plugin out**, and data still goes by
them. Choose the ones that you want before that. A form shows the period of the site then as well.

## Choosing a period

Only administrators with the role `admin` use the screen at `/disposal` and `/api/disposal`.

| Request | Purpose |
|---------|---------|
| `GET /periods` | Every kind of the installed plugins with its `months`: 0 means at once, and nothing that it stays until someone erases it. `exceptions` has how much of it has another period of its own, such as forms. The rest are words for the screen. |
| `PATCH /periods` | Choose 1, 3, 6, 12, 36, or 60 months. 0 is only for a kind with `atOnce`, and nothing only for the others (`UNKNOWN_PERIOD`). |
| `GET /outlook?kind=&months=` | What that would change, to tell before someone saves it: how many are `planned` and keep their day, and how many are `overdue` and would go the next night. |
| `GET /upcoming` | What goes when, soonest first. Names are masked. `warning` is what to tell before someone erases a line. |
| `POST /erase` | Erase a line of that now, with a `reason`: `request`, `unneeded`, or `other` with a `detail`. Send `until` back as the line has it, so that nothing goes that nobody has seen. `GONE_ALREADY` means that someone or the night was faster. |
| `GET /history` | What was erased, latest first. |

**A day that is set stays**, whatever someone chooses later, because people were told the period
before. A new period is for what begins to count from then on, and for what has no day yet.

A form can have a period of its own, which has to fit what its visitors agree to. Then a new period
of the site does not count for its responses. See [Forms](forms.md#how-long-responses-stay).

What is over by then does not go at once but the next night, and the answer of `outlook` has told how
many that are.

Nothing goes before its time is over. The day on which it begins to count does not count itself, and
data goes in the night after the last day:

- From January 15, a month is over with February 15. The data goes on February 16.
- A month without such a day is over with its last one. From January 30, a month is over with
  February 28, and the data goes on March 1.
- What begins on the last day of a month ends on one. From February 28, a month is over with March 31,
  and the data goes on April 1.

## The history

It tells the kind as it was called then, how many, when, why, and who did it, but never whose data it was. Nobody can
delete it. Tell administrators to leave names and contacts out of `detail`.

- People who leave a site that keeps nothing are one entry for each day.
- Someone whose membership an administrator has ended is an entry with that administrator.
- What goes at night is one entry for the night.

The name of a deleted administrator goes when the activity log forgets it. The entry then has no
`actor`, but `byItself` is still `false`.

## After restoring a backup

A backup still has what was erased since. The server lists that beside the database, and erases it
again right after a restore. Backups go after 30 days, and with them the last copy. See
[Backups](backup.md).

To have such data in a plugin of your own, see
[Personal data that goes one day](plugin-authoring.md#personal-data-that-goes-one-day).
