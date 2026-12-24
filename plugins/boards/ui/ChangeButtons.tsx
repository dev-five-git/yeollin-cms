'use client'

import { Flex, Text } from '@devup-ui/react'
import { useQuery } from '@tanstack/react-query'
import { useState } from 'react'

import { Button } from '@/components/common/Button'
import { NameList } from '@/components/common/NameList'
import { Question } from '@/components/common/Question'
import type { ContentEntry } from '@/lib/content'
import { ContentRequestError, useMutate } from '@/lib/content'
import { accountNameQuery } from '@/lib/content-edit'
import type { Locale } from '@/lib/locale'
import { siteQuery } from '@/lib/site'
import { showToast } from '@/lib/toast'

import type { Board } from './api'
import { ChangesDialog } from './ChangesDialog'
import { type Change, changesOf } from './post-changes'
import { loadChanges, POSTS_API } from './posts-api'
import type { PostsText } from './posts-text'
import { reviewText } from './review-text'
import { localTime } from './site-time'

/** For changes that visitors do not see yet. Figma: 260:74279, 260:82350. */
export function ChangeButtons({
  board,
  entry,
  locale,
  locked,
  replace,
  text,
  timeZone,
}: {
  board: Board
  entry: ContentEntry
  locale: Locale
  locked: boolean
  replace: (answer: unknown) => void
  text: PostsText
  timeZone: string
}) {
  const { changedBy, cancel, compare, drop } = reviewText(locale)
  const owner = useQuery(siteQuery).data?.defaultLocale ?? 'ko'
  const mutate = useMutate()
  const edit = entry.own?.changed
  const person = useQuery({
    ...accountNameQuery(edit?.editedBy ?? ''),
    enabled: Boolean(edit),
  }).data
  const [changes, setChanges] = useState<Change[] | null>(null)
  const [dropping, setDropping] = useState(false)
  const [busy, setBusy] = useState(false)
  if (!edit) return null
  const planned = entry.own?.state === 'scheduled'

  const open = async () => {
    setBusy(true)
    try {
      const loaded = await loadChanges(entry.id)
      setChanges(
        changesOf(loaded, board, { compare, locale, owner, text, timeZone }),
      )
    } catch {
      showToast(compare.failed, 'error')
    }
    setBusy(false)
  }
  const forget = async () => {
    setBusy(true)
    try {
      replace(await mutate(`${POSTS_API}/${entry.id}/changes`, 'DELETE'))
      showToast(drop.done)
    } catch (cause) {
      const code =
        cause instanceof ContentRequestError ? cause.body.code : undefined
      showToast(
        code === 'IN_REVIEW'
          ? reviewText(locale).reasons.IN_REVIEW
          : drop.failed,
        'error',
      )
    }
    setDropping(false)
    setBusy(false)
  }

  return (
    <Flex flexWrap="wrap" gap="8px">
      <Button
        disabled={busy}
        onClick={() => void open()}
        size="sm"
        variant="secondary"
      >
        {planned ? compare.approved : compare.open}
      </Button>
      {!locked && (
        <Button
          disabled={busy}
          onClick={() => setDropping(true)}
          size="sm"
          variant="dangerSecondary"
        >
          {drop.open}
        </Button>
      )}
      {changes && (
        <ChangesDialog
          changes={changes}
          edit={edit}
          note={
            !board.approvalEnabled
              ? compare.noteFree
              : planned
                ? compare.noteApproved
                : compare.note
          }
          onClose={() => setChanges(null)}
          planned={planned}
          text={compare}
          timeZone={timeZone}
        />
      )}
      {dropping && (
        <Question
          busy={busy}
          cancel={cancel}
          confirm={drop.confirm}
          danger
          onClose={() => setDropping(false)}
          onConfirm={() => void forget()}
          title={drop.title}
        >
          <NameList
            more={String}
            names={[
              changedBy(
                person ?? edit.editedBy,
                localTime(edit.editedAt, timeZone),
              ),
            ]}
          />
          <Text color="$text" typography="body" wordBreak="keep-all">
            {planned ? drop.noteApproved : drop.note}
          </Text>
        </Question>
      )}
    </Flex>
  )
}
