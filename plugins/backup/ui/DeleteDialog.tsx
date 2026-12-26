'use client'

import { Text } from '@devup-ui/react'
import { useQuery } from '@tanstack/react-query'
import { useState } from 'react'

import { NameList } from '@/components/common/NameList'
import { Question } from '@/components/common/Question'
import { ContentRequestError } from '@/lib/content'
import { showToast } from '@/lib/toast'

import { type Backup, request, roomQuery } from './api'
import type { BackupText } from './backup-text'
import { sizeOf } from './size'

/** Asks before a backup is gone, and tells what that brings. Figma: 340:194149. */
export function DeleteDialog({
  backup: { id, kind, madeAt, size },
  isLast,
  onClose,
  onDeleted,
  text,
  time,
}: {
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
      showToast(error?.body.code === 'BUSY' ? text.busy : words.failed, 'error')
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
