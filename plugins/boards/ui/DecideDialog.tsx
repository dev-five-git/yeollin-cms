'use client'

import { Text, VStack } from '@devup-ui/react'
import { type FormEvent, useState } from 'react'

import { Alert } from '@/components/common/Alert'
import { Button } from '@/components/common/Button'
import { Modal, ModalActions, useCloseModal } from '@/components/common/Modal'
import { TextArea } from '@/components/common/TextArea'

import type { ApprovalsText } from './approvals-text'
import { isLate, isOver } from './review-facts'
import type { Review } from './reviews-api'

const REASON = 'reject-reason'
/** How many a dialog names. */
const NAMED = 3
const MOST_LETTERS = 500

interface DecideDialogProps {
  busy: boolean
  /** Its title, board, and who has asked. */
  nameOf: (review: Review) => string
  onClose: () => void
  reviews: Review[]
  text: ApprovalsText
  timeZone: string
}

/** The names, with those first that people should know something about. */
function Names({
  nameOf,
  reviews,
  text,
  timeZone,
}: Pick<DecideDialogProps, 'nameOf' | 'reviews' | 'text' | 'timeZone'>) {
  if (reviews.length === 1) {
    return (
      <Text color="$text" overflowWrap="anywhere" typography="body">
        {nameOf(reviews[0])}
      </Text>
    )
  }
  const markOf = (review: Review) =>
    isOver(review, timeZone)
      ? text.over.mark
      : isLate(review)
        ? text.late.mark
        : ''
  const sorted = reviews.toSorted(
    (a, b) => Number(Boolean(markOf(b))) - Number(Boolean(markOf(a))),
  )
  return (
    <VStack>
      {sorted.slice(0, NAMED).map((review) => (
        <Text
          key={review.id}
          color="$text"
          overflowWrap="anywhere"
          typography="body"
          wordBreak="keep-all"
        >
          {['· ' + nameOf(review), markOf(review)].filter(Boolean).join(' · ')}
        </Text>
      ))}
      {reviews.length > NAMED && (
        <Text color="$text" typography="body">
          {text.more(reviews.length - NAMED)}
        </Text>
      )}
    </VStack>
  )
}

function Cancel({ children }: { children: string }) {
  return (
    <Button onClick={useCloseModal()} variant="secondary">
      {children}
    </Button>
  )
}

/** Before several are approved at once. Figma: 98:43562, 124:194824. */
export function ApproveDialog({
  busy,
  onConfirm,
  onClose,
  ...names
}: DecideDialogProps & { onConfirm: () => void }) {
  const { reviews, text, timeZone } = names
  const over = reviews.filter((review) => isOver(review, timeZone))
  const late = reviews.filter(
    (review) => isLate(review) && !over.includes(review),
  )
  const facts = [
    late.length > 0 && text.late.bulk(late.length),
    over.length > 0 && text.over.bulk(over.length),
  ].filter((fact) => fact !== false)
  return (
    <Modal
      describedBy="approve-description"
      onClose={onClose}
      role="alertdialog"
      title={text.question.approve(reviews.length)}
    >
      <VStack gap="16px" id="approve-description">
        <Names {...names} />
        {facts.length > 0 && (
          <Alert
            description={facts.join('\n')}
            title={text.before}
            tone="warning"
          />
        )}
        <Text color="$text" typography="body" wordBreak="keep-all">
          {text.manyNote}
          <br />
          {text.manyPlanned}
        </Text>
      </VStack>
      <ModalActions>
        <Cancel>{text.cancel}</Cancel>
        <Button aria-busy={busy} disabled={busy} onClick={onConfirm}>
          {text.sure.approve(reviews.length)}
        </Button>
      </ModalActions>
    </Modal>
  )
}

/** Asks for the reason, which the writers see. Figma: 10:32917, 98:43680. */
export function RejectDialog({
  busy,
  onClose,
  onConfirm,
  ...names
}: DecideDialogProps & { onConfirm: (reason: string) => void }) {
  const { reviews, text } = names
  const [reason, setReason] = useState('')
  const [missing, setMissing] = useState(false)
  const several = reviews.length > 1

  const submit = (event: FormEvent) => {
    event.preventDefault()
    if (busy) return
    if (reason.trim()) return onConfirm(reason.trim())
    setMissing(true)
    document.getElementById(REASON)?.focus()
  }

  return (
    <Modal
      describedBy="reject-description"
      onClose={onClose}
      title={text.question.reject(reviews.length)}
    >
      <VStack as="form" gap="24px" noValidate onSubmit={submit}>
        <VStack gap="16px">
          <VStack id="reject-description">
            <Names {...names} />
          </VStack>
          <TextArea
            error={missing ? text.reasonMissing : undefined}
            height="100px"
            id={REASON}
            label={several ? text.reasonFor(reviews.length) : text.reason}
            maxLength={MOST_LETTERS}
            onChange={(value) => {
              setReason(value)
              setMissing(false)
            }}
            value={reason}
          />
        </VStack>
        <ModalActions>
          <Cancel>{text.cancel}</Cancel>
          <Button
            aria-busy={busy}
            disabled={busy}
            type="submit"
            variant="danger"
          >
            {several ? text.sure.reject(reviews.length) : text.reject}
          </Button>
        </ModalActions>
      </VStack>
    </Modal>
  )
}
