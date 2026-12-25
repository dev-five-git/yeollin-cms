'use client'

import { useQuery } from '@tanstack/react-query'

import { Alert } from '@/components/common/Alert'
import { SelectField } from '@/components/common/SelectField'
import { ContentEditor } from '@/components/content/ContentEditor'
import type { OwnEditor } from '@/components/content/own-editor'
import { SideCard } from '@/components/content/SideCard'
import { useKeepsDeleted } from '@/components/layout/build-context'
import { useLocale } from '@/lib/locale'
import { nameOf } from '@/lib/names'
import { siteQuery } from '@/lib/site'

import { type Board } from './api'
import { Attachments } from './Attachments'
import { deletionEffect, keepNote } from './post-effects'
import {
  attachmentsOf,
  isOnSite,
  parsePost,
  POSTS_API,
  type PostStatus,
} from './posts-api'
import { postsText, STATUS_TONES } from './posts-text'
import { PublicationCard } from './PublicationCard'
import { CHANGE_TONES, reviewText } from './review-text'
import { ReviewNotice } from './ReviewNotice'
import { localTime } from './site-time'

const BLANK = { body: { html: '' }, heroAlt: '', heroImage: null }

/** Writes a post in every language. Figma: CT-04 (10:29164). */
export function PostEditor({
  board,
  id,
  isAdmin,
  language,
  listAddress,
  onClose,
  onCreated,
}: {
  board: Board
  /** Null for a new one. */
  id: string | null
  /** Whether this person can change the settings of boards. */
  isAdmin: boolean
  language: string | null
  listAddress: string
  onClose: () => void
  onCreated: (id: string) => void
}) {
  const locale = useLocale()
  const text = postsText(locale)
  const site = useQuery(siteQuery).data
  const owner = site?.defaultLocale ?? 'ko'
  const timeZone = site?.timeZone ?? 'Asia/Seoul'

  const categories = [
    { label: text.noCategory, value: '' },
    ...board.categories.map((category) => ({
      label: nameOf(category.names, locale, owner),
      value: category.id,
    })),
  ]

  const review = reviewText(locale)
  const keepsDeleted = useKeepsDeleted()
  const { approvalEnabled } = board

  const own: OwnEditor = {
    approval: approvalEnabled ? review.approval : undefined,
    cards: (tools) => (
      <>
        <PublicationCard
          {...tools}
          board={board}
          locale={locale}
          text={text}
          timeZone={timeZone}
        />
        {board.categoriesEnabled && (
          <SideCard title={text.category}>
            <SelectField
              disabled={tools.locked}
              hideLabel
              id="post-category"
              label={text.category}
              onChange={(categoryId) => tools.change({ categoryId })}
              options={categories}
              value={String(tools.values.categoryId)}
            />
          </SideCard>
        )}
      </>
    ),
    changesOf: ({ own: known }) => {
      if (!known?.changed) return undefined
      const state = known.review?.state ?? 'edited'
      return { label: review.apart[state], tone: CHANGE_TONES[state] }
    },
    confirmChanges: ({ own: known, publishedAt }, person) => {
      const { confirm, note, noteFirst, title } = review.applying
      return {
        confirm,
        name: review.changedBy(
          person,
          localTime(known?.changed?.editedAt ?? '', timeZone),
        ),
        note:
          known?.state === 'scheduled' && publishedAt
            ? noteFirst(localTime(publishedAt, timeZone))
            : note,
        title,
      }
    },
    deletionEffect: ({ own: known, publishedAt }) =>
      deletionEffect(
        [{ publishedAt, status: (known?.state ?? 'draft') as PostStatus }],
        board,
        text,
        timeZone,
      ) +
      (known?.changed
        ? `${keepsDeleted ? ` ${review.effects.deleteOne}` : ''}\n${keepNote(known, review)}`
        : ''),
    describe: ({ attachments, categoryId, endsOn, pinned, publishAt }) => [
      {
        label: text.attachments.title,
        value:
          attachmentsOf({ attachments })
            .map(({ name }) => name)
            .join(', ') || text.attachments.none,
      },
      {
        label: text.category,
        value:
          categories.find(({ value }) => value === categoryId)?.label ?? '',
      },
      {
        label: text.method,
        value: publishAt
          ? text.plannedFor(localTime(String(publishAt), timeZone))
          : text.atOnce,
      },
      { label: text.lastDay, value: String(endsOn) || text.stays },
      { label: text.pinning, value: pinned ? text.pinned : text.notPinned },
    ],
    fields: (tools) => <Attachments {...tools} board={board} text={text} />,
    initial: {
      attachments: [],
      categoryId: '',
      endsOn: '',
      pinned: false,
      publishAt: '',
    },
    notice: (entry) => (
      <>
        {!board.public && isOnSite(entry.own?.state) && (
          <Alert
            description={text.privateHelp[isAdmin ? 'admin' : 'user']}
            title={text.privateNote}
            tone="info"
          />
        )}
        <ReviewNotice
          board={board}
          entry={entry}
          locale={locale}
          text={text}
          timeZone={timeZone}
        />
      </>
    ),
    parse: parsePost,
    place: { boardId: board.id },
    reasons: review.reasons,
    refusals: (entry, { publishAt }) => {
      const state = entry?.own?.state
      const waits = publishAt && state !== 'published' && state !== 'ended'
      return {
        ATTACHMENTS_DISABLED: {
          message: text.attachments.refused.disabled,
          value: 'attachments',
        },
        END_TOO_EARLY: {
          message: text.endTooEarly[waits ? 'planned' : 'atOnce'],
          value: 'endsOn',
        },
        PAST_TIME: { message: text.pastTime, value: 'publishAt' },
        TOO_MANY_ATTACHMENTS: {
          message: text.attachments.refused.many,
          value: 'attachments',
        },
        UNKNOWN_ATTACHMENT: {
          message: text.attachments.refused.lost,
          value: 'attachments',
        },
      }
    },
    request: ({ attachments, ...values }) => ({
      ...values,
      ...(attachments !== undefined && {
        attachments: attachmentsOf({ attachments }).map(({ id }) => id),
      }),
    }),
    shared: text.shared,
    statusOf: ({ own: known }) => {
      const shown = (known?.state ?? 'draft') as PostStatus
      return { label: text.statuses[shown], tone: STATUS_TONES[shown] }
    },
    thing: text.thing,
    words: (entry, values) => {
      const known = entry?.own
      const state = known?.state ?? 'draft'
      const planned = state === 'scheduled'
      const time = planned ? localTime(entry?.publishedAt ?? '', timeZone) : ''
      const hidden = state === 'ended' || !board.public
      const { effects } = review
      return {
        ...text.editor,
        ...(hidden && { unpublishNote: text.effects.hidden }),
        ...(planned && {
          ...text.cancelPlan,
          unpublishNote: text.plannedNote(time),
          // It does not wait any longer once that is saved.
          ...(!values.publishAt && !approvalEnabled && text.publishAtOnce),
        }),
        ...(planned &&
          approvalEnabled && {
            unpublishNote: effects.cancelPlanOnly(time),
            unpublishNote2: '',
          }),
        ...(known?.changed && {
          unpublishNote: planned
            ? effects.cancelPlan(time)
            : hidden
              ? effects.hidden
              : effects.unpublish,
          unpublishNote2: keepNote(known, review),
        }),
        ...(Boolean(values.publishAt) && { published: text.plannedToast }),
        ...(['draft', 'rejected'].includes(state) && { save: text.saveDraft }),
        ...(approvalEnabled &&
          entry?.status === 'published' && { save: review.saveChanges }),
      }
    },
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
