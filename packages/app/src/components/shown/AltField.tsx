'use client'

import { TextField } from '@/components/common/TextField'
import { useAltRequired } from '@/lib/images'

import type { ShownText } from './shown-text'

/** The description for people who cannot see the image. */
export function AltField({
  error,
  hasImage,
  help,
  id,
  onChange,
  replaced,
  text,
  value,
}: {
  error?: string
  hasImage: boolean
  help?: string
  id: string
  onChange: (alt: string) => void
  /** Whether it was written for another image. */
  replaced: boolean
  text: ShownText
  value: string
}) {
  const required = useAltRequired()
  const warning = value.trim()
    ? replaced && text.alt.replaced
    : !required && hasImage && text.alt.warning
  return (
    <TextField
      error={error}
      help={help}
      id={id}
      label={text.alt.label}
      maxLength={240}
      onChange={(event) => onChange(event.target.value)}
      placeholder={text.alt.placeholder}
      value={value}
      warning={warning || undefined}
    />
  )
}
