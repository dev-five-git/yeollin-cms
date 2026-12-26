'use client'

import { Text, VStack } from '@devup-ui/react'
import { NoteIcon } from '@phosphor-icons/react/dist/ssr/Note'
import { PlusIcon } from '@phosphor-icons/react/dist/ssr/Plus'
import { TrashIcon } from '@phosphor-icons/react/dist/ssr/Trash'
import { useQuery } from '@tanstack/react-query'
import { useSearchParams } from 'next/navigation'
import { useState } from 'react'

import { Button } from '@/components/common/Button'
import { IconButton } from '@/components/common/IconButton'
import { PageBody } from '@/components/layout/PageBody'
import {
  CellText,
  EntryLink,
  EntryTable,
  SkeletonLine,
} from '@/components/list/EntryTable'
import { ListMessage } from '@/components/list/ListMessage'
import { ListPages } from '@/components/list/ListPages'
import { oneLine } from '@/components/list/table'
import { timeAt } from '@/lib/days'
import { useVisit } from '@/lib/leave'
import { useLocale } from '@/lib/locale'
import { siteQuery } from '@/lib/site'

import { type Memo, memosQuery } from './api'
import { DeleteMemo } from './DeleteMemo'
import { MemoDialog } from './MemoDialog'
import { memosText } from './memos-text'

const PAGE = '/example-memo-plugin'
const addressOf = (id: string) => `${PAGE}?edit=${id}`

/** Every memo, and one of them in a dialog if the address names it. */
export function Memos() {
  const text = memosText(useLocale())
  const visit = useVisit()
  const open = useSearchParams().get('edit')
  const timeZone = useQuery(siteQuery).data?.timeZone ?? 'Asia/Seoul'
  const { data, error, isPlaceholderData, refetch } = useQuery(memosQuery)
  const [deleting, setDeleting] = useState<Memo>()
  const total = data?.length ?? 0

  const day = ({ updatedAt }: Memo) => timeAt(updatedAt, timeZone).slice(0, 10)
  const title = (memo: Memo) => (
    <EntryLink href={addressOf(memo.id)}>{memo.title}</EntryLink>
  )
  const addButton = (
    <Button
      icon={<PlusIcon aria-hidden="true" size={20} />}
      onClick={() => visit(addressOf('new'))}
    >
      {text.add}
    </Button>
  )

  return (
    <PageBody action={addButton} title={text.title}>
      <VStack gap={['12px', '16px']}>
        <EntryTable
          addressOf={addressOf}
          card={(memo) => (
            <>
              {title(memo)}
              <Text {...oneLine} color="$caption" typography="caption">
                {memo.content}
              </Text>
              <Text color="$caption" typography="caption">
                {day(memo)}
              </Text>
            </>
          )}
          cardSkeleton={
            <>
              <SkeletonLine typography="body600" width="160px" />
              <SkeletonLine typography="caption" width="200px" />
            </>
          }
          columns={[
            // The one without a width takes what the others leave.
            {
              cell: (memo) => (
                <VStack gap="2px">
                  {title(memo)}
                  <Text {...oneLine} color="$caption" typography="caption">
                    {memo.content}
                  </Text>
                </VStack>
              ),
              key: 'title',
              title: text.titleField,
            },
            {
              cell: (memo) => <CellText>{day(memo)}</CellText>,
              key: 'updated',
              title: text.updated,
              width: '140px',
            },
          ]}
          empty={
            <ListMessage icon={<NoteIcon size={24} />} title={text.empty}>
              {addButton}
            </ListMessage>
          }
          entries={data}
          failed={Boolean(error)}
          filtered={false}
          label={text.label}
          minW="560px"
          nameOf={(memo) => memo.title}
          onClear={() => {}}
          onRetry={() => void refetch()}
          rowAction={{
            of: (memo) => (
              <IconButton
                aria-label={text.deleteOf(memo.title)}
                data-delete=""
                onClick={() => setDeleting(memo)}
              >
                <TrashIcon aria-hidden="true" size={20} />
              </IconButton>
            ),
            title: text.delete,
          }}
          rowHeight="64px"
          stale={isPlaceholderData}
          total={total}
          totalText={text.total(total)}
        />
        {total > 0 && (
          <ListPages
            onChange={() => {}}
            page={1}
            pageSize={total}
            total={total}
            totalText={text.total(total)}
          />
        )}
      </VStack>
      {open && data && (
        <MemoDialog
          key={open}
          isNew={open === 'new'}
          memo={data.find(({ id }) => id === open)}
          onClose={() => visit(PAGE, { replace: true })}
          text={text}
        />
      )}
      {deleting && (
        <DeleteMemo
          index={data?.findIndex(({ id }) => id === deleting.id) ?? 0}
          memo={deleting}
          onClose={() => setDeleting(undefined)}
          text={text}
        />
      )}
    </PageBody>
  )
}
