'use client'

import { Box, Button as Plain, Flex, Text } from '@devup-ui/react'
import { ArrowCounterClockwiseIcon } from '@phosphor-icons/react/dist/ssr/ArrowCounterClockwise'
import { DotsThreeVerticalIcon } from '@phosphor-icons/react/dist/ssr/DotsThreeVertical'
import { GearSixIcon } from '@phosphor-icons/react/dist/ssr/GearSix'
import { ImageIcon } from '@phosphor-icons/react/dist/ssr/Image'
import { MagnifyingGlassIcon } from '@phosphor-icons/react/dist/ssr/MagnifyingGlass'
import { PlusIcon } from '@phosphor-icons/react/dist/ssr/Plus'
import { WifiSlashIcon } from '@phosphor-icons/react/dist/ssr/WifiSlash'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { useRouter, useSearchParams } from 'next/navigation'
import { Suspense, useEffect, useRef, useState } from 'react'

import { ActionSheet } from '@/components/common/ActionSheet'
import { Button } from '@/components/common/Button'
import { SelectField } from '@/components/common/SelectField'
import { PageBody } from '@/components/layout/PageBody'
import { ListMessage } from '@/components/list/ListMessage'
import { ListPages } from '@/components/list/ListPages'
import { ContentRequestError } from '@/lib/content'
import { todayAt } from '@/lib/days'
import { beside, focusFirst } from '@/lib/focus'
import { useListQuery } from '@/lib/list-query'
import { useLocale } from '@/lib/locale'
import { useCurrentUser } from '@/lib/session'
import { siteQuery } from '@/lib/site'
import { dismissError, showToast } from '@/lib/toast'

import {
  type Banner,
  BANNERS_PATH,
  bannersKey,
  bannersQuery,
  type Position,
  positionsQuery,
  request,
  SETTINGS_PATH,
  SHOWINGS,
} from './api'
import { DeleteBanner, StopBanner } from './BannerDialogs'
import { BannerEditor } from './BannerEditor'
import { BannerRows } from './BannerRows'
import { bannersText } from './banners-text'

/** The banners of a position, or the one that `edit` names. */
export function Banners() {
  return (
    // The address is only known in the browser.
    <Suspense>
      <Screen />
    </Suspense>
  )
}

function Screen() {
  const router = useRouter()
  const params = useSearchParams()
  const edit = params.get('edit')
  const editing = edit !== null
  // The list and the editor are two screens at one path.
  useEffect(() => dismissError, [editing])

  if (edit === null) return <BannerList />
  const address = (changes: Record<string, string | null>) => {
    const next = new URLSearchParams(params)
    for (const [name, value] of Object.entries(changes)) {
      if (value === null) next.delete(name)
      else next.set(name, value)
    }
    return next.size > 0 ? `${BANNERS_PATH}?${next}` : BANNERS_PATH
  }
  const list = address({ edit: null, lang: null })
  return (
    <BannerEditor
      key={edit}
      id={edit === 'new' ? null : edit}
      language={params.get('lang')}
      listAddress={list}
      onClose={() => router.push(list)}
      position={params.get('position')}
    />
  )
}

