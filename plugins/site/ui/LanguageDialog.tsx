'use client'

import { Text, VStack } from '@devup-ui/react'
import { useRef } from 'react'

import { Alert } from '@/components/common/Alert'
import { Button } from '@/components/common/Button'
import {
  Modal,
  ModalActions,
  ModalBody,
  useCloseModal,
} from '@/components/common/Modal'
import { NameList } from '@/components/common/NameList'
import { useVisit } from '@/lib/leave'

import type { LanguagesText } from './languages-text'

/** What a dialog asks or tells about a language. */
export type LanguageQuestion =
  | { count: number; kind: 'remove'; name: string; row: string }
  | {
      /** What the empty texts are filled with, and which names among them. */
      fills?: { from: string; named: string[] }
      from: string
      kind: 'switch'
      name: string
      published?: number
    }
  | {
      /** Address of the entries that are left. */
      href: string
      inTrash: number
      kind: 'blocked'
      name: string
      total: number
    }
  | { kind: 'hide'; name: string }

/** Figma: SI-03, from 10:18574 to 251:67820. */
export function LanguageDialog(props: LanguageDialogProps) {
  const { question, text } = props
  const visit = useVisit()
  const next = useRef<string>(undefined)
  const { title } = {
    blocked: text.blocked,
    hide: text.hide,
    remove: text.removing,
    switch: text.switching,
  }[question.kind]
  return (
    <Modal
      describedBy="language-question"
      onClose={() => {
        props.onClose()
        // Only now, as leaving may bring up a question of its own.
        if (next.current) visit(next.current)
      }}
      role="alertdialog"
      title={title}
    >
      <Question
        {...props}
        onVisit={(href) => {
          next.current = href
        }}
      />
    </Modal>
  )
}

interface LanguageDialogProps {
  onClose: () => void
  onConfirm: () => void
  question: LanguageQuestion
  /** Whether the default language stands in for missing translations. */
  standsIn: boolean
  text: LanguagesText
}

function Question({
  onConfirm,
  onVisit,
  question,
  standsIn,
  text,
}: LanguageDialogProps & {
  /** Where to go once the dialog is closed. */
  onVisit: (href: string) => void
}) {
  const close = useCloseModal()

  if (question.kind === 'blocked') {
    const { href, inTrash, name, total } = question
    const everyOne = inTrash === total
    return (
      <>
        <VStack id="language-question">
          {(everyOne
            ? [text.blocked.all(name, total)]
            : [
                text.blocked.note(name, total),
                ...(inTrash > 0 ? [text.blocked.some(inTrash)] : []),
              ]
          ).map((sentence) => (
            <Text
              key={sentence}
              color="$text"
              typography="body"
              wordBreak="keep-all"
            >
              {sentence}
            </Text>
          ))}
        </VStack>
        <ModalActions>
          <Button
            onClick={() => {
              onVisit(href)
              close()
            }}
            variant="secondary"
          >
            {everyOne ? text.blocked.trash : text.blocked.entries}
          </Button>
          <Button onClick={close}>{text.blocked.close}</Button>
        </ModalActions>
      </>
    )
  }

  const note = {
    hide: () => text.hide.note(question.name),
    remove: () =>
      question.kind === 'remove' &&
      text.removing.note(question.name, question.count),
    switch: () =>
      question.kind === 'switch' &&
      text.switching.note(question.name, question.from),
  }[question.kind]()
  const { confirm } = {
    hide: text.hide,
    remove: text.removing,
    switch: text.switching,
  }[question.kind]
  return (
    <>
      <ModalBody>
        {question.kind === 'remove' && (
          <NameList more={String} names={[question.row]} />
        )}
        <Text
          color="$text"
          id="language-question"
          typography="body"
          wordBreak="keep-all"
        >
          {note}
        </Text>
        {question.kind === 'switch' && question.published !== undefined && (
          <Alert
            description={
              question.published > 0
                ? text.switching.publicNote(question.published)
                : undefined
            }
            title={text.switching.publicTitle(question.name)}
            tone="warning"
          />
        )}
        {question.kind === 'switch' && question.fills && (
          <Text color="$caption" typography="caption" wordBreak="keep-all">
            {text.switching.fills(
              question.name,
              question.fills.from,
              question.fills.named,
            )}
          </Text>
        )}
        {question.kind === 'switch' && standsIn && (
          <Text color="$caption" typography="caption" wordBreak="keep-all">
            {text.switching.stands(question.name)}
          </Text>
        )}
      </ModalBody>
      <ModalActions>
        <Button onClick={close} variant="secondary">
          {text.cancel}
        </Button>
        <Button
          onClick={() => {
            onConfirm()
            close()
          }}
          variant={question.kind === 'remove' ? 'danger' : 'primary'}
        >
          {confirm}
        </Button>
      </ModalActions>
    </>
  )
}
