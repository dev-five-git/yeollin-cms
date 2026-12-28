'use client'

import { Tab, TabPanel } from '@devup-ui/components'
import { Box, css, Flex, Text, VStack } from '@devup-ui/react'
import { ArrowCounterClockwiseIcon } from '@phosphor-icons/react/dist/ssr/ArrowCounterClockwise'
import { DotsThreeVerticalIcon } from '@phosphor-icons/react/dist/ssr/DotsThreeVertical'
import { FolderIcon } from '@phosphor-icons/react/dist/ssr/Folder'
import { GearSixIcon } from '@phosphor-icons/react/dist/ssr/GearSix'
import { WifiSlashIcon } from '@phosphor-icons/react/dist/ssr/WifiSlash'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { usePathname, useRouter, useSearchParams } from 'next/navigation'
import { useState } from 'react'

import { ActionSheet } from '@/components/common/ActionSheet'
import { Alert } from '@/components/common/Alert'
import { Button } from '@/components/common/Button'
import { TabRow } from '@/components/common/TabRow'
import { PageBody } from '@/components/layout/PageBody'
import { listText } from '@/components/list/list-text'
import { ListMessage } from '@/components/list/ListMessage'
import { ListPages } from '@/components/list/ListPages'
import { focusAt } from '@/lib/focus'
import { PAGE_SIZES } from '@/lib/list-query'
import { useLocale } from '@/lib/locale'
import { showToast } from '@/lib/toast'

import {
  historyQuery,
  periodsQuery,
  type UpcomingDisposal,
  upcomingQuery,
} from './api'
import { disposalText } from './disposal-text'
import { EraseDialog } from './EraseDialog'
import { HistoryRows } from './HistoryRows'
import { PeriodsCard } from './PeriodsCard'
import { PeriodsDialog } from './PeriodsDialog'
import { UpcomingRows } from './UpcomingRows'

type Part = 'history' | 'upcoming'