/** Figma: CT-09 (10:30949). */
function BannerList() {
  const locale = useLocale()
  const text = bannersText(locale)
  const router = useRouter()
  const client = useQueryClient()
  const isAdmin = useCurrentUser()?.role !== 'user'
  const today = todayAt(useQuery(siteQuery).data?.timeZone ?? 'Asia/Seoul')
  const { change, query } = useListQuery<'position' | 'showing'>({
    filters: ['position', 'showing'],
  })
  const positions = useQuery(positionsQuery)
  const position =
    positions.data?.find(({ slug }) => slug === query.position) ??
    positions.data?.[0]
  const showing = SHOWINGS.find((state) => state === query.showing) ?? ''
  const list = useQuery({
    ...bannersQuery(position?.id ?? '', { ...query, showing }),
    enabled: Boolean(position),
  })
  const [asking, setAsking] = useState<{
    banner: Banner
    what: 'delete' | 'stop'
  } | null>(null)
  const [busy, setBusy] = useState(false)
  const [menuOpen, setMenuOpen] = useState(false)

  const rows = list.data?.banners
  const total = list.data?.total ?? 0
  const first = (query.page - 1) * query.pageSize
  // Someone deleted the last one of the last page.
  const past = rows?.length === 0 && query.page > 1
  useEffect(() => {
    if (past) change({ page: query.page - 1 })
  })

  const addressOf = (id: string) => {
    const next = new URLSearchParams({ edit: id })
    if (position) next.set('position', position.slug)
    if (showing) next.set('showing', showing)
    if (query.page > 1) next.set('page', String(query.page))
    return `${BANNERS_PATH}?${next}`
  }

  /** Sends something about a banner, and shows the list as the server has it then. */
  const send = async (
    banner: Banner,
    [path, method]: [string, string],
    done: ((answer: Banner) => string) | null,
    failed: string,
    body?: object,
  ) => {
    if (busy) return
    setBusy(true)
    try {
      const answer = await request<Banner>(`/${banner.id}${path}`, method, body)
      if (done) showToast(done(answer))
    } catch (cause) {
      // Someone else was faster. The list tells what is left to do.
      const settled =
        cause instanceof ContentRequestError &&
        [404, 409, 410].includes(cause.status)
      if (!settled) showToast(failed, 'error')
    }
    const after = beside(rows?.map(({ id }) => id) ?? [], banner.id)
    await client.invalidateQueries({ queryKey: bannersKey })
    setBusy(false)
    setAsking(null)
    // Whoever moves a banner goes on with the button that they have pressed.
    if (path === '/move') return
    focusFirst([
      ...[banner.id, after].flatMap((id) => [
        `#banner-row-${id}`,
        `#banner-card-${id}`,
      ]),
      '[data-add-banner]',
    ])
  }

  const addButton = (
    <Button
      data-add-banner
      icon={<PlusIcon aria-hidden="true" size={20} />}
      onClick={() => router.push(addressOf('new'))}
    >
      {text.add}
    </Button>
  )
  const failed = positions.error && !positions.data ? positions : list
  const message =
    failed.error && !failed.data ? (
      <ListMessage
        failed
        icon={<WifiSlashIcon size={24} />}
        title={text.failed}
      >
        <Button
          icon={<ArrowCounterClockwiseIcon aria-hidden="true" size={20} />}
          onClick={() => void failed.refetch()}
          variant="secondary"
        >
          {text.retry}
        </Button>
      </ListMessage>
    ) : rows?.length === 0 && !past ? (
      showing ? (
        <ListMessage icon={<MagnifyingGlassIcon size={24} />} title={text.none}>
          <Button onClick={() => change({ showing: '' })} variant="secondary">
            {text.clear}
          </Button>
        </ListMessage>
      ) : (
        <ListMessage icon={<ImageIcon size={24} />} title={text.empty}>
          {addButton}
        </ListMessage>
      )
    ) : null

  const stateField = (
    <SelectField
      hideLabel
      id="banner-showing"
      label={text.showing.label}
      onChange={(value) => change({ showing: value })}
      options={[
        { label: text.showing.all, value: '' },
        ...SHOWINGS.map((state) => ({
          label: text.showing[state],
          value: state,
        })),
      ]}
      value={showing}
    />
  )

  return (
    <PageBody
      action={
        <>
          {isAdmin && (
            <>
              <Box display={['none', 'block']}>
                <Button
                  icon={
                    <Flex color="$caption">
                      <GearSixIcon aria-hidden="true" size={20} />
                    </Flex>
                  }
                  onClick={() => router.push(SETTINGS_PATH)}
                  variant="secondary"
                >
                  {text.settings}
                </Button>
              </Box>
              <Box
                display={['block', 'none']}
                selectors={{ '& > button': { px: '13px' } }}
              >
                <Button
                  aria-haspopup="dialog"
                  aria-label={text.more}
                  onClick={() => setMenuOpen(true)}
                  variant="secondary"
                >
                  <DotsThreeVerticalIcon aria-hidden="true" size={20} />
                </Button>
              </Box>
              <ActionSheet
                actions={[
                  {
                    icon: <GearSixIcon size={20} />,
                    label: text.settings,
                    onSelect: () => router.push(SETTINGS_PATH),
                  },
                ]}
                label={text.more}
                large
                onClose={() => setMenuOpen(false)}
                open={menuOpen}
              />
            </>
          )}
          {addButton}
        </>
      }
      title={text.title}
    >
      <Flex
        alignItems={['stretch', 'center']}
        flexDirection={['column', 'row']}
        gap="16px"
        justifyContent="space-between"
      >
        <PositionTabs
          label={text.position}
          onChange={(slug) => change({ position: slug })}
          positions={positions.data ?? []}
          value={position?.id}
        />
        <Box flexShrink={0} w={['100%', '160px']}>
          {stateField}
        </Box>
      </Flex>
      {total > 0 && (
        <Flex display={['flex', 'none']} justifyContent="flex-end">
          <Text color="$caption" typography="caption">
            {text.total(total)}
          </Text>
        </Flex>
      )}
      {message ? (
        <Box
          bg="$containerBackground"
          border="solid 1px $borderLight"
          borderRadius="12px"
        >
          {message}
        </Box>
      ) : (
        <Box aria-busy={!rows || list.isPlaceholderData}>
          <BannerRows
            addressOf={(banner) => addressOf(banner.id)}
            first={first}
            onDelete={(banner) => setAsking({ banner, what: 'delete' })}
            onMove={(banner, by) =>
              void send(banner, ['/move', 'POST'], null, text.saveFailed, {
                up: by < 0,
              })
            }
            onShowAgain={(banner) =>
              void send(
                banner,
                ['/show', 'POST'],
                ({ showing }) =>
                  text.shownAgain[showing === 'planned' ? 'planned' : 'now'],
                text.showAgainFailed,
              )
            }
            onStop={(banner) => setAsking({ banner, what: 'stop' })}
            rows={rows}
            sortable={!showing}
            text={text}
            today={today}
            total={total}
          />
        </Box>
      )}
      {total > 0 && (
        <ListPages
          onChange={(page) => change({ page })}
          onPageSize={(pageSize) => change({ pageSize })}
          page={query.page}
          pageSize={query.pageSize}
          total={total}
          totalText={text.total(total)}
        />
      )}
      {asking?.what === 'stop' && (
        <StopBanner
          busy={busy}
          onClose={() => setAsking(null)}
          onConfirm={() =>
            void send(
              asking.banner,
              ['/stop', 'POST'],
              () => text.stopped,
              text.stopFailed,
            )
          }
          text={text}
        />
      )}
      {asking?.what === 'delete' && (
        <DeleteBanner
          busy={busy}
          name={asking.banner.name}
          onClose={() => setAsking(null)}
          onConfirm={() =>
            void send(
              asking.banner,
              ['', 'DELETE'],
              () => text.deleted,
              text.deleteFailed,
            )
          }
          shown={asking.banner.showing === 'shown'}
          text={text}
        />
      )}
    </PageBody>
  )
}

