import { Alert } from '@/components/common/Alert'

import type { BackupState } from './api'
import type { BackupText } from './backup-text'
import { RestoreAlerts } from './RestoreAlerts'

/** What someone has to know or do. Figma: 56:38095, 340:193421, 340:193603, 340:199179,
 * 340:200343, and 340:201851. */
export function BackupAlerts({
  data: {
    aftermaths,
    backups,
    failed,
    failedRestore,
    folder,
    lastSuccessAt,
    work,
  },
  text,
  time,
}: {
  data: BackupState
  text: BackupText
  time: (moment: string) => string
}) {
  const last = lastSuccessAt ? time(lastSuccessAt) : undefined
  const isUseless =
    backups.length > 0 && backups.every(({ isDamaged }) => isDamaged)

  const whyFailed = ({ reason, room }: NonNullable<typeof failed>) => {
    if (room) {
      return [
        `${text.room.title[room.disk]}.`,
        text.room.amountsInText(room),
        text.room.enlarge[room.disk],
        room.frees !== null && text.room.frees(room.frees),
      ]
    }
    if (reason === 'noRoom') return [text.failed.again.noRoom]
    if (reason === 'other') return [text.failed.again.other]
    return [text.failed.again.folder]
  }

  return (
    <>
      {work === 'making' && (
        <Alert
          description={text.make.going.text}
          title={text.make.going.title}
          tone="info"
        />
      )}
      <RestoreAlerts
        aftermaths={aftermaths.filter(({ state }) => state !== 'waits')}
        isApart={folder.isApart}
        text={text}
      />
      {failedRestore && (
        <Alert
          description={text.restoreFailed[failedRestore]}
          title={text.restoreFailed.title}
          tone="error"
        />
      )}
      {isUseless && (
        <Alert
          description={text.none.text}
          title={text.none.title}
          tone="error"
        />
      )}
      {folder.state !== 'ready' ? (
        <Alert
          description={[
            folder.state === 'ofAnother'
              ? text.folder.ofAnother.text
              : text.folder[folder.state].text(folder.path),
            failed && text.folder.counted(failed.count, last),
          ]
            .filter(Boolean)
            .join(' ')}
          title={text.folder[folder.state].title}
          tone="error"
        />
      ) : (
        failed && (
          <Alert
            description={[text.failed.last(last), ...whyFailed(failed)]
              .filter(Boolean)
              .join(' ')}
            title={text.failed.title(failed.count)}
            tone="error"
          />
        )
      )}
      <RestoreAlerts
        aftermaths={aftermaths.filter(({ state }) => state === 'waits')}
        isApart={folder.isApart}
        text={text}
      />
    </>
  )
}