/** When personal data goes, and what is gone. Figma: SE-04 (10:37437, 10:37696). */
export function Disposal() {
  const locale = useLocale()
  const text = disposalText(locale)
  const words = listText(locale)
  const client = useQueryClient()
  const router = useRouter()
  const pathname = usePathname()
  const part: Part =
    useSearchParams().get('tab') === 'history' ? 'history' : 'upcoming'
  const [pages, setPages] = useState({ history: 1, upcoming: 1 })
  const [pageSize, setPageSize] = useState(PAGE_SIZES[0])
  const [menuOpen, setMenuOpen] = useState(false)
  const [choosing, setChoosing] = useState(false)
  const [erasing, setErasing] = useState<UpcomingDisposal>()

  const periods = useQuery(periodsQuery)
  const upcoming = useQuery(upcomingQuery(pages.upcoming, pageSize))
  const history = useQuery({
    ...historyQuery(pages.history, pageSize),
    enabled: part === 'history',
  })
  const { data, error, isPlaceholderData } =
    part === 'history' ? history : upcoming
  const failed = (error && !data) || (periods.error && !periods.data)
  const total = data?.total ?? 0
  const page = pages[part]
  const turnTo = (next: number) => setPages({ ...pages, [part]: next })
  // The last page may be gone after someone erased what was on it.
  const lastPage = Math.max(1, Math.ceil(total / pageSize))
  if (data && !isPlaceholderData && page > lastPage) turnTo(lastPage)

  const titles = Object.fromEntries(
    (periods.data ?? []).map(({ kind, title }) => [kind, title[locale]]),
  )
  const afters = Object.fromEntries(
    (periods.data ?? []).map(({ after, kind }) => [kind, after[locale]]),
  )
  const missing = (periods.data ?? []).filter(({ months }) => months === null)

  /** Members and responses may be gone from their own screens as well. */
  const reload = () => client.invalidateQueries()
  const choose = {
    icon: <GearSixIcon aria-hidden="true" size={20} />,
    label: text.periods.label,
    onSelect: () => setChoosing(true),
  }
  const message = failed ? (
    <ListMessage failed icon={<WifiSlashIcon size={24} />} title={words.failed}>
      <Button
        icon={<ArrowCounterClockwiseIcon aria-hidden="true" size={20} />}
        onClick={() => void reload()}
        variant="secondary"
      >
        {words.retry}
      </Button>
    </ListMessage>
  ) : data && total === 0 && !isPlaceholderData ? (
    <ListMessage
      icon={<FolderIcon size={24} />}
      title={text.empty[part]}
      titleId="disposal-empty"
    />
  ) : undefined

  return (
    <PageBody
      action={
        // An application may have no plugin with such data.
        Boolean(periods.data?.length) && (
          <>
            <Box display={['none', 'block']} flexShrink={0}>
              <Button
                aria-haspopup="dialog"
                icon={<Flex color="$caption">{choose.icon}</Flex>}
                onClick={choose.onSelect}
                variant="secondary"
              >
                {choose.label}
              </Button>
            </Box>
            <Box
              display={['block', 'none']}
              flexShrink={0}
              selectors={{ '& > button': { px: '13px' } }}
            >
              <Button
                aria-haspopup="dialog"
                aria-label={text.menu}
                onClick={() => setMenuOpen(true)}
                variant="secondary"
              >
                <DotsThreeVerticalIcon aria-hidden="true" size={20} />
              </Button>
            </Box>
            <ActionSheet
              actions={[choose]}
              label={text.title}
              onClose={() => setMenuOpen(false)}
              open={menuOpen}
            />
          </>
        )
      }
      tab={text.tabs[part]}
      title={text.title}
    >
      {missing.length > 0 && (
        <Alert
          description={text.missing.text}
          title={text.missing.title(missing.map(({ title }) => title[locale]))}
          tone="warning"
        />
      )}
      {periods.data && periods.data.length > 0 && (
        <PeriodsCard periods={periods.data} text={text} />
      )}
      <Tab
        className={css({
          display: 'flex',
          flexDirection: 'column',
          gap: ['16px', '24px'],
        })}
        onValueChange={(next) =>
          router.replace(
            next === 'history' ? `${pathname}?tab=history` : pathname,
          )
        }
        value={part}
      >
        <Box borderBottom="solid 1px $border">
          <TabRow
            label={text.title}
            tabs={[
              { label: text.tabs.upcoming, value: 'upcoming' },
              { label: text.tabs.history, value: 'history' },
            ]}
          />
        </Box>
        <TabPanel className={css({ p: '0' })} value={part}>
          <VStack gap={['12px', '16px']}>
            {total > 0 && (
              <Text
                color="$caption"
                display={['block', 'none']}
                textAlign="right"
                typography="caption"
              >
                {words.total(total)}
              </Text>
            )}
            <Box
              aria-busy={!data || isPlaceholderData}
              opacity={isPlaceholderData ? 0.6 : 1}
            >
              {part === 'history' ? (
                <HistoryRows
                  message={message}
                  rows={history.data?.items}
                  text={text}
                  titles={titles}
                />
              ) : (
                <UpcomingRows
                  afters={afters}
                  message={message}
                  onErase={setErasing}
                  rows={upcoming.data?.items}
                  text={text}
                  titles={titles}
                />
              )}
            </Box>
            {total > 0 && (
              <ListPages
                onChange={turnTo}
                onPageSize={(size) => {
                  setPageSize(size)
                  setPages({ history: 1, upcoming: 1 })
                }}
                page={page}
                pageSize={pageSize}
                total={total}
              />
            )}
          </VStack>
        </TabPanel>
      </Tab>
      {choosing && periods.data && (
        <PeriodsDialog
          onClose={() => setChoosing(false)}
          onSaved={() => {
            showToast(text.periods.saved)
            void reload()
          }}
          periods={periods.data}
          planned={upcoming.data?.itemCount ?? 0}
          text={text}
        />
      )}
      {erasing && (
        <EraseDialog
          line={erasing}
          onClose={() => setErasing(undefined)}
          onErased={(isNew) => {
            if (isNew) showToast(text.erase.done)
            const lines = upcoming.data?.items ?? []
            const index = lines.findIndex(({ id }) => id === erasing.id)
            void reload().then(() =>
              focusAt('[data-erase]', index, '#disposal-empty'),
            )
          }}
          text={text}
        />
      )}
    </PageBody>
  )
}
