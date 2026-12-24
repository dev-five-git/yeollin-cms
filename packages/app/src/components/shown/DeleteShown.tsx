'use client'

import { Text } from '@devup-ui/react'

import { NameList } from '@/components/common/NameList'
import { Question } from '@/components/common/Question'
import { useRestoreNote } from '@/components/common/restore-note'
import { useLocale } from '@/lib/locale'

import type { ShownText } from './shown-text'

/** Asks before deleting something that the site shows for some days. */
export function DeleteShown({
  busy,
  name,
  onClose,
  onConfirm,
  shown,
  text,
}: {
  busy: boolean
  name: string
  onClose: () => void
  onConfirm: () => void
  /** Whether the site shows it now. */
  shown: boolean
  text: ShownText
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
        {shown ? `${warning} ${text.deleteShown}` : warning}
      </Text>
    </Question>
  )
}
