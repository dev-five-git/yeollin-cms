'use client'

import { Box, Flex, Text, VStack } from '@devup-ui/react'
import { useQuery } from '@tanstack/react-query'
import { useState } from 'react'

import { Button } from '@/components/common/Button'
import { DayField } from '@/components/common/DayField'
import { FieldError } from '@/components/common/Field'
import {
  Modal,
  ModalActions,
  ModalBody,
  ModalGuard,
  useCloseModal,
} from '@/components/common/Modal'
import { RadioButton } from '@/components/common/RadioButton'
import { TextArea } from '@/components/common/TextArea'
import { daysBefore, todayAt } from '@/lib/days'
import { useLocale } from '@/lib/locale'
import { siteQuery } from '@/lib/site'
import { showToast } from '@/lib/toast'

import { request } from './api'
import type { MembersText } from './members-text'

const MOST_LETTERS = 200
const USUAL_DAYS = 30
const REASON = 'restrict-reason'
const PERIOD = 'restrict-period'
const UNTIL = 'restrict-until'

/** Keeps members from signing in. Figma: MB-03 (10:34011 and 292:151011). */
export function RestrictDialog({
  onClose,
  title,
  ...form
}: {
  ids: string[]
  /** Whom it is about, or who is left out. */
  note?: string
  onClose: () => void
  onDone: (restricted: number, skipped: number) => void
  text: MembersText
  title: string
}) {
  return (
    <Modal
      describedBy={form.note && 'restrict-note'}
      onClose={onClose}
      title={title}
    >
      <Form {...form} />
    </Modal>
  )
}

function Form({
  ids,
  note,
  onDone,
  text,
}: Omit<Parameters<typeof RestrictDialog>[0], 'onClose' | 'title'>) {
  const words = text.restrict
  const locale = useLocale()
  const close = useCloseModal()
  const today = todayAt(useQuery(siteQuery).data?.timeZone ?? 'Asia/Seoul')
  const [reason, setReason] = useState('')
  const [endless, setEndless] = useState(false)
  const [usual] = useState(() => daysBefore(today, -USUAL_DAYS))
  const [until, setUntil] = useState(usual)
  const [checked, setChecked] = useState(false)
  const [busy, setBusy] = useState(false)

  const errors = {
    reason: reason.trim() ? undefined : words.reasonMissing,
    until: endless
      ? undefined
      : !until
        ? words.untilMissing
        : until < today
          ? words.tooEarly
          : undefined,
  }

  const save = async () => {
    if (busy) return
    setChecked(true)
    if (errors.reason) return document.getElementById(REASON)?.focus()
    if (errors.until) {
      return document.querySelector<HTMLElement>(`#${UNTIL} input`)?.focus()
    }
    setBusy(true)
    try {
      const { restricted, skipped } = await request<{
        restricted: number
        skipped: number
      }>('/restrictions', 'POST', {
        ids,
        reason: reason.trim(),
        ...(endless ? { endless } : { until }),
      })
      onDone(restricted, skipped)
    } catch {
      showToast(words.failed, 'error')
      setBusy(false)
    }
  }

  const choice = (value: boolean, label: string) => (
    <Flex alignItems="center" minH={['44px', '20px']}>
      <RadioButton
        checked={endless === value}
        name={PERIOD}
        onChange={() => setEndless(value)}
        value={String(value)}
      >
        {label}
      </RadioButton>
    </Flex>
  )

  return (
    <>
      <ModalBody>
        {note && (
          <Text
            color="$text"
            id="restrict-note"
            overflowWrap="anywhere"
            typography="body"
            wordBreak="keep-all"
          >
            {note}
          </Text>
        )}
        <TextArea
          error={checked ? errors.reason : undefined}
          help={words.reasonHelp}
          id={REASON}
          label={words.reason}
          maxLength={MOST_LETTERS}
          onChange={setReason}
          placeholder={words.reasonExample}
          value={reason}
        />
        <VStack
          aria-describedby={`${PERIOD}-help`}
          aria-labelledby={`${PERIOD}-label`}
          gap={['4px', '10px']}
          role="radiogroup"
        >
          <VStack>
            <Text color="$title" id={`${PERIOD}-label`} typography="body600">
              {words.period}
            </Text>
            <Text
              color="$caption"
              id={`${PERIOD}-help`}
              typography="caption"
              wordBreak="keep-all"
            >
              {words.periodHelp}
            </Text>
          </VStack>
          <Flex alignItems="center" flexWrap="wrap" gap="4px 12px">
            {choice(false, words.until)}
            <Box id={UNTIL} w="200px">
              <DayField
                disabled={endless}
                invalid={checked && Boolean(errors.until)}
                label={words.until}
                locale={locale}
                min={today}
                onChange={setUntil}
                tooEarly={words.tooEarly}
                value={until}
              />
            </Box>
          </Flex>
          {checked && errors.until && (
            <FieldError id={UNTIL}>{errors.until}</FieldError>
          )}
          {choice(true, words.endless)}
        </VStack>
      </ModalBody>
      <ModalActions>
        <Button onClick={close} variant="secondary">
          {text.cancel}
        </Button>
        <Button
          aria-busy={busy}
          disabled={busy}
          onClick={() => void save()}
          variant="danger"
        >
          {words.confirm}
        </Button>
      </ModalActions>
      <ModalGuard changed={reason !== '' || endless || until !== usual} />
    </>
  )
}
