'use client'

import { Text } from '@devup-ui/react'
import { useQuery } from '@tanstack/react-query'
import { useState } from 'react'

import { Alert } from '@/components/common/Alert'
import { NameList } from '@/components/common/NameList'
import { Question } from '@/components/common/Question'
import { ContentRequestError } from '@/lib/content'
import { useLocale } from '@/lib/locale'
import { showToast } from '@/lib/toast'

import { type Aftermath, type Backup, request, roomQuery } from './api'
import type { BackupText } from './backup-text'
import { refusalOf } from './refusal'
import { sizeOf } from './size'

/** Asks before a backup is gone, and tells what that brings. Figma: 340:194149, and
 * 351:204971 with records that are nowhere else. */
export function DeleteDialog({
  aftermath,
  backup: { id, kind, madeAt, size },
  isLast,
  onClose,
  onDeleted,
  text,
  time,
}: {
  /** Of the restore that this backup is from, if it has records that the site lacks. */
  aftermath?: Aftermath
  backup: Backup
  /** Whether no other one is left. */
  isLast: boolean
  onClose: () => void
  /** Whether it was this time. The night or someone else may have been faster. */
  onDeleted: (isNew: boolean) => void
  text: BackupText
  time: (moment: string) => string
}) {
  const words = text.delete
  const locale = useLocale()
  const frees = useQuery(roomQuery(id)).data?.frees
  const [busy, setBusy] = useState(false)

  const remove = async () => {
    if (busy) return
    setBusy(true)
    try {
      await request(`/${id}`, 'DELETE')
      onClose()
      onDeleted(true)
    } catch (cause) {
      const error = cause instanceof ContentRequestError ? cause : undefined
      if (error?.status === 404) {
        onClose()
        return onDeleted(false)
      }
      showToast(refusalOf(cause, text) ?? words.failed, 'error')
      setBusy(false)
    }
  }

  return (
    <Question
      busy={busy}
      cancel={text.cancel}
      confirm={words.confirm}
      danger
      onClose={onClose}
      onConfirm={() => void remove()}
      title={words.title}
    >
      <NameList
        more={String}
        names={[[time(madeAt), text.kinds[kind], sizeOf(size)].join(' · ')]}
      />
      {aftermath && (
        <Alert
          description={[
            words.onlyHere.what(aftermath.lost.map((own) => own[locale])),
            aftermath.state === 'damaged'
              ? words.onlyHere.damaged
              : words.onlyHere.download,
            ...aftermath.adviceOnDeleting.map((own) => own[locale]),
          ].join(' ')}
          title={words.onlyHere.title}
          tone="warning"
        />
      )}
      <Text color="$text" typography="body" wordBreak="keep-all">
        {[
          isLast && words.last,
          words.note,
          frees !== undefined && words.room(frees),
          frees !== undefined &&
            frees < size &&
            (isLast ? words.sharedWithSite : words.shared),
        ]
          .filter(Boolean)
          .join(' ')}
      </Text>
    </Question>
  )
}
