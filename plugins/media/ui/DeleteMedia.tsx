'use client'

import { Flex, Text, VStack } from '@devup-ui/react'
import { FileTextIcon } from '@phosphor-icons/react/dist/ssr/FileText'
import { useQuery } from '@tanstack/react-query'

import { Button } from '@/components/common/Button'
import {
  Modal,
  ModalActions,
  ModalBody,
  useCloseModal,
} from '@/components/common/Modal'
import { useRestoreNote } from '@/components/common/restore-note'
import { Skeleton } from '@/components/common/Skeleton'
import { useLocale } from '@/lib/locale'

import { isImage, type MediaItem, mediaUsesQuery } from './api'
import type { MediaText } from './media-text'
import { type CollectionLabels, summarize } from './uses'

const NAMED = 5

function Actions({
  onConfirm,
  ready,
  text,
}: {
  onConfirm: () => void
  ready: boolean
  text: MediaText
}) {
  return (
    <ModalActions>
      <Button onClick={useCloseModal()} variant="secondary">
        {text.cancel}
      </Button>
      <Button disabled={!ready} onClick={onConfirm} variant="danger">
        {text.delete}
      </Button>
    </ModalActions>
  )
}

/** Names the content that loses the file. Figma: 10:14197. */
export function DeleteMedia({
  item,
  labels,
  onClose,
  onConfirm,
  text,
}: {
  item: MediaItem
  labels: CollectionLabels
  onClose: () => void
  onConfirm: () => void
  text: MediaText
}) {
  const locale = useLocale()
  const { kept, warning } = useRestoreNote(locale)
  const { data, isError, isFetching, refetch } = useQuery(
    mediaUsesQuery(item.id),
  )
  // What was known before may be out of date.
  const uses = isFetching ? undefined : data
  const { nameOf, only, summary } = summarize(uses ?? [], labels, locale, text)
  const kind = isImage(item) ? 'image' : 'document'

  return (
    <Modal
      describedBy="delete-media"
      onClose={onClose}
      role="alertdialog"
      title={text.deleteTitle}
    >
      <ModalBody id="delete-media">
        <Text
          bg="$gray100"
          borderRadius="8px"
          color="$title"
          overflowWrap="anywhere"
          px="16px"
          py="12px"
          typography="body600"
        >
          {item.originalName}
        </Text>
        {isError && !isFetching ? (
          <Flex alignItems="center" gap="12px" role="alert">
            <Text color="$error" flex="1" typography="body">
              {text.usesFailed}
            </Text>
            <Button
              onClick={() => void refetch()}
              size="sm"
              variant="secondary"
            >
              {text.retry}
            </Button>
          </Flex>
        ) : !uses ? (
          <Skeleton height="16px" width="240px" />
        ) : (
          uses.length > 0 && (
            <>
              <Text color="$text" typography="body" wordBreak="keep-all">
                {text.used[kind](summary, only)}
              </Text>
              <VStack
                as="ul"
                bg="$gray100"
                borderRadius="8px"
                gap="8px"
                listStyle="none"
                m="0"
                px="16px"
                py="12px"
              >
                {uses.slice(0, NAMED).map(({ collection, id, title }) => (
                  <Flex key={id} as="li" gap="8px">
                    <Flex color="$caption" flexShrink={0} pt="3px">
                      <FileTextIcon aria-hidden="true" size={16} />
                    </Flex>
                    <Text
                      color="$text"
                      minW="0"
                      overflowWrap="anywhere"
                      typography="body"
                    >
                      {nameOf(collection)} · {title || text.untitled}
                    </Text>
                  </Flex>
                ))}
                {uses.length > NAMED && (
                  <Text as="li" color="$text" typography="body">
                    {text.more(uses.length - NAMED)}
                  </Text>
                )}
              </VStack>
            </>
          )
        )}
        <Text color="$caption" typography="caption">
          {warning + (kept ? text.deleteNote : '')}
        </Text>
      </ModalBody>
      <Actions
        onConfirm={onConfirm}
        ready={Boolean(uses) && !isError}
        text={text}
      />
    </Modal>
  )
}
