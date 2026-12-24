'use client'

import { Box, Button as Plain, Center, Flex, Image } from '@devup-ui/react'
import { DotsThreeVerticalIcon } from '@phosphor-icons/react/dist/ssr/DotsThreeVertical'
import { GearSixIcon } from '@phosphor-icons/react/dist/ssr/GearSix'
import { ImageIcon } from '@phosphor-icons/react/dist/ssr/Image'
import { useQuery } from '@tanstack/react-query'
import { useRouter, useSearchParams } from 'next/navigation'
import { Suspense, useEffect, useRef, useState } from 'react'

import { ActionSheet } from '@/components/common/ActionSheet'
import { Button } from '@/components/common/Button'
import { SHOWINGS } from '@/components/shown/shown'
import { ShownList } from '@/components/shown/ShownList'
import { imageAddress } from '@/lib/images'
import { useListQuery } from '@/lib/list-query'
import { useLocale } from '@/lib/locale'
import { useCurrentUser } from '@/lib/session'
import { dismissError } from '@/lib/toast'

import {
  type Banner,
  BANNERS_PATH,
  bannersKey,
  bannersQuery,
  type Position,
  positionsQuery,
  request,
  SETTINGS_PATH,
} from './api'
import { BannerEditor } from './BannerEditor'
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

const preview = ({ fields }: Banner) => {
  const image = fields.image ?? fields.mobileImage
  const address = image && imageAddress(image)
  return address ? (
    <Image
      alt=""
      bg="$gray200"
      borderRadius="6px"
      display="block"
      flexShrink={0}
      h="40px"
      objectFit="cover"
      src={address}
      w="104px"
    />
  ) : (
    <Center
      bg="$gray200"
      borderRadius="6px"
      color="$caption"
      flexShrink={0}
      h="40px"
      w="104px"
    >
      <ImageIcon aria-hidden="true" size={16} />
    </Center>
  )
}

/** Figma: CT-09 (10:30949). */
function BannerList() {
  const text = bannersText(useLocale())
  const router = useRouter()
  const isAdmin = useCurrentUser()?.role !== 'user'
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
  const [menuOpen, setMenuOpen] = useState(false)

  const addressOf = (id: string) => {
    const next = new URLSearchParams({ edit: id })
    if (position) next.set('position', position.slug)
    if (showing) next.set('showing', showing)
    if (query.page > 1) next.set('page', String(query.page))
    return `${BANNERS_PATH}?${next}`
  }
  const failed = positions.error && !positions.data ? positions : list

  return (
    <ShownList
      action={
        isAdmin && (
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
        )
      }
      addressOf={addressOf}
      change={change}
      empty={text.empty}
      emptyIcon={<ImageIcon size={24} />}
      failed={Boolean(failed.error && !failed.data)}
      id="banner"
      listKey={bannersKey}
      nameOf={({ name }) => name}
      noteOf={({ fields }) => fields.link}
      onRetry={() => void failed.refetch()}
      preview={{ label: text.preview, of: preview }}
      query={{ ...query, showing }}
      request={request}
      rows={list.data?.banners}
      tabs={
        <PositionTabs
          label={text.position}
          onChange={(slug) => change({ position: slug })}
          positions={positions.data ?? []}
          value={position?.id}
        />
      }
      text={text}
      total={list.data?.total}
    />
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
