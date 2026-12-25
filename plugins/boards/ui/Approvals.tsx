'use client'

import { Checkbox } from '@devup-ui/components'
import { Box, Button as Plain, Flex, Grid, Text, VStack } from '@devup-ui/react'
import { ArrowCounterClockwiseIcon } from '@phosphor-icons/react/dist/ssr/ArrowCounterClockwise'
import { CheckCircleIcon } from '@phosphor-icons/react/dist/ssr/CheckCircle'
import { WifiSlashIcon } from '@phosphor-icons/react/dist/ssr/WifiSlash'
import { useQueries, useQuery, useQueryClient } from '@tanstack/react-query'
import { usePathname, useRouter, useSearchParams } from 'next/navigation'
import { Suspense, useEffect, useRef, useState } from 'react'

import { BottomBar } from '@/components/common/BottomBar'
import { Button } from '@/components/common/Button'
import { SelectField } from '@/components/common/SelectField'
import { PageBody } from '@/components/layout/PageBody'
import { listText } from '@/components/list/list-text'
import { ListMessage } from '@/components/list/ListMessage'
import { SelectionBar } from '@/components/list/SelectionBar'
import { forgetLists } from '@/lib/content'
import { accountNameQuery } from '@/lib/content-edit'
import { useLocale } from '@/lib/locale'
import { nameOf } from '@/lib/names'
import { useCurrentUser } from '@/lib/session'
import { siteQuery } from '@/lib/site'
import { dismissError, showToast } from '@/lib/toast'

import { boardsQuery } from './api'
import { ApprovalInfo, DecideButtons, warningsOf } from './ApprovalInfo'
import { ApprovalList } from './ApprovalList'
import { ApprovalPost } from './ApprovalPost'
import { approvalsText } from './approvals-text'
import { ApproveDialog, RejectDialog } from './DecideDialog'
import { postsText } from './posts-text'
import { shortTime } from './review-facts'
import {
  decideReviews,
  outcomeOf,
  outcomeQuery,
  type Review,
  reviewsQuery,
  type ReviewState,
} from './reviews-api'
import { localTime } from './site-time'

type How = 'approve' | 'reject'

/** What waits for an approval. Figma: CT-14 (10:32684). */
export function Approvals() {
  return (
    // The address is only known in the browser.
    <Suspense>
      <Screen />
    </Suspense>
  )
}

const keyOf = ({ id, review }: Review) => `${id} ${review.requestedAt}`
const cardOf = (id: string) => `approval-${id}`
/** What people read once nothing is left. */
const NOTHING_LEFT = 'approval-nothing-left'
/** Of the tab that is chosen. */
const TAB = 'approval-tab'

