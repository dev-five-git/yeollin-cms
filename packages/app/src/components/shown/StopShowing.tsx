'use client'

import { Text } from '@devup-ui/react'

import { Question } from '@/components/common/Question'

import type { ShownText } from './shown-text'

/** Asks before the site stops showing something. Figma: 263:87893, 263:90527. */
export function StopShowing({
  busy,
  onClose,
  onConfirm,
  text,
}: {
  busy: boolean
  onClose: () => void
  onConfirm: () => void
  text: ShownText
}) {
  return (
    <Question
      busy={busy}
      cancel={text.cancel}
      confirm={text.stop}
      onClose={onClose}
      onConfirm={onConfirm}
      title={text.stopTitle}
    >
      <Text color="$text" typography="body" wordBreak="keep-all">
        {text.stopText}
      </Text>
    </Question>
  )
}
