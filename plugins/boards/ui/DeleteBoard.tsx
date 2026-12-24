'use client'

import { Text, VStack } from '@devup-ui/react'

import { Question } from '@/components/common/Question'
import { useKeepsDeleted } from '@/components/layout/build-context'

import type { Board } from './api'
import type { BoardsText } from './boards-text'

/** Figma: 10:28000. */
export function DeleteBoard({
  board,
  busy,
  name,
  onClose,
  onConfirm,
  text,
}: {
  board: Board
  busy: boolean
  name: string
  onClose: () => void
  onConfirm: () => void
  text: BoardsText
}) {
  const { posts = 0, publishedPosts = 0 } = board
  return (
    <Question
      busy={busy}
      cancel={text.cancel}
      confirm={text.delete}
      danger
      onClose={onClose}
      onConfirm={onConfirm}
      title={text.deleteTitle}
    >
      <VStack bg="$gray100" borderRadius="8px" px="16px" py="12px">
        <Text color="$title" overflowWrap="anywhere" typography="body600">
          {name}
        </Text>
      </VStack>
      <Text color="$text" typography="body" wordBreak="keep-all">
        {useKeepsDeleted()
          ? text.deleteText.kept(posts, publishedPosts > 0)
          : text.deleteText.gone(posts)}
      </Text>
    </Question>
  )
}
