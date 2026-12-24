'use client'

import { Box, Button as Plain, Flex } from '@devup-ui/react'
import { CopyIcon } from '@phosphor-icons/react/dist/ssr/Copy'
import { EyeIcon } from '@phosphor-icons/react/dist/ssr/Eye'
import { EyeSlashIcon } from '@phosphor-icons/react/dist/ssr/EyeSlash'
import { type ReactNode, useState } from 'react'

import { Button } from '@/components/common/Button'
import { describedBy, Field } from '@/components/common/Field'
import { TextInput } from '@/components/common/TextField'
import { copyText } from '@/lib/clipboard'

import { FIELDS, newSecret } from './webhook-draft'
import type { WebhooksText } from './webhooks-text'

function InnerButton({
  children,
  label,
  onClick,
}: {
  children: ReactNode
  label: string
  onClick: () => void
}) {
  return (
    <Plain
      _focusVisible={{ boxShadow: '0 0 0 2px $primary', outline: 'none' }}
      _hover={{ color: '$text' }}
      alignItems="center"
      aria-label={label}
      bg="transparent"
      border="none"
      borderRadius="4px"
      boxSize="24px"
      color="$caption"
      cursor="pointer"
      display="inline-flex"
      flexShrink={0}
      justifyContent="center"
      onClick={onClick}
      p="0"
      type="button"
    >
      {children}
    </Plain>
  )
}

/** Typed, or made up here. Nobody can read it again once it is saved. */
export function SecretField({
  error,
  onChange,
  placeholder,
  text,
  value,
}: {
  error?: string
  onChange: (secret: string) => void
  /** What an empty field means, for a webhook that has a secret already. */
  placeholder?: string
  text: WebhooksText
  value: string
}) {
  const words = text.dialog
  const [visible, setVisible] = useState(false)
  const field = {
    error,
    id: FIELDS.SECRET_INVALID,
    label: words.secret,
    note: error ? undefined : words.secretHelp,
  }
  const Icon = visible ? EyeSlashIcon : EyeIcon
  return (
    <Field {...field}>
      <Flex gap="8px">
        <Box flex="1" minW="0">
          <TextInput
            aria-describedby={describedBy(field)}
            autoComplete="off"
            id={field.id}
            invalid={Boolean(error)}
            maxLength={512}
            onChange={({ currentTarget }) => onChange(currentTarget.value)}
            placeholder={placeholder}
            spellCheck={false}
            trailing={
              value && (
                <Flex flexShrink={0} gap="4px" mr="-2px">
                  {visible && (
                    <InnerButton
                      label={words.copy}
                      onClick={() =>
                        void copyText(value, words.copied, words.copyFailed)
                      }
                    >
                      <CopyIcon aria-hidden="true" size={20} />
                    </InnerButton>
                  )}
                  <InnerButton
                    label={visible ? words.hideSecret : words.showSecret}
                    onClick={() => setVisible(!visible)}
                  >
                    <Icon aria-hidden="true" size={20} />
                  </InnerButton>
                </Flex>
              )
            }
            type={visible ? 'text' : 'password'}
            value={value}
          />
        </Box>
        <Button
          onClick={() => {
            onChange(newSecret())
            // It has to get to the receiver somehow.
            setVisible(true)
          }}
          variant="secondary"
        >
          {words.generate}
        </Button>
      </Flex>
    </Field>
  )
}
