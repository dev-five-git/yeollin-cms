# Backups

The `backup` plugin copies the database together with all uploaded files, and can put a site back to
such a copy. Administrators with the role `admin` use it at `/backup`. A backup has the personal data
of everyone, so nobody else gets to see it.

## When there is one, and how long it stays

- **Every night at four**, by the clocks of the site, after [personal data](disposal.md) that is over
  has gone at three. A server that was off then does both once it is on again, in the same order. If
  something cannot be erased, the backup waits for it for an hour at most.
- Whenever an administrator presses *Back up now*.
- **Right before a restore**, of what the site has until then.

The latest 14 automatic backups stay. That can be 7 or 30 too. **No backup stays for more than 30
days**, because it still has what was erased since. Two things come before that:

- An old backup goes after the automatic one of that night. If automatic backups keep failing, the
  latest one that works stays until there is a newer one, however old it is.
- Without automatic backups everything goes after 30 days, also the last one.

The page and the dashboard say when automatic backups fail, how often since the last one that worked,
and why.

Files that have not changed are only stored once, whatever the number of backups, so one more takes up
little more than the database. A file goes with the last backup that has it. The size in the list is
that of the whole backup, as someone would download it.

The database has to be a file that the application opens with `with_database_url`, as SQLite does. The
page does not work with a connection of your own.

Every new backup also looks at the ones before. One whose files are not what they were is marked as
damaged, and nobody can restore or download it. If the site still has the file, the backup is repaired
instead.

## Where backups are

In `backups/` below the storage root, unless you set another folder:

| Variable | Purpose |
|----------|---------|
| `YEOLLIN_BACKUP_DIR` | Folder for the backups. |

**Beside the site, they are lost together with its disk.** Set a folder on another disk, or download a
backup now and then. If a whole server can be lost, only a copy elsewhere helps.

- The server creates the folder so that only its own account can read it. If you create it yourself,
  do the same with `chmod 700`, and make it the folder of that account with `chown`. Without the rights
  there are no backups, and the page says so. The same goes for a folder that is read-only, such as one
  that `ReadWritePaths` of a systemd unit with `ProtectSystem=strict` does not name.
- **If the folder becomes read-only later, the backups in it can still be downloaded.** Linux does that
  to a disk with errors, so get them off it. Nobody can make or delete a backup until the server can
  write to the folder again, nor restore one on the page, as there would be no backup of what the site
  has now. `backup restore` still works, and says so before it does anything: what the site had then
  stays on the server, and becomes a backup once the server can write to the folder. If the disk cannot
  be saved, set `YEOLLIN_BACKUP_DIR` to another folder and start the server again. It makes that backup
  there.
- **When you choose another folder, move the old backups there or delete them.** They are not in the
  list anymore, and nothing deletes them after 30 days, although they have what was erased since.
- The server leaves a mark in the folder. If the mark is gone, such as when the disk is not mounted,
  the server does not write to the empty folder below it. It says so on the page, and the automatic
  backup fails.
- **Every server needs a folder of its own**, as each one deletes old backups. A server does not touch
  a folder with the mark of another one.

The disk of the site always keeps 1 GB free, as a full one would stop the site too. A backup or a
restore that needs more than there is does not begin.

## Going back to a backup

Choose *Restore* on the page. It checks the backup first and tells what it means:

- All data and files are those of the backup. What the site had until then stays as a backup of its
  own for 30 days.
- **The server starts again by itself.** The admin and the public API stop until that is done, so choose
  a time with few visitors.
- Everyone has to sign in again, members too. Accounts, passwords, and roles of administrators are
  those of the backup: **check that nobody is back who should not be.** So are the passwords and
  restrictions of members: restrict those again whom you restricted since.
- Members who have left or were erased since, and responses and inquiries that were deleted, do not
  come back. The server lists them beside the database. **It only knows its own**, so if another server
  has made the backup, the page says that they may come back.
- Mails and webhooks that waited at that time are not sent again. Their history says so.
- **What happened since then stays on record.** The activity log, the list of erased data, and consent
  that members have withdrawn come over from what the site had. Nobody hears of them again. If that
  does not work, such as if the database was damaged, the restore goes on, and the page says what is
  missing and what to do about it. If only the backup from right before the restore has these records,
  the page says so before someone deletes it.

What the site had until then becomes a backup as soon as the restore is over. **If the disk for backups
is full or gone, the server tries again every minute**, and nobody can go back to another backup until
then, as that would delete it. After 30 days it goes, whether it has a backup or not. If nobody can read
it, there is nothing to wait for. A server that has not taken over a folder yet does not wait either.

