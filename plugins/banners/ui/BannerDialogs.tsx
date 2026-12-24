'use client'

import { Text } from '@devup-ui/react'

import { NameList } from '@/components/common/NameList'
import { Question } from '@/components/common/Question'
import { useKeepsDeleted } from '@/components/layout/build-context'

import type { BannersText } from './banners-text'

/** Figma: 263:87893. */
export function StopBanner({
  busy,
  onClose,
  onConfirm,
  text,
}: {
  busy: boolean
  onClose: () => void
  onConfirm: () => void
  text: BannersText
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

export function DeleteBanner({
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
  text: BannersText
}) {
  const { gone, kept, shown: seen } = text.deleteText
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
        {[useKeepsDeleted() ? kept : gone, ...(shown ? [seen] : [])].join(' ')}
      </Text>
    </Question>
  )
}
