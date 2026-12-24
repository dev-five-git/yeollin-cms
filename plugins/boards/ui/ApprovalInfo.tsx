'use client'

import { Box, Flex, Text, VStack } from '@devup-ui/react'
import { useQuery } from '@tanstack/react-query'
import type { ReactNode } from 'react'

import { Alert } from '@/components/common/Alert'
import { Button } from '@/components/common/Button'
import { LanguageMarks } from '@/components/content/LanguageMarks'
import type { ContentText } from '@/components/content/list-words'
import { accountNameQuery } from '@/lib/content-edit'
import { useLocale } from '@/lib/locale'

import type { ApprovalsText } from './approvals-text'
import { isLate, isOver, shortTime } from './review-facts'
import { type Outcome, type Review, reviewedQuery } from './reviews-api'
import { localTime } from './site-time'

function Row({ children, term }: { children: ReactNode; term: string }) {
  const english = useLocale() === 'en'
  return (
    <Flex
      gap="16px"
      py="10px"
      selectors={{ '& + &': { borderTop: 'solid 1px $borderLight' } }}
    >
      <Text
        as="dt"
        color="$caption"
        flexShrink={0}
        typography="body"
        // The English names are longer than those of the design.
        w={english ? '80px' : '64px'}
        wordBreak="keep-all"
      >
        {term}
      </Text>
      <Text
        as="dd"
        color="$text"
        flex="1"
        m="0"
        minW="0"
        overflowWrap="anywhere"
        typography="body"
      >
        {children}
      </Text>
    </Flex>
  )
}

function Handled({
  outcome,
  text,
  timeZone,
}: {
  outcome: Outcome
  text: ApprovalsText
  timeZone: string
}) {
  const by = outcome.how === 'cancelled' ? '' : outcome.by
  const person =
    useQuery({ ...accountNameQuery(by), enabled: Boolean(by) }).data ?? by
  return outcome.how === 'cancelled' ? (
    <Alert title={text.cancelled} tone="info" />
  ) : (
    <Alert
      description={text.handled[outcome.how](
        person,
        shortTime(outcome.at, timeZone),
      )}
      title={text.handled.title}
      tone="info"
    />
  )
}

/** About a request, and what to do with it. Figma: 260:80135, 260:81487, 260:81524. */
export function ApprovalInfo({
  boardName,
  buttons,
  mine,
  outcome,
  personOf,
  review,
  shared,
  text,
  timeZone,
  warnings,
  words,
}: {
  boardName: string
  /** On small screens they are at the bottom instead. */
  buttons: ReactNode
  mine: boolean
  outcome?: Outcome
  personOf: (username: string) => string
  review: Review
  shared: ContentText
  text: ApprovalsText
  timeZone: string
  /** On small screens they are with the buttons at the bottom. */
  warnings: ReactNode
  /** For the time of a planned post. */
  words: { plannedFor: (time: string) => string }
}) {
  const languages = useQuery(reviewedQuery(review)).data?.post.languages
  const { endsOn, kind, publishAt } = review
  const { decidedAt, decidedBy, reason, requestedAt, requestedBy, state } =
    review.review
  const { rows } = text
  const rejected = state === 'rejected'

  return (
    <VStack
      alignSelf="flex-start"
      as="section"
      bg="$containerBackground"
      border="solid 1px $borderLight"
      borderRadius="12px"
      gap="20px"
      p={['20px', '24px']}
      w="100%"
    >
      <Text as="h2" color="$title" m="0" typography="h3">
        {rejected ? text.rejectInfo : text.info}
      </Text>
      <VStack as="dl" m="0">
        <Row term={rows.board}>{boardName}</Row>
        {!rejected && (
          <Row term={rows.kind}>
            {kind === 'edit' ? text.waitingEdit : text.kinds.new}
          </Row>
        )}
        <Row term={rows.person}>
          {mine ? text.me(personOf(requestedBy)) : personOf(requestedBy)}
        </Row>
        {rejected ? (
          <Row term={rows.rejected}>
            {[
              personOf(decidedBy ?? ''),
              decidedAt && shortTime(decidedAt, timeZone),
            ]
              .filter(Boolean)
              .join(' · ')}
          </Row>
        ) : (
          <>
            <Row term={rows.time}>{localTime(requestedAt, timeZone)}</Row>
            <Row term={rows.method}>
              {kind === 'edit'
                ? text.changedNow
                : publishAt
                  ? words.plannedFor(localTime(publishAt, timeZone))
                  : text.atOnce}
            </Row>
            {endsOn && <Row term={rows.period}>{text.until(endsOn)}</Row>}
            {languages && languages.length > 1 && (
              <Row term={rows.languages}>
                <LanguageMarks languages={languages} text={shared} />
              </Row>
            )}
          </>
        )}
      </VStack>
      {rejected && !outcome && (
        <>
          <VStack
            bg="$errorBg"
            borderRadius="8px"
            gap="6px"
            px="16px"
            py="12px"
          >
            <Text color="$error" typography="caption600">
              {text.reason}
            </Text>
            <Text
              color="$text"
              overflowWrap="anywhere"
              typography="body"
              whiteSpace="pre-line"
            >
              {reason}
            </Text>
          </VStack>
          <Text color="$caption" typography="caption" wordBreak="keep-all">
            {text.reasonHelp}
          </Text>
        </>
      )}
      {!rejected && !outcome && warnings && (
        <Box display={['none', 'block']}>{warnings}</Box>
      )}
      {!rejected && (
        <Flex
          display={['none', 'flex']}
          gap="8px"
          selectors={{ '& > button': { flex: '1' } }}
        >
          {buttons}
        </Flex>
      )}
      {outcome && <Handled outcome={outcome} text={text} timeZone={timeZone} />}
      {!rejected && !outcome && mine && (
        <Text color="$caption" typography="caption" wordBreak="keep-all">
          {text.own}
        </Text>
      )}
    </VStack>
  )
}

/** What to know about a request before an approval. Nothing if there is nothing. */
export function warningsOf(
  review: Review,
  /** It was cancelled and requested again while the person was looking at it. */
  again: boolean,
  text: ApprovalsText,
  timeZone: string,
) {
  const facts = [
    again && text.again,
    isOver(review, timeZone) ? text.over : isLate(review) && text.late,
  ].filter((fact) => fact !== false)
  return facts.length > 0 ? (
    <VStack gap="8px">
      {facts.map(({ note, title }) => (
        <Alert key={title} description={note} title={title} tone="warning" />
      ))}
    </VStack>
  ) : undefined
}

/** The two buttons, wherever they are. */
export function DecideButtons({
  disabled,
  onApprove,
  onReject,
  text,
}: {
  disabled: boolean
  onApprove: () => void
  onReject: () => void
  text: ApprovalsText
}) {
  return (
    <>
      <Button disabled={disabled} onClick={onReject} variant="secondary">
        {text.reject}
      </Button>
      <Button disabled={disabled} onClick={onApprove}>
        {text.approve}
      </Button>
    </>
  )
}
