'use client'

import { Alert } from '@/components/common/Alert'
import { useLocale } from '@/lib/locale'

import type { Aftermath } from './api'
import type { BackupText } from './backup-text'

/** What someone should know after a restore. Figma: 344:203103, 344:203581, and 344:204108. */
export function RestoreAlerts({
  aftermaths,
  isApart,
  text: { aftermath: words },
}: {
  aftermaths: Aftermath[]
  /** Whether the backups are on another disk. */
  isApart: boolean
  text: BackupText
}) {
  const locale = useLocale()
  return aftermaths.map(({ advice, lost, state, until }, index) => {
    const what = lost.map((own) => own[locale])
    const about = {
      gone: () => [
        what.length > 0 ? words.gone.text(what) : words.gone.nothingLost,
      ],
      kept: () => [words.kept.text(what, until ?? undefined)],
      waits: () => [
        what.length > 0 && words.waits.lost(what),
        words.waits.text(isApart, until ?? ''),
      ],
    }[state]()
    const title =
      state === 'gone' && what.length === 0
        ? words.gone.titleOfBackup
        : words[state].title
    return (
      <Alert
        // Two restores of one day may leave the same behind.
        key={`${state}-${index}`}
        description={[...about, ...advice.map((own) => own[locale])]
          .filter(Boolean)
          .join(' ')}
        title={title}
        tone={state === 'gone' ? 'error' : 'warning'}
      />
    )
  })
}
