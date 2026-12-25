'use client'

import { VStack } from '@devup-ui/react'
import { useQuery } from '@tanstack/react-query'

import { Alert } from '@/components/common/Alert'
import { TextArea } from '@/components/common/TextArea'
import { mailStateQuery } from '@/lib/mail-state'
import { useCurrentUser } from '@/lib/session'

import type { FormText } from './form-text'

/** Who gets a mail when a response comes in. Figma: 280:126222 and 280:126234. */
export function NotifyField({
  error,
  onChange,
  text,
  value,
}: {
  error?: string
  onChange: (notify: string) => void
  text: FormText
  value: string
}) {
  const state = useQuery(mailStateQuery).data
  const isAdmin = useCurrentUser()?.role === 'admin'
  // Without a plugin that sends mails nobody would ever get one.
  if (!state) return null
  const words = text.notify
  return (
    <VStack gap="8px">
      <TextArea
        error={error}
        help={words.help}
        id="form-notify"
        label={words.label}
        onChange={onChange}
        value={value}
      />
      {state !== 'ready' && (
        <Alert
          description={isAdmin ? words.forAdmins[state] : words.forOthers.text}
          title={isAdmin ? words[state] : words.forOthers[state]}
          tone="warning"
        />
      )}
    </VStack>
  )
}
