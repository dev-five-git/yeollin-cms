'use client'

import { Box, Flex, VStack } from '@devup-ui/react'
import { type FormEvent, useState } from 'react'

import { Button } from '@/components/common/Button'
import { FieldError } from '@/components/common/Field'
import { InfoRow } from '@/components/common/InfoTable'
import { LeaveGuard } from '@/components/common/LeaveGuard'
import { TextInput } from '@/components/common/TextField'
import { useEarlyForm } from '@/lib/early-form'
import { secretForm } from '@/lib/secret-form'
import { useRename } from '@/lib/session'
import { showToast } from '@/lib/toast'

import type { accountText } from './account-text'

const ID = 'my-name'

/** The one thing about themselves that people can change here. Figma: 238:75743. */
export function NameRow({
  name,
  text,
}: {
  /** As it is saved. Empty for accounts from before names were asked for. */
  name: string
  text: ReturnType<typeof accountText>['info']
}) {
  const rename = useRename()
  const [typed, setTyped] = useState<string>()
  const [refused, setRefused] = useState(false)
  const [saving, setSaving] = useState(false)
  const form = useEarlyForm((_, before) => setTyped(before))
  const value = typed ?? name
  // The saved name may only come after someone has pressed the button.
  const empty = refused && !value.trim()

  const save = async (event: FormEvent) => {
    event.preventDefault()
    if (saving) return
    const next = value.trim()
    if (!next) {
      setRefused(true)
      document.getElementById(ID)?.focus()
      return
    }
    setSaving(true)
    try {
      await rename(next)
      // Unless someone went on typing in the meantime.
      setTyped((now) => (now === typed ? undefined : now))
      showToast(text.renamed)
    } catch {
      showToast(text.saveFailed, 'error')
    }
    setSaving(false)
  }

  return (
    <InfoRow control={ID} label={text.name}>
      {value.trim() !== name && <LeaveGuard />}
      <VStack
        {...secretForm}
        ref={form}
        as="form"
        gap="8px"
        noValidate
        onSubmit={save}
        w="100%"
      >
        <Flex gap={['8px', '12px']}>
          <Box flex="1" maxW="480px" minW="0">
            <TextInput
              aria-describedby={empty ? `${ID}-error` : undefined}
              autoComplete="name"
              id={ID}
              invalid={empty}
              maxLength={50}
              name="name"
              onChange={({ currentTarget }) => {
                setTyped(currentTarget.value)
                setRefused(false)
              }}
              placeholder={text.namePlaceholder}
              value={value}
            />
          </Box>
          <Button
            aria-busy={saving}
            disabled={saving}
            type="submit"
            variant="secondary"
          >
            {text.save}
          </Button>
        </Flex>
        {empty && <FieldError id={ID}>{text.nameEmpty}</FieldError>}
      </VStack>
    </InfoRow>
  )
}
