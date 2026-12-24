'use client'

import { Box } from '@devup-ui/react'
import { ArrowCounterClockwiseIcon } from '@phosphor-icons/react/dist/ssr/ArrowCounterClockwise'
import { FolderIcon } from '@phosphor-icons/react/dist/ssr/Folder'
import { PlusIcon } from '@phosphor-icons/react/dist/ssr/Plus'
import { WifiSlashIcon } from '@phosphor-icons/react/dist/ssr/WifiSlash'
import { useQuery } from '@tanstack/react-query'
import { useRouter, useSearchParams } from 'next/navigation'
import { type ReactNode, Suspense, useEffect } from 'react'

import { Button } from '@/components/common/Button'
import { ErrorPage } from '@/components/error/ErrorPage'
import { PageBody } from '@/components/layout/PageBody'
import { listText } from '@/components/list/list-text'
import { ListMessage } from '@/components/list/ListMessage'
import { useLocale } from '@/lib/locale'
import { useMenuPlace } from '@/lib/menu-place'
import { useCurrentUser } from '@/lib/session'

import { boardsQuery } from './api'
import { BOARDS_PATH } from './Boards'
import { PostList } from './PostList'
import { postsAddress } from './posts-api'
import { postsText } from './posts-text'

/** The posts of the board that the address names, or of the first one. */
export function Posts() {
  return (
    // The address is only known in the browser.
    <Suspense>
      <Screen />
    </Suspense>
  )
}

function Screen() {
  const text = postsText(useLocale())
  const words = listText(useLocale())
  const router = useRouter()
  const params = useSearchParams()
  const isAdmin = useCurrentUser()?.role !== 'user'
  const { data: boards, error, refetch } = useQuery(boardsQuery)

  const slug = params.get('board')
  const board =
    slug === null
      ? (boards?.find(({ inMenu }) => inMenu) ?? boards?.[0])
      : boards?.find(
          (other) =>
            other.slug === slug ||
            other.oldSlugs.some((old) => old.slug === slug),
        )
  const place = board && postsAddress(board.slug)
  useMenuPlace(place)
  // Someone came without the name of a board, or with one that it had before.
  const elsewhere = board && board.slug !== slug
  useEffect(() => {
    if (elsewhere && place) router.replace(place)
  }, [elsewhere, place, router])

  if (board) return <PostList key={board.id} board={board} isAdmin={isAdmin} />
  if (boards && slug !== null) return <ErrorPage kind="missing" />
  if (boards) {
    return (
      <Message title={text.boards}>
        <ListMessage icon={<FolderIcon size={24} />} title={text.noBoards}>
          {isAdmin && (
            <Button
              icon={<PlusIcon aria-hidden="true" size={20} />}
              onClick={() => router.push(`${BOARDS_PATH}?edit=new`)}
            >
              {text.makeBoard}
            </Button>
          )}
        </ListMessage>
      </Message>
    )
  }
  if (!error) return null
  return (
    <Message title={text.boards}>
      <ListMessage
        failed
        icon={<WifiSlashIcon size={24} />}
        title={words.failed}
      >
        <Button
          icon={<ArrowCounterClockwiseIcon aria-hidden="true" size={20} />}
          onClick={() => void refetch()}
          variant="secondary"
        >
          {words.retry}
        </Button>
      </ListMessage>
    </Message>
  )
}

function Message({ children, title }: { children: ReactNode; title: string }) {
  return (
    <PageBody title={title}>
      <Box
        bg="$containerBackground"
        border="solid 1px $borderLight"
        borderRadius="12px"
      >
        {children}
      </Box>
    </PageBody>
  )
}
