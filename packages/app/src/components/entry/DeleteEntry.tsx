'use client'

import { Text } from '@devup-ui/react'

import { NameList } from '@/components/common/NameList'
import { Question } from '@/components/common/Question'
import { useRestoreNote } from '@/components/common/restore-note'
import { useLocale } from '@/lib/locale'

import type { EntryText } from './entry-text'

/** Asks before deleting something that the site may show. */
export function DeleteEntry({
  busy,
  name,
  onClose,
  onConfirm,
  shown,
  shownFirst = false,
  text,
}: {
  busy: boolean
  name: string
  onClose: () => void
  onConfirm: () => void
  /** Whether the site shows it now. */
  shown: boolean
  /** Whether that matters more than how to get it back. */
  shownFirst?: boolean
  text: EntryText
}) {
  const { warning } = useRestoreNote(useLocale())
  return (
    <Question
      busy={busy}
      cancel={text.cancel}
      confirm={text.delete}
      danger
      onClose={onClose}
      onConfirm={onConfirm}
      title={text.deleteTitle}
    >
      <NameList more={String} names={[name]} />
      <Text color="$text" typography="body" wordBreak="keep-all">
        {(shownFirst
          ? [shown && text.deleteShown, warning]
          : [warning, shown && text.deleteShown]
        )
          .filter(Boolean)
          .join(' ')}
      </Text>
    </Question>
  )
}
