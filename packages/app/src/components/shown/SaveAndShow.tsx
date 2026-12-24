'use client'

import { Text } from '@devup-ui/react'

import { Question } from '@/components/common/Question'

import type { ShownText } from './shown-text'

/** Asks whoever shows something again without having saved it. Figma: 263:93866. */
export function SaveAndShow({
  onClose,
  onConfirm,
  planned,
  text,
}: {
  onClose: () => void
  onConfirm: () => void
  /** Whether its first day is still to come. */
  planned: boolean
  text: ShownText
}) {
  const words = text.saveAndShow
  return (
    <Question
      cancel={text.cancel}
      confirm={words.confirm}
      onClose={onClose}
      onConfirm={onConfirm}
      title={words.title}
    >
      <Text color="$text" typography="body" wordBreak="keep-all">
        {words.unsaved} {planned ? words.planned : text.period.now}
      </Text>
    </Question>
  )
}
