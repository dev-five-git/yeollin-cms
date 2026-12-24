'use client'

import { Text } from '@devup-ui/react'

import { NameList } from '@/components/common/NameList'
import { Question } from '@/components/common/Question'
import { useRestoreNote } from '@/components/common/restore-note'
import { useLocale } from '@/lib/locale'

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

/** Figma: 263:93866. */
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
  text: BannersText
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