If the site does not start with the backup, the server takes everything back and says so on the page.

It is not possible if the backup is damaged, if a newer version of the application has made it, or if
there is not enough room. What counts as newer are the migrations of the framework and of the plugins
that the application has.

**This works on Linux**, which is what Yeollin CMS is made and tested for. The server puts a new process
in the place of its own, with the same ID, so systemd and Docker do not notice. If you have replaced the
binary for an upgrade and not started it yet, the old version goes on until you do. On Windows the page
cannot restore a backup.

### Another `JWT_SECRET`

The secrets in the database can only be read with the `JWT_SECRET` of the time of the backup. If you
know that one, set it before you restore. Otherwise the page tells what stops working: people enter the
password for mails, the signing secrets of webhooks, and the keys of social sign-in again, and
administrators sign in with a recovery code instead of their app and connect it again. A backup never
has `JWT_SECRET` itself.

### Plugins that are not there

A backup may have data of plugins that this application does not have. It stays in the database, but
nobody sees it, and nothing in it is erased once its period is over. If that is personal data, restore
the backup with an application that has the plugin. What was erased since goes once the plugin is back.

## On the server

These commands also work if the site does not start. **Run them as the account of the server, in its
working directory, and with its environment**: `JWT_SECRET`, `YEOLLIN_STORAGE_DIR`, and
`YEOLLIN_BACKUP_DIR`.

| Command | Purpose |
|---------|---------|
| `<app> backup list` | The backups with their IDs. |
| `<app> backup restore <file or ID>` | What going back to it means. With `--yes` it gets everything ready, and the server goes back to it if it starts again **within a day**. After that the site stays as it is. It refuses as long as what the site had before the last restore has no backup. |
| `<app> backup use-folder` | How many backups of another server the folder has, and of when the latest is. With `--yes` this server takes the folder over. |

### Moving to another server

1. Set the same `JWT_SECRET` on the new server, and start it once.
2. **Make a new backup on the old server right before you move**, and download it. Nobody on the new
   server knows what was erased after it was made, and that would come back.
3. Copy the file to the new server and run `<app> backup restore site.tar --yes` there.
4. Start the new server again, and sign in with an account of the old one.

The downloaded file is a plain tar with `backup.json`, `db.sqlite`, and `files/`. It does not go away by
itself, so delete it once you are done.

### After a server broke

If the backups were on another disk, connect it to the new server, set `YEOLLIN_BACKUP_DIR` and the old
`JWT_SECRET`, and start the server once. The page says that the folder is of another server.

**Go back to a backup first, and take over the folder after that:**

```bash
./example-app backup list
./example-app backup restore 6f1c... --yes
# Start the server again, and look whether everything is there.
./example-app backup use-folder --yes
```

The other way round, the next automatic backup would have what the new server has, which is nothing. As
it worked, backups that are older than 30 days would be deleted right after it: all of them, if the old
server broke more than a month ago. Until the folder is taken over, this server makes no backups.

The same goes for a site whose database is damaged so that it does not start: `backup list` and
`backup restore` do not need it.

## API

At `/api/backup`, for administrators only. Everything that can take minutes goes on in the server, so
ask again how far it is.

| Request | Purpose |
|---------|---------|
| `GET /` | All backups, the latest first, with `goesOn` and `isDamaged`; the settings; `failed` automatic backups with the reason; the `folder`, whose `state` is `refused` if the server cannot write to it, with `isReadable` if `backups` has what is there; and what the server is doing as `work`. |
| `POST /` | Make one. Answers with `room` if there is not enough. `BUSY` while the server is at another one, `FOLDER_MISSING`, `FOLDER_OF_ANOTHER`, or `FOLDER_REFUSED`. Deleting and restoring answer the same. |
| `PATCH /settings` | `automatic`, and how many to `keep`: 7, 14, or 30. |
| `GET /{id}/room` | How much becomes free without it. |
| `DELETE /{id}` | Delete one. |
| `POST /downloads/{id}` | Give a `reason`, `move`, `keep`, or `other` with `reasonDetail`, for the activity log. Answers with an `address` that works once, within five minutes. |
| `POST /restores/{id}/check` | Whether a restore is possible, and what it means. Ask again while `state` is `checking`. |
| `POST /restores/{id}` | Go back to it. |

`GET /api/restore` tells everyone how far a restore is. Until it is over, every other request below
`/api` answers `503 RESTORING`.
