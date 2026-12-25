'use client'

import { Box, Flex, Text, VStack } from '@devup-ui/react'
import { ArrowCounterClockwiseIcon } from '@phosphor-icons/react/dist/ssr/ArrowCounterClockwise'
import { DotsThreeVerticalIcon } from '@phosphor-icons/react/dist/ssr/DotsThreeVertical'
import { EyeIcon } from '@phosphor-icons/react/dist/ssr/Eye'
import { ProhibitIcon } from '@phosphor-icons/react/dist/ssr/Prohibit'
import { SignOutIcon } from '@phosphor-icons/react/dist/ssr/SignOut'
import { WifiSlashIcon } from '@phosphor-icons/react/dist/ssr/WifiSlash'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { useRouter } from 'next/navigation'
import { useState } from 'react'

import { ActionSheet } from '@/components/common/ActionSheet'
import { Alert } from '@/components/common/Alert'
import { Badge } from '@/components/common/Badge'
import { Button } from '@/components/common/Button'
import { Card } from '@/components/common/Card'
import { NameList } from '@/components/common/NameList'
import { Question } from '@/components/common/Question'
import { Skeleton } from '@/components/common/Skeleton'
import { ErrorIcon } from '@/components/error/ErrorIcon'
import { PageBody } from '@/components/layout/PageBody'
import { ListMessage } from '@/components/list/ListMessage'
import { ContentRequestError } from '@/lib/content'
import { timeAt } from '@/lib/days'
import { useLocale } from '@/lib/locale'
import { usePageTitle } from '@/lib/page-title'
import { siteQuery } from '@/lib/site'
import { showToast } from '@/lib/toast'

import {
  type EndedMembership,
  type MemberDetail,
  memberListKey,
  memberQuery,
  membersKey,
  request,
} from './api'
import { ChangeKind } from './ChangeKind'
import { ConsentsCard } from './ConsentsCard'
import { type DetailText, detailText } from './detail-text'
import { InfoCard } from './InfoCard'
import { LeaveDialog } from './LeaveDialog'
import { type MembersText, membersText } from './members-text'
import { NotesCard } from './NotesCard'
import { RestrictDialog } from './RestrictDialog'
import { RestrictionsCard } from './RestrictionsCard'
import { monthsBetween, STATUS_TONES } from './words'

/** Everything about a member. Figma: MB-02 (10:33731 and 124:180217). */
export function MemberScreen({
  id,
  listAddress,
  onGone,
}: {
  id: string
  /** With the conditions that led here. */
  listAddress: string
  /** What to say about the member once the list is there. */
  onGone: (tell: () => void) => void
}) {
  const locale = useLocale()
  const text = membersText(locale)
  const words = detailText(locale)
  const { data, error, refetch } = useQuery(memberQuery(id))

  if (error instanceof ContentRequestError && error.status === 404) {
    return <MissingMember listAddress={listAddress} words={words} />
  }
  if (!data) {
    return (
      <PageBody
        back={{ href: listAddress, label: text.back }}
        title={text.title}
      >
        <Card>
          {error ? (
            <ListMessage
              failed
              icon={<WifiSlashIcon size={24} />}
              title={words.failed}
            >
              <Button
                icon={
                  <ArrowCounterClockwiseIcon aria-hidden="true" size={20} />
                }
                onClick={() => void refetch()}
                variant="secondary"
              >
                {words.retry}
              </Button>
            </ListMessage>
          ) : (
            <Skeleton height="12px" width="320px" />
          )}
        </Card>
      </PageBody>
    )
  }
  return (
    <Screen
      detail={data}
      listAddress={listAddress}
      onGone={onGone}
      text={text}
      words={words}
    />
  )
}

