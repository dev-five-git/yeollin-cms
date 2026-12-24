'use client'

import { Flex } from '@devup-ui/react'

import { LabeledCheckbox } from '@/components/common/LabeledCheckbox'
import { TextField } from '@/components/common/TextField'

import type { ShownText } from './shown-text'

interface Linked {
  link: string
  newWindow: boolean
}

/** Where the image leads. */
export function LinkFields({
  error,
  id,
  onChange,
  optional,
  placeholder,
  text,
  value: { link, newWindow },
}: {
  error?: string
  id: string
  onChange: (next: Partial<Linked>) => void
  /** Said next to the label. */
  optional?: string
  placeholder: string
  text: ShownText
  value: Linked
}) {
  return (
    <>
      <TextField
        autoCapitalize="none"
        autoComplete="off"
        error={error}
        id={id}
        inputMode="url"
        label={text.link.label}
        maxLength={2000}
        onChange={(event) => onChange({ link: event.target.value.trim() })}
        optional={optional}
        placeholder={placeholder}
        spellCheck={false}
        value={link}
      />
      <Flex>
        <LabeledCheckbox
          checked={newWindow}
          onChange={(checked) => onChange({ newWindow: checked })}
        >
          {text.link.newWindow}
        </LabeledCheckbox>
      </Flex>
    </>
  )
}
