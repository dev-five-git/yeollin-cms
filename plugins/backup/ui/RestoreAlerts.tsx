'use client'

import { Alert } from '@/components/common/Alert'
import { useLocale } from '@/lib/locale'

import type { Aftermath, BackupState } from './api'
import type { BackupText } from './backup-text'

/** What someone should know after a restore. Figma: 344:203103, 344:203581, 344:204108, and
 * 361:207852. */
export function RestoreAlerts({
  aftermaths,
  folder,
  text: { aftermath: words },
}: {
  aftermaths: Aftermath[]
  folder: BackupState['folder']
  text: BackupText
}) {
  const locale = useLocale()
  return aftermaths.map(({ advice, lost, state, until }, index) => {
    const what = lost.map((own) => own[locale])
    const about = {
      damaged: () => [words.damaged(what)],
      gone: () => [
        what.length > 0 ? words.gone.text(what) : words.gone.nothingLost,
      ],
      kept: () => [words.kept.text(what, until ?? undefined)],
      waits: () => [
        what.length > 0 && words.waits.lost(what),
        // Another alert says what is wrong with the folder.
        folder.state === 'ready'
          ? words.waits.text(folder.isApart, until ?? '')
          : words.waits.noFolder(until ?? ''),
      ],
    }[state]()
    const isGone = state === 'gone' || state === 'damaged'
    const title =
      isGone && what.length === 0
        ? words.gone.titleOfBackup
        : words[isGone ? 'gone' : state].title
    return (
      <Alert
        // Two restores of one day may leave the same behind.
        key={`${state}-${index}`}
        description={[...about, ...advice.map((own) => own[locale])]
          .filter(Boolean)
          .join(' ')}
        title={title}
        tone={isGone ? 'error' : 'warning'}
      />
    )
  })
}