/** Scrolls sideways where there are many. */
function PositionTabs({
  label,
  onChange,
  positions,
  value,
}: {
  label: string
  onChange: (slug: string) => void
  positions: Position[]
  value?: string
}) {
  const row = useRef<HTMLDivElement>(null)
  // Also for people who come back from a banner, or open the address of a position.
  useEffect(() => {
    const tabs = row.current
    const tab = tabs?.querySelector('[aria-selected=true]')
    if (!tabs || !tab) return
    const [all, own] = [tabs, tab].map((one) => one.getBoundingClientRect())
    if (own.left >= all.left && own.right <= all.right) return
    // Moves only this row; scrollIntoView could also scroll the page.
    tabs.scrollLeft += own.left - all.left - (all.width - own.width) / 2
  }, [positions.length, value])

  return (
    <Flex
      ref={row}
      aria-label={label}
      gap="4px"
      minH="46px"
      minW="0"
      overflowX="auto"
      role="tablist"
    >
      {positions.map(({ banners, id, name, slug }) => {
        const active = id === value
        return (
          <Plain
            key={id}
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
            onClick={() => onChange(slug)}
            px="4px"
            py="0"
            role="tab"
            type="button"
            typography="body600"
            whiteSpace="nowrap"
          >
            {banners > 0 ? `${name} ${banners}` : name}
          </Plain>
        )
      })}
    </Flex>
  )
}
