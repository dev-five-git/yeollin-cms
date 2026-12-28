'use client'

import { Box, Center, Flex, Image, Text, VStack } from '@devup-ui/react'
import { ArrowSquareOutIcon } from '@phosphor-icons/react/dist/ssr/ArrowSquareOut'
import { CopyIcon } from '@phosphor-icons/react/dist/ssr/Copy'
import { DownloadSimpleIcon } from '@phosphor-icons/react/dist/ssr/DownloadSimple'
import { TrashIcon } from '@phosphor-icons/react/dist/ssr/Trash'
import { XIcon } from '@phosphor-icons/react/dist/ssr/X'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { type ReactNode, useState } from 'react'

import { Button } from '@/components/common/Button'
import { IconButton } from '@/components/common/IconButton'
import { TextInput } from '@/components/common/TextField'
import { copyText } from '@/lib/clipboard'
import { accountNameQuery } from '@/lib/content-edit'
import { fileSize } from '@/lib/file-size'
import { useLocale } from '@/lib/locale'
import { siteQuery } from '@/lib/site'
import { showToast } from '@/lib/toast'

import {
  deleteMedia,
  describeMedia,
  formatOf,
  isImage,
  mediaInfoQuery,
  type MediaItem,
  mediaListKey,
  mediaUsesQuery,
  opensInBrowser,
} from './api'
import { DeleteMedia } from './DeleteMedia'
import { FormatIcon } from './FormatIcon'
import type { MediaText } from './media-text'
import { type CollectionLabels, summarize } from './uses'

function Row({ children, label }: { children: ReactNode; label: string }) {
  return (
    <Flex gap="12px">
      <Text as="dt" color="$caption" flexShrink={0} typography="body" w="80px">
        {label}
      </Text>
      <Text
        as="dd"
        color="$text"
        flex="1"
        m="0"
        minW="0"
        typography="body"
        wordBreak="keep-all"
      >
        {children}
      </Text>
    </Flex>
  )
}

