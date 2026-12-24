'use client'

import { Button, Flex, Image, Text, VStack } from '@devup-ui/react'
import { FileIcon } from '@phosphor-icons/react/dist/ssr/File'
import { useQuery } from '@tanstack/react-query'
import { useState } from 'react'

import { Alert } from '@/components/common/Alert'
import { Button as SmallButton } from '@/components/common/Button'
import { Skeleton } from '@/components/common/Skeleton'
import { LanguageTabs } from '@/components/content/LanguageTabs'
import { RichTextView } from '@/components/editor/RichTextView'
import { listText } from '@/components/list/list-text'
import { fileSize } from '@/lib/file-size'
import { imageAddress, useImageInfo } from '@/lib/images'
import type { Locale } from '@/lib/locale'
import { showToast } from '@/lib/toast'

import type { Board } from './api'
import type { ApprovalsText } from './approvals-text'
import { ChangesDialog } from './ChangesDialog'
import { changesOf } from './post-changes'
import { downloadAttachment } from './posts-api'
import { postsText } from './posts-text'
import { waitsUntil } from './review-facts'
import { reviewText } from './review-text'
import { type Review, reviewedQuery, reviewedTextQuery } from './reviews-api'
import { localTime } from './site-time'

function HeroImage({
  alt,
  reference,
  text,
}: {
  /** Left out until it is known. */
  alt?: string
  reference: string
  text: ApprovalsText
}) {
  const info = useImageInfo(reference)
  return (
    <VStack gap="8px">
      <Image
        alt={alt ?? ''}
        bg="$gray100"
        border="solid 1px $borderLight"
        borderRadius="8px"
        h="200px"
        objectFit="contain"
        src={imageAddress(reference)}
        w="100%"
      />
      {info && (
        <Text
          color="$caption"
          overflowWrap="anywhere"
          textAlign="center"
          typography="caption"
        >
          {info.originalName} · {fileSize(info.sizeBytes)}
        </Text>
      )}
      {alt !== undefined && (
        <Text color="$text" overflowWrap="anywhere" typography="body">
          {alt.trim() ? text.altOf(alt) : text.noAlt}
        </Text>
      )}
    </VStack>
  )
}

/** What an approval would show, in every language. Figma: 260:80135, 118:45777. */
export function ApprovalPost({
  board,
  boardName,
  detail,
  locale,
  owner,
  review,
  text,
  timeZone,
}: {
  board: Board
  boardName: string
  /** Who has asked, and when. */
  detail: string
  locale: Locale
  /** Code of the default language. */
  owner: string
  review: Review
  text: ApprovalsText
  timeZone: string
}) {
  const words = postsText(locale)
  const { compare } = reviewText(locale)
  const [language, setLanguage] = useState(owner)
  const [comparing, setComparing] = useState(false)
  const { data, error, refetch } = useQuery(reviewedQuery(review))
  const translation = useQuery({
    ...reviewedTextQuery(review, language),
    enabled: language !== owner,
  })
  const post = data?.post
  const shown = language === owner ? post : translation.data
  const image = post?.fields.heroImage
  const changes =
    data?.changes &&
    changesOf(data.changes, board, {
      compare,
      locale,
      owner,
      text: words,
      timeZone,
    })
  const until = waitsUntil(review)
  /** What visitors have until someone decides. */
  const still = until
    ? text.stillPlanned(localTime(until, timeZone))
    : post?.status === 'published' && board.public
      ? text.stillShown
      : ''

  return (
    <VStack
      as="article"
      bg="$containerBackground"
      border="solid 1px $borderLight"
      borderRadius="12px"
      gap="20px"
      minW="0"
      p={['20px', '24px', null, '32px']}
    >
      <VStack gap="8px">
        <Text color="$link" typography="caption600">
          {boardName}
        </Text>
        <Text
          as="h2"
          color="$title"
          m="0"
          overflowWrap="anywhere"
          typography="h2"
        >
          {(language === owner ? review.title : shown?.title) ||
            words.shared.untitled}
        </Text>
        <Text color="$caption" typography="caption">
          {detail}
        </Text>
      </VStack>
      {changes && review.review.state === 'requested' && (
        <>
          <Alert
            description={[
              text.changedFields(changes.map(({ label }) => label).join(', ')),
              still,
            ]
              .filter(Boolean)
              .join(' ')}
            title={until ? text.editPlannedTitle : text.editTitle}
            tone="info"
          />
          <Flex>
            <SmallButton
              onClick={() => setComparing(true)}
              size="sm"
              variant="secondary"
            >
              {text.compare}
            </SmallButton>
          </Flex>
        </>
      )}
      {post && post.languages.length > 1 && (
        <LanguageTabs
          label={text.rows.languages}
          onChange={setLanguage}
          states={words.shared.states}
          tabs={post.languages}
          value={language}
          wrap
        />
      )}
      {(error || translation.error) && (
        <VStack alignItems="flex-start" gap="12px">
          <Text color="$text" typography="body">
            {text.failed}
          </Text>
          <SmallButton
            onClick={() => {
              void refetch()
              if (language !== owner) void translation.refetch()
            }}
            size="sm"
            variant="secondary"
          >
            {listText(locale).retry}
          </SmallButton>
        </VStack>
      )}
      {!shown && !error && !translation.error && (
        <VStack gap="12px">
          <Skeleton height="12px" width="100%" />
          <Skeleton height="12px" width="60%" />
        </VStack>
      )}
      {image && (
        <HeroImage
          alt={shown && (shown.fields.heroAlt ?? '')}
          reference={image}
          text={text}
        />
      )}
      {shown &&
        (shown.fields.body?.html ? (
          <RichTextView
            key={[language, review.review.requestedAt].join()}
            label={words.fields.body}
            value={shown.fields.body}
          />
        ) : (
          <Text color="$caption" typography="body">
            {compare.empty}
          </Text>
        ))}
      {post && post.attachments.length > 0 && (
        <VStack
          alignItems="flex-start"
          aria-label={words.attachments.title}
          as="ul"
          gap="8px"
          listStyle="none"
          m="0"
          p="0"
        >
          {post.attachments.map((file) => (
            <li key={file.id}>
              <Button
                _focusVisible={{
                  boxShadow: '0 0 0 2px $primary',
                  outline: 'none',
                }}
                _hover={{ textDecoration: 'underline' }}
                alignItems="center"
                aria-label={text.attached(file.name)}
                bg="transparent"
                border="none"
                borderRadius="4px"
                color="$text"
                cursor="pointer"
                display="flex"
                gap="6px"
                minH={['44px', '24px']}
                onClick={() => {
                  downloadAttachment(file).catch(() =>
                    showToast(words.attachments.downloadFailed, 'error'),
                  )
                }}
                overflowWrap="anywhere"
                p="0"
                textAlign="left"
                type="button"
                typography="body"
              >
                <Flex color="$caption" flexShrink={0}>
                  <FileIcon aria-hidden="true" size={16} />
                </Flex>
                {file.name} · {fileSize(file.sizeBytes)}
              </Button>
            </li>
          ))}
        </VStack>
      )}
      {comparing && changes && post?.edit && (
        <ChangesDialog
          changes={changes}
          edit={post.edit}
          note={until ? compare.noteApproved : compare.note}
          onClose={() => setComparing(false)}
          planned={Boolean(until)}
          text={compare}
          timeZone={timeZone}
        />
      )}
    </VStack>
  )
}