function Screen() {
  const locale = useLocale()
  const text = approvalsText(locale)
  const words = postsText(locale)
  const lists = listText(locale)
  const client = useQueryClient()
  const router = useRouter()
  const pathname = usePathname()
  const params = useSearchParams()
  const me = useCurrentUser()?.username
  const site = useQuery(siteQuery).data
  const owner = site?.defaultLocale ?? 'ko'
  const timeZone = site?.timeZone ?? 'Asia/Seoul'
  const boards = useQuery(boardsQuery).data
  const needing = boards?.filter(({ approvalEnabled }) => approvalEnabled)

  const state: ReviewState =
    params.get('state') === 'rejected' ? 'rejected' : 'requested'
  const board = needing?.find(({ slug }) => slug === params.get('board'))
  const opened = params.get('post')
  const query = useQuery(reviewsQuery(state, board?.id))
  const { data, error, isPlaceholderData, refetch } = query
  /** Requests that this person has just decided about, until the list knows. */
  const [decided, setDecided] = useState<string[]>([])
  const reviews = (data?.reviews ?? []).filter(
    ({ review }) =>
      review.state === 'rejected' || !decided.includes(review.requestedAt),
  )

  /** Requests, not posts: another request may be about something nobody has seen. */
  const [selected, setSelected] = useState<string[]>([])
  const [busy, setBusy] = useState(false)
  const [asking, setAsking] = useState<{ how: How; reviews: Review[] } | null>(
    null,
  )
  /** What the person looks at, and when it was requested then. */
  const [last, setLast] = useState<{
    list: string
    review: Review
    since: string
  } | null>(null)
  /** Whether going back closes the post, as it was opened from here. */
  const pushed = useRef(false)
  useEffect(() => dismissError, [])
  /** What gets the focus as soon as it is on the screen. */
  const focusing = useRef<string | null>(null)
  useEffect(() => {
    if (busy || !focusing.current) return
    const element =
      document.getElementById(focusing.current) ?? document.getElementById(TAB)
    // A small screen shows the list once the post is closed.
    if (element && !element.offsetParent) return
    focusing.current = null
    element?.focus()
  })

  // Another tab starts with its own first one.
  const list = [state, board?.id].join()
  const viewed = last?.list === list ? last : null
  const id = opened ?? viewed?.review.id ?? reviews[0]?.id
  const found = reviews.find((review) => review.id === id)
  if (found && !isPlaceholderData && viewed?.review !== found) {
    setLast({
      list,
      review: found,
      since:
        viewed?.review.id === found.id
          ? viewed.since
          : found.review.requestedAt,
    })
  }
  // Stays on the screen after someone else has decided about it.
  const shown =
    found ?? (viewed && viewed.review.id === id ? viewed.review : undefined)
  const gone = Boolean(shown && data && !isPlaceholderData && !found)
  const outcome = useQuery({ ...outcomeQuery(id), enabled: gone }).data
  const again =
    shown?.id === viewed?.review.id &&
    shown?.review.requestedAt !== viewed?.since
  const mine = ({ review }: Review) => review.requestedBy === me
  const chosen = reviews.filter(
    (review) => selected.includes(keyOf(review)) && !mine(review),
  )
  const choosable = reviews.filter((review) => !mine(review))

  const people = [
    ...new Set(
      [...reviews, ...(shown ? [shown] : [])].flatMap(({ review }) =>
        [review.requestedBy, review.decidedBy].filter((one) => one !== null),
      ),
    ),
  ]
  const names = useQueries({ queries: people.map(accountNameQuery) })
  const personOf = (username: string) =>
    names[people.indexOf(username)]?.data ?? username
  const boardOf = ({ boardId }: Review) =>
    boards?.find((one) => one.id === boardId)
  const boardName = (review: Review) =>
    nameOf(boardOf(review)?.names ?? {}, locale, owner)
  const titleOf = ({ title }: Review) => title || words.shared.untitled
  const nameIn = (review: Review) =>
    [
      titleOf(review),
      boardName(review),
      personOf(review.review.requestedBy),
    ].join(' · ')

  const go = (
    changes: Record<string, string | null>,
    how: 'push' | 'replace' = 'replace',
  ) => {
    const next = new URLSearchParams(params)
    for (const [name, value] of Object.entries(changes)) {
      if (value === null) next.delete(name)
      else next.set(name, value)
    }
    router[how](next.size > 0 ? `${pathname}?${next}` : pathname)
  }
  /** Another list starts with its first one. */
  const change = (changes: Record<string, string | null>) => {
    setSelected([])
    setLast(null)
    pushed.current = false
    go({ post: null, ...changes })
  }
  const open = (review: Review) => {
    if (review.id === opened) return
    if (!opened) pushed.current = true
    go({ post: review.id }, opened ? 'replace' : 'push')
  }
  const close = () => {
    if (pushed.current) router.back()
    else go({ post: null })
    pushed.current = false
    if (id) focusing.current = cardOf(id)
  }

  /** Lists, counts, and the dashboard know something else now. */
  const reload = async () => {
    forgetLists(client)
    await client.invalidateQueries({ queryKey: boardsQuery.queryKey })
  }

  const decide = async (how: How, targets: Review[], reason?: string) => {
    if (busy) return
    setBusy(true)
    const failed: { id: string; reason: string }[] = []
    try {
      const answer = await decideReviews(how, targets, reason)
      const done = answer.decided.length
      setDecided(
        targets
          .filter((target) => answer.decided.includes(target.id))
          .map(({ review }) => review.requestedAt),
      )
      for (const target of targets) {
        if (answer.decided.includes(target.id)) continue
        const missing = answer.unfinished.includes(target.id)
        const own = answer.own.includes(target.id)
        const now = missing || own ? 'again' : await outcomeOf(target.id)
        failed.push({
          id: target.id,
          reason: missing
            ? text.unfinished
            : own
              ? text.ownReason
              : now === 'again'
                ? text.again.reason
                : now.how === 'cancelled'
                  ? text.cancelled
                  : text.handled.reason,
        })
      }
      setAsking(null)
      // Goes on with the next one, or with the one before if there is none.
      const isLeft = ({ id: one }: Review) => !answer.decided.includes(one)
      const over = shown && !isLeft(shown) ? shown : targets[0]
      const place = reviews.findIndex(({ id: one }) => one === over.id)
      const next = isLeft(over)
        ? over
        : (reviews.slice(place + 1).find(isLeft) ??
          reviews.slice(0, Math.max(place, 0)).findLast(isLeft))
      focusing.current = next ? cardOf(next.id) : NOTHING_LEFT
      if (over === shown && !isLeft(over)) {
        setLast(
          next ? { list, review: next, since: next.review.requestedAt } : null,
        )
        if (opened) go({ post: null })
        pushed.current = false
      }
      setSelected((current) =>
        targets.length > 1
          ? // One that was requested again has to be looked at first.
            targets
              .filter(({ id: one }) => failed.some((left) => left.id === one))
              .map(keyOf)
          : current.filter((key) => key !== keyOf(targets[0])),
      )
      await reload()
      if (failed.length === 0) showToast(text.decided[how](done))
      else if (targets.length > 1 || answer.unfinished.length > 0) {
        report(how, done, targets, failed)
      }
    } catch {
      setAsking(null)
      focusing.current = cardOf(targets[0].id)
      showToast(text.failedTo[how], 'error')
    }
    setBusy(false)
  }

  /** Names those that are left, with the reason for each. */
  const report = (
    how: How,
    done: number,
    targets: Review[],
    failed: { id: string; reason: string }[],
  ) => {
    const reasons = [...new Set(failed.map(({ reason }) => reason))]
    showToast(
      [
        text.partly[how](done, failed.length),
        ...reasons.map((reason) => {
          const same = failed.filter((one) => one.reason === reason)
          const first = targets.find((target) => target.id === same[0].id)
          const name = first ? titleOf(first) : ''
          const others = same.length > 1 ? ` ${text.more(same.length - 1)}` : ''
          return `${name}${others}: ${reason}`
        }),
      ].join('\n'),
      'error',
    )
  }

  const total = Object.values(data?.counts ?? {}).reduce(
    (sum, count) => sum + count,
    0,
  )
  const tabs = [
    { count: total, label: text.all, slug: null },
    ...(needing ?? []).map(({ id: one, names: called, slug }) => ({
      count: data?.counts[one] ?? 0,
      label: nameOf(called, locale, owner),
      slug,
    })),
  ]
  const stateField = (place: string) => (
    <SelectField
      hideLabel
      id={`approval-state-${place}`}
      label={text.state}
      onChange={(value) =>
        change({ state: value === 'rejected' ? value : null })
      }
      options={(['requested', 'rejected'] as const).map((value) => ({
        label: text.states[value],
        value,
      }))}
      value={state}
    />
  )
  const empty = data && data.total === 0 && !shown
  const message =
    error && !data ? (
      <ListMessage
        failed
        icon={<WifiSlashIcon size={24} />}
        title={lists.failed}
      >
        <Button
          icon={<ArrowCounterClockwiseIcon aria-hidden="true" size={20} />}
          onClick={() => void refetch()}
          variant="secondary"
        >
          {lists.retry}
        </Button>
      </ListMessage>
    ) : empty ? (
      <ListMessage
        icon={<CheckCircleIcon size={24} />}
        title={text.empty[state]}
        titleId={NOTHING_LEFT}
      />
    ) : null
  const buttons = shown && (
    <DecideButtons
      disabled={busy || mine(shown) || gone}
      onApprove={() => void decide('approve', [shown])}
      onReject={() => setAsking({ how: 'reject', reviews: [shown] })}
      text={text}
    />
  )
  // Nobody can approve their own, so there is nothing to look at again.
  const warnings =
    shown && warningsOf(shown, again && !mine(shown), text, timeZone)
  const detailOf = (review: Review) => {
    const { decidedAt, decidedBy, requestedAt, requestedBy } = review.review
    return [
      boardName(review),
      personOf(requestedBy),
      state === 'rejected' && decidedAt
        ? text.rejectedBy(
            personOf(decidedBy ?? ''),
            shortTime(decidedAt, timeZone),
          )
        : shortTime(requestedAt, timeZone),
    ].join(' · ')
  }
  const all = choosable.length > 0 && chosen.length === choosable.length
  const heading = text.list[state](data?.total ?? 0)

  return (
    <PageBody
      item={opened && shown ? { onBack: close } : undefined}
      title={text.title}
    >
      <Flex
        alignItems="center"
        display={[opened && shown ? 'none' : 'flex', 'flex']}
        gap="16px"
        justifyContent="space-between"
      >
        <Flex
          aria-label={text.rows.board}
          gap="4px"
          minW="0"
          overflowX="auto"
          role="tablist"
        >
          {tabs.map(({ count, label, slug }) => {
            const active = slug === (board?.slug ?? null)
            return (
              <Plain
                key={slug ?? ''}
                _focusVisible={{
                  boxShadow: 'inset 0 0 0 2px $primary',
                  outline: 'none',
                }}
                aria-selected={active}
                bg="transparent"
                border="none"
                borderBottom="solid 2px"
                borderColor={active ? '$primary' : 'transparent'}
                color={active ? '$link' : '$caption'}
                cursor="pointer"
                flexShrink={0}
                h="46px"
                id={active ? TAB : undefined}
                onClick={() => change({ board: slug })}
                px="4px"
                py="0"
                role="tab"
                type="button"
                typography="body600"
                whiteSpace="nowrap"
              >
                {count > 0 ? `${label} ${count}` : label}
              </Plain>
            )
          })}
        </Flex>
        <Box display={['none', 'block']} flexShrink={0} w="160px">
          {stateField('wide')}
        </Box>
      </Flex>

      {message ? (
        <VStack gap="16px">
          <Flex display={['flex', 'none']} justifyContent="flex-end">
            <Box w="140px">{stateField('empty')}</Box>
          </Flex>
          <Box
            bg="$containerBackground"
            border="solid 1px $borderLight"
            borderRadius="12px"
          >
            {message}
          </Box>
        </VStack>
      ) : (
        <Grid
          alignItems="start"
          gap="16px"
          gridTemplateColumns={[
            'minmax(0, 1fr)',
            'minmax(0, 2fr) minmax(0, 3fr)',
            '280px minmax(0, 1fr)',
            '320px minmax(0, 1fr) 280px',
          ]}
        >
          <VStack
            aria-busy={!data || isPlaceholderData}
            display={[opened && shown ? 'none' : 'flex', 'flex']}
            gap={['16px', '8px']}
            gridRow={['auto', '1 / span 2', null, 'auto']}
          >
            <Flex alignItems="center" gap="12px" minH={['48px', '24px']}>
              <Flex flex="1" minW="0">
                {state === 'requested' ? (
                  <Checkbox
                    aria-label={text.selectAll}
                    checked={all}
                    disabled={choosable.length === 0}
                    indeterminate={chosen.length > 0 && !all}
                    onChange={(on) =>
                      setSelected(on ? choosable.map(keyOf) : [])
                    }
                  >
                    <Text color="$title" typography="body600">
                      {heading}
                    </Text>
                  </Checkbox>
                ) : (
                  <Text color="$title" typography="body600">
                    {heading}
                  </Text>
                )}
              </Flex>
              <Box display={['block', 'none']} flexShrink={0} w="140px">
                {stateField('small')}
              </Box>
            </Flex>
            <ApprovalList
              detailOf={detailOf}
              mine={mine}
              onOpen={open}
              onSelect={(review, on) =>
                setSelected((current) =>
                  on
                    ? [...current, keyOf(review)]
                    : current.filter((key) => key !== keyOf(review)),
                )
              }
              open={shown?.id}
              reviews={data && reviews}
              selected={chosen.map((one) => one.id)}
              text={text}
            />
            {data && data.total > data.reviews.length && (
              <Text color="$caption" typography="caption" wordBreak="keep-all">
                {text.many(data.reviews.length)}
              </Text>
            )}
          </VStack>
          {shown && boardOf(shown) && (
            <>
              <Box display={[opened ? 'block' : 'none', 'block']} minW="0">
                <ApprovalPost
                  key={shown.id}
                  board={boardOf(shown)!}
                  boardName={boardName(shown)}
                  detail={text.asked(
                    personOf(shown.review.requestedBy),
                    localTime(shown.review.requestedAt, timeZone),
                  )}
                  locale={locale}
                  owner={owner}
                  review={shown}
                  text={text}
                  timeZone={timeZone}
                />
              </Box>
              <Box display={[opened ? 'block' : 'none', 'block']} minW="0">
                <ApprovalInfo
                  board={boardOf(shown)!}
                  boardName={boardName(shown)}
                  buttons={buttons}
                  locale={locale}
                  mine={mine(shown)}
                  outcome={gone && outcome !== 'again' ? outcome : undefined}
                  owner={owner}
                  personOf={personOf}
                  review={shown}
                  shared={words.shared}
                  text={text}
                  timeZone={timeZone}
                  warnings={warnings}
                  words={words}
                />
              </Box>
            </>
          )}
        </Grid>
      )}

      {opened && shown && state === 'requested' && (
        <BottomBar note={gone ? undefined : warnings}>{buttons}</BottomBar>
      )}
      {chosen.length > 0 && (
        // A small screen that shows one of them has the buttons for that one.
        <Box display={[opened && shown ? 'none' : 'contents', 'contents']}>
          <SelectionBar count={chosen.length} onClear={() => setSelected([])}>
            <Button
              disabled={busy}
              onClick={() => setAsking({ how: 'reject', reviews: chosen })}
              variant="secondary"
            >
              {text.rejectMany}
            </Button>
            <Button
              disabled={busy}
              onClick={() => setAsking({ how: 'approve', reviews: chosen })}
            >
              {text.approveMany}
            </Button>
          </SelectionBar>
        </Box>
      )}
      {asking?.how === 'approve' && (
        <ApproveDialog
          busy={busy}
          nameOf={nameIn}
          onClose={() => setAsking(null)}
          onConfirm={() => void decide('approve', asking.reviews)}
          reviews={asking.reviews}
          text={text}
          timeZone={timeZone}
        />
      )}
      {asking?.how === 'reject' && (
        <RejectDialog
          busy={busy}
          nameOf={(review) =>
            asking.reviews.length > 1
              ? nameIn(review)
              : [titleOf(review), personOf(review.review.requestedBy)].join(
                  ' · ',
                )
          }
          onClose={() => setAsking(null)}
          onConfirm={(reason) => void decide('reject', asking.reviews, reason)}
          reviews={asking.reviews}
          text={text}
          timeZone={timeZone}
        />
      )}
    </PageBody>
  )
}
