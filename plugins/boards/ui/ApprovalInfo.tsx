'use client'

import { Box, Flex, Text, VStack } from '@devup-ui/react'
import { useQuery } from '@tanstack/react-query'
import type { ReactNode } from 'react'

import { Alert } from '@/components/common/Alert'
import { Button } from '@/components/common/Button'
import { LanguageMarks } from '@/components/content/LanguageMarks'
import type { ContentText } from '@/components/content/list-words'
import { accountNameQuery } from '@/lib/content-edit'
import { type Locale, useLocale } from '@/lib/locale'
import { nameOf } from '@/lib/names'

import { type Board } from './api'
import type { ApprovalsText } from './approvals-text'
import type { PostsText } from './posts-text'
import { factOf, shortTime, waitsUntil } from './review-facts'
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
    useQuery({
      ...accountNameQuery(by),
      enabled: outcome.how !== 'cancelled',
    }).data ?? by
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
  board,
  boardName,
  buttons,
  locale,
  mine,
  outcome,
  owner,
  personOf,
  review,
  shared,
  text,
  timeZone,
  warnings,
  words,
}: {
  board: Board
  boardName: string
  /** On small screens they are at the bottom instead. */
  buttons: ReactNode
  locale: Locale
  mine: boolean
  outcome?: Outcome
  /** Code of the default language. */
  owner: string
  personOf: (username: string) => string
  review: Review
  shared: ContentText
  text: ApprovalsText
  timeZone: string
  /** On small screens they are with the buttons at the bottom. */
  warnings: ReactNode
  /** Words that the editor uses for the same things. */
  words: PostsText
}) {
  const post = useQuery(reviewedQuery(review)).data?.post
  const languages = post?.languages
  const category = board.categories.find(({ id }) => id === post?.categoryId)
  const waits = Boolean(waitsUntil(review))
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
        <Row term={rows.board}>
          {board.public ? boardName : `${boardName} · ${words.privateBoard}`}
        </Row>
        {!rejected && (
          <Row term={rows.kind}>
            {kind === 'new'
              ? text.kinds.new
              : waits
                ? text.waitingPlanned
                : text.waitingEdit}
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
              {kind === 'edit' && !waits
                ? text.changedNow
                : publishAt
                  ? words.plannedFor(localTime(publishAt, timeZone))
                  : text.atOnce}
            </Row>
            {/* Also what is missing, so that people notice it before they approve. */}
            {(board.periodsEnabled || endsOn) && (
              <Row term={rows.period}>
                {endsOn ? text.until(endsOn) : words.stays}
              </Row>
            )}
            {board.categoriesEnabled && (
              <Row term={rows.category}>
                {post &&
                  (category
                    ? nameOf(category.names, locale, owner)
                    : words.noCategory)}
              </Row>
            )}
            {board.pinningEnabled && (
              <Row term={rows.pinned}>
                {post && (post.pinned ? words.pinned : words.notPinned)}
              </Row>
            )}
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
  const fact = factOf(review, timeZone)
  const facts = [
    ...(again ? [text.again] : []),
    ...(fact === 'sooner'
      ? [
          {
            note: text.sooner.note(
              localTime(waitsUntil(review) ?? '', timeZone),
            ),
            title: text.sooner.title,
          },
        ]
      : fact
        ? [text[fact]]
        : []),
  ]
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
