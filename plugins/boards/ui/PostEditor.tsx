'use client'

import { Checkbox } from '@devup-ui/components'
import { Flex, Text, VStack } from '@devup-ui/react'
import { useQuery } from '@tanstack/react-query'

import { Badge } from '@/components/common/Badge'
import { SelectField } from '@/components/common/SelectField'
import { ContentEditor } from '@/components/content/ContentEditor'
import { InfoRows } from '@/components/content/InfoRows'
import type { OwnEditor } from '@/components/content/own-editor'
import { SideCard } from '@/components/content/SideCard'
import { useLocale } from '@/lib/locale'
import { siteQuery } from '@/lib/site'

import { type Board, nameOf } from './api'
import { parsePost, POSTS_API } from './posts-api'
import { postsText, STATUS_TONES } from './posts-text'

const BLANK = { body: { html: '' }, heroAlt: '', heroImage: null }

/** Writes a post in every language. Figma: CT-04 (10:29164). */
export function PostEditor({
  board,
  id,
  language,
  listAddress,
  onClose,
  onCreated,
}: {
  board: Board
  /** Null for a new one. */
  id: string | null
  language: string | null
  listAddress: string
  onClose: () => void
  onCreated: (id: string) => void
}) {
  const locale = useLocale()
  const text = postsText(locale)
  const site = useQuery(siteQuery).data
  const owner = site?.defaultLocale ?? 'ko'
  const time = (value: string) =>
    new Intl.DateTimeFormat('sv-SE', {
      dateStyle: 'short',
      timeStyle: 'short',
      timeZone: site?.timeZone ?? 'Asia/Seoul',
    }).format(new Date(value))

  const categories = [
    { label: text.noCategory, value: '' },
    ...board.categories.map((category) => ({
      label: nameOf(category.names, locale, owner),
      value: category.id,
    })),
  ]

  const own: OwnEditor = {
    cards: ({ change, editor, entry, values }) => {
      const live = entry?.status === 'published'
      return (
        <>
          {(live || board.pinningEnabled) && (
            <SideCard title={text.publication}>
              {live && (
                <InfoRows
                  rows={[
                    [
                      text.shared.columns.status,
                      <Flex key="status">
                        <Badge tone="success">{text.statuses.published}</Badge>
                      </Flex>,
                    ],
                    [
                      text.publishedAt,
                      entry.publishedAt ? time(entry.publishedAt) : '-',
                    ],
                    [
                      text.savedAt,
                      [time(entry.updatedAt), editor]
                        .filter(Boolean)
                        .join(' · '),
                    ],
                  ]}
                />
              )}
              {board.pinningEnabled && (
                <VStack gap="8px">
                  <Text color="$title" typography="body600">
                    {text.pinning}
                  </Text>
                  <Flex>
                    <Checkbox
                      checked={values.pinned === true}
                      onChange={(pinned) => change({ pinned })}
                    >
                      {text.pinToTop}
                    </Checkbox>
                  </Flex>
                </VStack>
              )}
            </SideCard>
          )}
          {board.categoriesEnabled && (
            <SideCard title={text.category}>
              <SelectField
                hideLabel
                id="post-category"
                label={text.category}
                onChange={(categoryId) => change({ categoryId })}
                options={categories}
                value={String(values.categoryId)}
              />
            </SideCard>
          )}
        </>
      )
    },
    describe: ({ categoryId, pinned }) => [
      {
        label: text.category,
        value:
          categories.find(({ value }) => value === categoryId)?.label ?? '',
      },
      { label: text.pinning, value: pinned ? text.pinned : text.notPinned },
    ],
    initial: { categoryId: '', pinned: false },
    parse: parsePost,
    place: { boardId: board.id },
    publishable: !board.approvalEnabled,
    statusOf: ({ firstPublishedAt, status }) => {
      const shown =
        status === 'draft' && firstPublishedAt ? 'unpublished' : status
      return { label: text.statuses[shown], tone: STATUS_TONES[shown] }
    },
    thing: text.thing,
    words: (entry) => ({
      ...text.editor,
      ...(!entry?.firstPublishedAt && { save: text.saveDraft }),
    }),
  }

  return (
    <ContentEditor
      apiPath={POSTS_API}
      defaultValue={BLANK}
      id={id}
      label="Posts"
      labelKo="글"
      language={language}
      listAddress={listAddress}
      onClose={onClose}
      onCreated={onCreated}
      own={own}
      schema={{}}
    />
  )
}
