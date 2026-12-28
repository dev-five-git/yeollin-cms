'use client'

import { Box, Flex, Text, VStack } from '@devup-ui/react'
import { ArrowCounterClockwiseIcon } from '@phosphor-icons/react/dist/ssr/ArrowCounterClockwise'
import { EnvelopeSimpleIcon } from '@phosphor-icons/react/dist/ssr/EnvelopeSimple'
import { useEffect, useRef } from 'react'

import { Alert } from '@/components/common/Alert'
import { Badge, type BadgeProps } from '@/components/common/Badge'
import { Button } from '@/components/common/Button'
import { Card } from '@/components/common/Card'
import { FieldError } from '@/components/common/Field'
import {
  type EditorHandle,
  RichTextEditor,
} from '@/components/editor/RichTextEditor'
import { RichTextView } from '@/components/editor/RichTextView'
import { timeAt } from '@/lib/days'

import type { InquiryDetail, InquiryReply } from './api'
import type { DetailText } from './detail-text'
import type { InquiriesText } from './inquiries-text'
import type { Answering } from './use-answer'
import { personName } from './words'

const TITLE = 'answer-title'
const MORE = 'another-answer'
const ERROR = 'answer-error'

const TONES: Record<InquiryReply['state'], BadgeProps['tone']> = {
  failed: 'error',
  sending: 'info',
  sent: 'success',
}

/** What was answered, and the next answer. Figma: 10:34856, 292:164116, and 292:164624. */
export function AnswerCard({
  answering,
  canSend,
  detail,
  listText,
  text,
  timeZone,
}: {
  answering: Answering
  /** Whether mails can go out. */
  canSend: boolean
  detail: InquiryDetail
  listText: InquiriesText
  text: DetailText
  timeZone: string
}) {
  const { draft, email, people, replies } = detail
  const { busy, error, failed, notice, writing } = answering
  const editor = useRef<EditorHandle>(null)
  const nameOf = (username: string) => personName(username, people, listText)

  /** Whoever goes on with the keyboard is where the text was. */
  const version = writing?.version
  const last = useRef(version)
  useEffect(() => {
    if (version === last.current) return
    last.current = version
    if (version === undefined) document.getElementById(MORE)?.focus()
    // The editor comes one step after the page.
    else requestAnimationFrame(() => editor.current?.focus())
  }, [version])
  // The text in the editor stays as it is, and so does the cursor.
  const joined = writing?.joined
  const lastJoined = useRef(joined)
  useEffect(() => {
    if (!joined || joined === lastJoined.current) return
    lastJoined.current = joined
    editor.current?.prepend(joined.body)
  }, [joined])
  const check = (went: boolean) => {
    // The click gives the focus to the button first.
    if (!went) requestAnimationFrame(() => editor.current?.focus())
  }

  const shown = replies.filter(
    ({ id, state }) => state !== 'failed' || id !== writing?.from,
  )
  const saved =
    draft &&
    notice !== 'joined' &&
    !writing?.extra &&
    writing?.html === writing?.start
  return (
    <Card
      aside={
        saved && (
          <Text
            color="$caption"
            textAlign="right"
            typography="caption"
            wordBreak="keep-all"
          >
            {text.draftBy(
              nameOf(draft.savedBy),
              timeAt(draft.savedAt, timeZone),
            )}
          </Text>
        )
      }
      title={text.answer}
    >
      {shown.length > 0 && (
        <VStack as="ul" gap="16px" listStyle="none" m="0" p="0">
          {shown.map((reply) => {
            const { author, body, createdAt, failure, id, state } = reply
            return (
              <VStack
                key={id}
                as="li"
                borderTop="solid 1px $borderLight"
                gap="6px"
                py="12px"
              >
                <Flex alignItems="center" gap="8px">
                  <Text
                    color="$title"
                    overflowWrap="anywhere"
                    typography="body600"
                  >
                    {nameOf(author)}
                  </Text>
                  <Text color="$caption" flex="1" typography="caption">
                    {timeAt(createdAt, timeZone)}
                  </Text>
                  <Badge tone={TONES[state]}>{text.replies[state]}</Badge>
                </Flex>
                <RichTextView
                  key={body}
                  label={text.answer}
                  value={{ html: body }}
                />
                {state === 'failed' && (
                  <Flex alignItems="center" gap="12px">
                    <Text
                      color="$caption"
                      flex="1"
                      typography="caption"
                      wordBreak="keep-all"
                    >
                      {text.cause(failure)}
                    </Text>
                    <Button
                      aria-busy={busy === id}
                      disabled={Boolean(busy) || !canSend}
                      onClick={() => answering.sendOld(reply)}
                      size="sm"
                      variant="secondary"
                    >
                      {text.sendAgain}
                    </Button>
                  </Flex>
                )}
              </VStack>
            )
          })}
        </VStack>
      )}
      {writing ? (
        <>
          {(notice === 'alreadyIn' || notice === 'joined') && (
            <Alert
              description={text[notice].text}
              title={text[notice].title}
              tone="info"
            />
          )}
          <VStack gap="8px">
            <Text display="none" id={TITLE}>
              {text.answer}
            </Text>
            <RichTextEditor
              key={writing.version}
              ref={editor}
              describedBy={`${ERROR}-error`}
              invalid={Boolean(error)}
              labelledBy={TITLE}
              low
              onChange={({ html }) => answering.write(html)}
              placeholder={text.example}
              value={{ html: writing.html }}
            />
            {error && <FieldError id={ERROR}>{error}</FieldError>}
          </VStack>
          <Flex
            alignItems={['stretch', 'center']}
            flexDirection={['column', 'row']}
            gap="12px"
          >
            <Text
              color="$caption"
              flex="1"
              overflowWrap="anywhere"
              typography="caption"
            >
              {text.goesTo(email)}
            </Text>
            <Flex
              gap={['8px', '12px']}
              selectors={{ '& > *': { flex: ['1', 'none'] } }}
            >
              {writing.extra ? (
                <Button
                  disabled={Boolean(busy)}
                  onClick={answering.giveUp}
                  variant="secondary"
                >
                  {text.cancel}
                </Button>
              ) : (
                <Button
                  aria-busy={busy === 'save'}
                  disabled={Boolean(busy)}
                  onClick={() => check(answering.save())}
                  variant="secondary"
                >
                  {text.save}
                </Button>
              )}
              <Button
                aria-busy={busy === 'send'}
                disabled={Boolean(busy) || !canSend}
                icon={
                  failed ? (
                    <ArrowCounterClockwiseIcon aria-hidden="true" size={20} />
                  ) : (
                    <EnvelopeSimpleIcon aria-hidden="true" size={20} />
                  )
                }
                onClick={() => check(answering.send())}
              >
                {failed
                  ? text.sendAgain
                  : replies.length > 0
                    ? text.sendMore
                    : text.send}
              </Button>
            </Flex>
          </Flex>
        </>
      ) : (
        <Box>
          <Button id={MORE} onClick={answering.writeMore} variant="secondary">
            {text.more}
          </Button>
        </Box>
      )}
    </Card>
  )
}