/** Figma: 294:179204. */
function MissingMember({
  listAddress,
  words,
}: {
  listAddress: string
  words: DetailText
}) {
  const router = useRouter()
  usePageTitle(words.missing.title)
  return (
    <VStack
      alignItems="center"
      gap="16px"
      pb={['140px', '168px']}
      pt={['140px', '152px']}
      px={['16px', '24px', '40px']}
      textAlign="center"
    >
      <ErrorIcon kind="missing" />
      <Text as="h1" color="$title" m="0" typography="h1" wordBreak="keep-all">
        {words.missing.title}
      </Text>
      <Text color="$caption" typography="body600" wordBreak="keep-all">
        {words.missing.text}
      </Text>
      <Button onClick={() => router.push(listAddress)}>
        {words.missing.back}
      </Button>
    </VStack>
  )
}

function Screen({
  detail,
  listAddress,
  onGone,
  text,
  words,
}: Pick<Parameters<typeof MemberScreen>[0], 'listAddress' | 'onGone'> & {
  detail: MemberDetail
  text: MembersText
  words: DetailText
}) {
  const client = useQueryClient()
  const router = useRouter()
  const timeZone = useQuery(siteQuery).data?.timeZone ?? 'Asia/Seoul'
  const [asking, setAsking] = useState<'kind' | 'leave' | 'lift' | 'restrict'>()
  const [menuOpen, setMenuOpen] = useState(false)
  const [busy, setBusy] = useState(false)

  const { leaving, left, member, restrictions } = detail
  const { id, name, status, username } = member
  const day = (time: string) => timeAt(time, timeZone).slice(0, 10)
  const known = username ?? member.email
  /** Whom a dialog is about, such as 김하늘 (sky1004). */
  const person = name && known ? `${name} (${known})` : (name ?? known ?? id)
  const current = restrictions.find((one) => one.status === 'current')

  const close = () => setAsking(undefined)
  const reload = () => client.invalidateQueries({ queryKey: membersKey })

  const lift = async () => {
    if (busy) return
    setBusy(true)
    try {
      await request('/restrictions/lift', 'POST', { memberId: id })
      showToast(words.lift.done)
    } catch (cause) {
      // It may have ended by itself, or someone else was faster.
      const over = cause instanceof ContentRequestError && cause.status === 409
      if (over) showToast(words.lift.done)
      else showToast(words.lift.failed, 'error')
    }
    await reload()
    setBusy(false)
    close()
  }
  const leave = ({ eraseOn, stillConnected }: EndedMembership) => {
    const { done, doneErased } = words.leave
    const first = eraseOn ? done : doneErased
    const services = stillConnected.map((service) => text.services[service])
    // Whoever reads it has to tell the member, so it stays until then.
    const tell = () =>
      services.length > 0
        ? showToast(`${first} ${words.leave.stillConnected(services)}`, 'error')
        : showToast(first)
    if (eraseOn) {
      close()
      tell()
      void reload()
      return
    }
    // There is nothing left to show.
    onGone(tell)
    router.push(listAddress)
    void client.invalidateQueries({ queryKey: memberListKey })
  }

  const isMember = status !== 'left'
  const actions = [
    ...(leaving
      ? [
          {
            icon: <SignOutIcon size={16} />,
            label: words.leave.label,
            onSelect: () => setAsking('leave'),
          },
        ]
      : []),
    ...(status === 'active'
      ? [
          {
            icon: <ProhibitIcon size={16} />,
            label: text.restrict.label,
            onSelect: () => setAsking('restrict'),
          },
        ]
      : []),
    ...(status === 'restricted'
      ? [
          {
            icon: <ProhibitIcon size={16} />,
            label: words.lift.label,
            onSelect: () => setAsking('lift'),
          },
        ]
      : []),
  ]
  const kept =
    member.eraseOn && left && monthsBetween(day(left.at), member.eraseOn)

  return (
    <PageBody
      action={
        isMember && (
          <>
            <Flex display={['none', 'flex']} flexShrink={0} gap="16px">
              {actions.map(({ label, onSelect }) => (
                <Button
                  key={label}
                  aria-haspopup="dialog"
                  icon={
                    label === text.restrict.label && (
                      <Flex color="$caption">
                        <ProhibitIcon aria-hidden="true" size={20} />
                      </Flex>
                    )
                  }
                  onClick={onSelect}
                  variant="secondary"
                >
                  {label}
                </Button>
              ))}
            </Flex>
            <Box
              display={['block', 'none']}
              selectors={{ '& > button': { px: '13px' } }}
            >
              <Button
                aria-haspopup="dialog"
                aria-label={words.menuOf(name ?? text.nameless)}
                onClick={() => setMenuOpen(true)}
                variant="secondary"
              >
                <DotsThreeVerticalIcon aria-hidden="true" size={20} />
              </Button>
            </Box>
            <ActionSheet
              actions={actions}
              label={words.menuOf(name ?? text.nameless)}
              onClose={() => setMenuOpen(false)}
              open={menuOpen}
            />
          </>
        )
      }
      back={{ href: listAddress, label: text.back }}
      badge={<Badge tone={STATUS_TONES[status]}>{text.statuses[status]}</Badge>}
      title={name ?? text.nameless}
    >
      <Flex alignItems="center" color="$caption" gap="6px">
        <EyeIcon aria-hidden="true" size={16} />
        <Text typography="caption" wordBreak="keep-all">
          {words.viewed}
        </Text>
      </Flex>
      {current && isMember && (
        <Alert
          description={
            current.until
              ? words.restrictions.nowText(current.reason.replace(/\.$/, ''))
              : words.restrictions.nowTextEndless(current.reason)
          }
          title={
            current.until
              ? words.restrictions.now(current.until)
              : words.restrictions.nowEndless
          }
          tone="warning"
        />
      )}
      {left && member.eraseOn && (
        <Alert
          description={[
            words.left.on(day(left.at)),
            kept ? words.left.kept(kept) : '',
          ]
            .filter(Boolean)
            .join(' · ')}
          title={words.left.title(member.eraseOn)}
          tone="info"
        />
      )}
      <Flex
        alignItems="stretch"
        flexDirection={['column', null, null, 'row']}
        gap={['16px', '24px']}
      >
        <VStack flex="1" gap="24px" minW="0">
          <InfoCard
            detail={detail}
            onChangeKind={() => setAsking('kind')}
            text={text}
            timeZone={timeZone}
            words={words}
          />
          <ConsentsCard detail={detail} timeZone={timeZone} words={words} />
          <RestrictionsCard detail={detail} words={words} />
        </VStack>
        <Box flexShrink={0} w={['100%', null, null, '400px']}>
          <NotesCard
            detail={detail}
            text={text}
            timeZone={timeZone}
            words={words}
          />
        </Box>
      </Flex>
      {asking === 'kind' && (
        <ChangeKind
          ids={[id]}
          kinds={detail.kinds}
          now={detail.kind}
          onClose={close}
          onDone={(changed, skipped) => {
            close()
            showToast(
              text.changeKind.changed(changed || 1, changed ? skipped : 0),
            )
            void reload()
          }}
          text={text}
        />
      )}
      {asking === 'restrict' && (
        <RestrictDialog
          ids={[id]}
          note={person}
          onClose={close}
          onDone={() => {
            close()
            showToast(text.restrict.done)
            void reload()
          }}
          text={text}
          title={text.restrict.title}
        />
      )}
      {asking === 'lift' && (
        <Question
          busy={busy}
          cancel={text.cancel}
          confirm={words.lift.confirm}
          onClose={close}
          onConfirm={() => void lift()}
          title={words.lift.title}
        >
          <NameList more={String} names={[person]} />
          <Text color="$text" typography="body" wordBreak="keep-all">
            {words.lift.text}
          </Text>
        </Question>
      )}
      {asking === 'leave' && leaving && (
        <LeaveDialog
          leaving={leaving}
          member={member}
          onClose={close}
          onGone={() => {
            close()
            void reload()
          }}
          onLeft={leave}
          text={text}
          words={words}
        />
      )}
    </PageBody>
  )
}