/** Everything about one file. Figma: 222:36292 and 124:193390. */
export function MediaDetail({
  alt,
  item,
  labels,
  onAlt,
  onClose,
  onDeleted,
  text,
}: {
  /** What someone typed and did not save, or null. */
  alt: string | null
  item: MediaItem
  labels: CollectionLabels
  onAlt: (alt: string | null) => void
  onClose: () => void
  onDeleted: () => void
  text: MediaText
}) {
  const locale = useLocale()
  const queryClient = useQueryClient()
  const [pixels, setPixels] = useState('')
  const [asking, setAsking] = useState(false)
  const [busy, setBusy] = useState(false)
  const timeZone = useQuery(siteQuery).data?.timeZone ?? 'Asia/Seoul'
  const uploader = useQuery(accountNameQuery(item.uploadedBy)).data
  const uses = useQuery(mediaUsesQuery(item.id))
  const format = formatOf(item)
  const opens = opensInBrowser(item)
  const day = new Intl.DateTimeFormat('sv-SE', {
    dateStyle: 'short',
    timeZone,
  }).format(new Date(item.createdAt))

  const save = async () => {
    if (busy) return
    setBusy(true)
    try {
      const saved = await describeMedia(item.id, (alt ?? item.altText).trim())
      queryClient.setQueryData(mediaInfoQuery(item.reference).queryKey, saved)
      await queryClient.invalidateQueries({ queryKey: mediaListKey })
      onAlt(null)
      showToast(text.altSaved)
    } catch {
      showToast(text.altFailed, 'error')
    }
    setBusy(false)
  }

  const remove = async () => {
    setAsking(false)
    setBusy(true)
    try {
      await deleteMedia(item.id)
      onDeleted()
      showToast(text.deleted)
    } catch {
      setBusy(false)
      showToast(text.deleteFailed, 'error')
    }
  }

  return (
    <VStack
      aria-labelledby="media-name"
      as="section"
      bg="$containerBackground"
      border="solid 1px $borderLight"
      borderRadius="12px"
      gap="16px"
      p={['16px', '24px']}
      pos="relative"
    >
      <Text
        as="h2"
        color="$title"
        id="media-name"
        m="0"
        overflowWrap="anywhere"
        pr={['0', '32px']}
        typography="h3"
      >
        {item.originalName}
      </Text>
      {/* On mobile the way back is above the card. */}
      <Box display={['none', 'block']} pos="absolute" right="16px" top="16px">
        <IconButton aria-label={text.close} onClick={onClose}>
          <XIcon aria-hidden="true" size={20} />
        </IconButton>
      </Box>
      <Center
        bg="$gray100"
        border="solid 1px $borderLight"
        borderRadius="8px"
        color="$gray400"
        h="200px"
        overflow="hidden"
      >
        {isImage(item) ? (
          <Image
            alt={item.altText}
            boxSize="100%"
            draggable={false}
            objectFit="contain"
            onLoad={({
              currentTarget,
            }: React.SyntheticEvent<HTMLImageElement>) =>
              setPixels(
                ` · ${currentTarget.naturalWidth}×${currentTarget.naturalHeight}`,
              )
            }
            src={item.url}
          />
        ) : (
          <FormatIcon format={format} />
        )}
      </Center>
      <VStack as="dl" gap="16px" m="0">
        <Row label={text.format}>
          {format}
          {pixels}
        </Row>
        <Row label={text.size}>{fileSize(item.sizeBytes)}</Row>
        <Row label={text.uploadedAt}>
          {day}
          {uploader && ` · ${uploader}`}
        </Row>
        <Row label={text.uses}>
          {uses.data
            ? summarize(uses.data, labels, locale, text).summary || text.noUses
            : uses.isError
              ? text.usesFailed
              : '\u200b'}
        </Row>
      </VStack>
      {isImage(item) && (
        <VStack
          as="form"
          gap="8px"
          onSubmit={(event: React.FormEvent) => {
            event.preventDefault()
            void save()
          }}
        >
          <Text
            as="label"
            color="$title"
            htmlFor="media-alt"
            typography="body600"
          >
            {text.alt}
          </Text>
          <Flex gap="8px">
            <Box flex="1" minW="0">
              <TextInput
                id="media-alt"
                maxLength={240}
                onChange={(event) => onAlt(event.target.value)}
                value={alt ?? item.altText}
              />
            </Box>
            <Button
              aria-busy={busy}
              disabled={busy}
              type="submit"
              variant="secondary"
            >
              {text.save}
            </Button>
          </Flex>
        </VStack>
      )}
      <VStack gap="8px">
        <VStack>
          <Text color="$title" typography="body600">
            {text.reference}
          </Text>
          <Text color="$caption" typography="caption" wordBreak="keep-all">
            {text.referenceHelp}
          </Text>
        </VStack>
        <Flex alignItems="center" gap="8px">
          <Flex
            alignItems="center"
            bg="$innerBg"
            border="solid 1px $border"
            borderRadius="8px"
            flex="1"
            h={['48px', '40px']}
            minW="0"
            px="12px"
          >
            <Text
              color="$text"
              overflow="hidden"
              textOverflow="ellipsis"
              title={item.reference}
              typography="body"
              whiteSpace="nowrap"
            >
              {item.reference}
            </Text>
          </Flex>
          <IconButton
            aria-label={text.copy}
            onClick={() =>
              void copyText(item.reference, text.copied, text.copyFailed)
            }
            outlined
          >
            <CopyIcon aria-hidden="true" size={20} />
          </IconButton>
        </Flex>
      </VStack>
      <Flex gap="8px">
        {opens ? (
          <Button
            aria-label={text.openInNewTab}
            href={item.url}
            icon={
              <Flex color="$caption">
                <ArrowSquareOutIcon aria-hidden="true" size={20} />
              </Flex>
            }
            variant="secondary"
          >
            {text.open}
          </Button>
        ) : (
          <Button
            download={item.originalName}
            href={item.url}
            icon={
              <Flex color="$caption">
                <DownloadSimpleIcon aria-hidden="true" size={20} />
              </Flex>
            }
            variant="secondary"
          >
            {text.download}
          </Button>
        )}
        <Button
          disabled={busy}
          icon={
            <Flex color="$caption">
              <TrashIcon aria-hidden="true" size={20} />
            </Flex>
          }
          onClick={() => setAsking(true)}
          variant="secondary"
        >
          {text.delete}
        </Button>
      </Flex>
      {asking && (
        <DeleteMedia
          item={item}
          labels={labels}
          onClose={() => setAsking(false)}
          onConfirm={() => void remove()}
          text={text}
        />
      )}
    </VStack>
  )
}
