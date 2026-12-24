'use client'

import { Checkbox } from '@devup-ui/components'
import { Box, Flex, Text, VStack } from '@devup-ui/react'
import { CheckCircleIcon } from '@phosphor-icons/react/dist/ssr/CheckCircle'
import { type ReactNode, useState } from 'react'

import { Badge } from '@/components/common/Badge'
import { DayField } from '@/components/common/DayField'
import { FieldError } from '@/components/common/Field'
import { RadioGroup } from '@/components/common/RadioGroup'
import { Switch } from '@/components/common/Switch'
import { TimeField } from '@/components/common/TimeField'
import { InfoRows } from '@/components/content/InfoRows'
import type { OwnEditor } from '@/components/content/own-editor'
import { SideCard } from '@/components/content/SideCard'
import type { Locale } from '@/lib/locale'
import { timeZoneName } from '@/lib/setup'

import type { Board } from './api'
import { ChangeButtons } from './ChangeButtons'
import type { PostStatus } from './posts-api'
import { type PostsText, STATUS_TONES } from './posts-text'
import { reviewText } from './review-text'
import { localTime } from './site-time'

function Part({
  children,
  error,
  id,
  title,
}: {
  children: ReactNode
  error?: string
  id: string
  title: string
}) {
  return (
    <VStack gap="8px" id={id}>
      <Text color="$title" typography="body600">
        {title}
      </Text>
      {children}
      {error && <FieldError id={id}>{error}</FieldError>}
    </VStack>
  )
}

/**
 * When a post is on the site, and where in the list. Figma: 10:29164, 260:74279,
 * 260:76311.
 */
export function PublicationCard({
  board,
  change,
  editor,
  entry,
  errors,
  locale,
  locked,
  replace,
  text,
  timeZone,
  values,
}: Parameters<OwnEditor['cards']>[0] & {
  board: Board
  locale: Locale
  text: PostsText
  timeZone: string
}) {
  const status = (entry?.own?.state ?? 'draft') as PostStatus
  const past = status === 'published' || status === 'ended'
  const endsOn = String(values.endsOn)
  const starts = String(values.publishAt)
  const [day, time] = starts ? localTime(starts, timeZone).split(' ') : []
  const [opened] = useState(() => Date.now())
  const dayAfter = (days: number) =>
    localTime(
      new Date(opened + days * 86_400_000).toISOString(),
      timeZone,
    ).split(' ')[0]
  const today = dayAfter(0)
  const first = day && day > today ? day : today
  // A board that does not use it leaves it where someone has set it before.
  const ends = board.periodsEnabled || Boolean(entry?.own?.values.endsOn)
  if (past && !ends && !board.pinningEnabled && !entry) return null
  const changed = Boolean(entry?.own?.changed)
  const review = reviewText(locale)

  return (
    <SideCard title={text.publication}>
      {board.approvalEnabled && (
        <Flex
          alignItems="center"
          bg="$warningBg"
          borderRadius="8px"
          color="$warning"
          gap="8px"
          px="12px"
          py="8px"
        >
          <CheckCircleIcon aria-hidden="true" size={16} />
          <Text typography="caption600" wordBreak="keep-all">
            {review.needsApproval}
          </Text>
        </Flex>
      )}
      {entry && (past || changed) && (
        <InfoRows
          rows={[
            [
              text.shared.columns.status,
              <Flex key="status">
                <Badge tone={STATUS_TONES[status]}>
                  {text.statuses[status]}
                </Badge>
              </Flex>,
            ],
            ...(past
              ? [
                  [
                    text.publishedAt,
                    entry.publishedAt
                      ? localTime(entry.publishedAt, timeZone)
                      : '-',
                  ] satisfies [string, string],
                ]
              : []),
            [
              changed ? review.changedRow : text.savedAt,
              [localTime(entry.updatedAt, timeZone), editor]
                .filter(Boolean)
                .join(' · '),
            ],
          ]}
        />
      )}
      {entry && changed && (
        <ChangeButtons
          board={board}
          entry={entry}
          locale={locale}
          locked={locked}
          replace={replace}
          text={text}
          timeZone={timeZone}
        />
      )}
      {!past && (
        <Part
          error={errors.publishAt}
          id="content-publishAt"
          title={text.method}
        >
          <RadioGroup
            disabled={locked}
            gap="10px"
            label={text.method}
            name="post-method"
            onChange={(method) =>
              change({
                publishAt: method === 'planned' ? `${dayAfter(1)}T09:00` : '',
              })
            }
            options={[
              { label: text.atOnce, value: 'at-once' },
              { label: text.planned, value: 'planned' },
            ]}
            value={starts ? 'planned' : 'at-once'}
            vertical
          />
          {day && time && (
            <>
              <Flex gap="8px">
                <Box flex="1" minW="0">
                  <DayField
                    disabled={locked}
                    invalid={Boolean(errors.publishAt)}
                    label={text.day}
                    locale={locale}
                    min={today}
                    onChange={(next) =>
                      change({ publishAt: `${next}T${time}` })
                    }
                    tooEarly={text.pastTime}
                    value={day}
                  />
                </Box>
                <Box flex="1" minW="0">
                  <TimeField
                    disabled={locked}
                    invalid={Boolean(errors.publishAt)}
                    label={text.time}
                    locale={locale}
                    onChange={(next) => change({ publishAt: `${day}T${next}` })}
                    value={time}
                  />
                </Box>
              </Flex>
              <Text color="$caption" typography="caption">
                {text.zone(timeZoneName(timeZone, locale))}
              </Text>
            </>
          )}
        </Part>
      )}
      {ends && (
        <Part error={errors.endsOn} id="content-endsOn" title={text.period}>
          <Switch
            checked={Boolean(endsOn)}
            disabled={locked}
            label={text.setEnd}
            onChange={(on) => change({ endsOn: on ? first : '' })}
          >
            {text.setEnd}
          </Switch>
          {endsOn && (
            <>
              <Box w={['100%', '138px']}>
                <DayField
                  disabled={locked}
                  invalid={Boolean(errors.endsOn)}
                  label={text.lastDay}
                  locale={locale}
                  min={first}
                  onChange={(next) => change({ endsOn: next })}
                  tooEarly={
                    text.endTooEarly[starts && !past ? 'planned' : 'atOnce']
                  }
                  value={endsOn}
                />
              </Box>
              <Text color="$caption" typography="caption">
                {text.untilMidnight}
              </Text>
            </>
          )}
        </Part>
      )}
      {board.pinningEnabled && (
        <Part id="content-pinned" title={text.pinning}>
          <Flex>
            <Checkbox
              checked={values.pinned === true}
              disabled={locked}
              onChange={(pinned) => change({ pinned })}
            >
              <Text color={locked ? '$gray400' : '$text'} typography="body">
                {text.pinToTop}
              </Text>
            </Checkbox>
          </Flex>
        </Part>
      )}
    </SideCard>
  )
}
