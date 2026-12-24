'use client'

import { Box, Flex, Text, VStack } from '@devup-ui/react'
import { FunnelIcon } from '@phosphor-icons/react/dist/ssr/Funnel'
import { useState } from 'react'

import { Button } from '@/components/common/Button'
import { PeriodField } from '@/components/common/PeriodField'
import { SelectField } from '@/components/common/SelectField'
import { dashboardText } from '@/components/dashboard/dashboard-text'
import { FilterSheet, type ListFilter } from '@/components/list/FilterSheet'
import { listText } from '@/components/list/list-text'
import { SearchBox } from '@/components/list/SearchBox'
import type { AuditConditions } from '@/lib/audit-log'
import { useLocale } from '@/lib/locale'

import type { ActivityText } from './activity-text'

type Range = Pick<AuditConditions, 'from' | 'to'>

/**
 * Period, filters, and search. On mobile a tab has its first condition on the
 * page and the others behind a button. Figma: SE-03 (10:18848, 124:171269).
 */
export function ActivityTools({
  conditions: { from, kind, search, to },
  filters,
  oldest,
  onChange,
  onClear,
  text,
  today,
  total,
  usual,
}: {
  conditions: AuditConditions
  filters: ListFilter[]
  /** The first day that still has records. */
  oldest?: string
  onChange: (changes: Record<string, string>) => void
  onClear: () => void
  text: ActivityText
  today: string
  total?: number
  /** Whether nobody has set a condition. */
  usual: boolean
}) {
  const locale = useLocale()
  const words = listText(locale)
  const [open, setOpen] = useState(false)
  const visits = kind === 'access'

  const period = (range: Range, change: (range: Range) => void) => (
    <PeriodField
      label={text.period}
      locale={locale}
      min={oldest}
      onChange={change}
      range={range}
      text={dashboardText(locale).picker}
      today={today}
    />
  )
  const searchBox = (
    <SearchBox
      onSearch={(value) => onChange({ search: value })}
      placeholder={text.search}
      search={search}
    />
  )
  const conditions = [
    ...(visits ? [] : [`${from} ~ ${to}`]),
    ...filters.flatMap(({ options, value }) =>
      value
        ? [options.find((option) => option.value === value)?.label ?? value]
        : [],
    ),
  ]

  return (
    <>
      <Flex display={['none', 'flex']} flexWrap="wrap" gap="12px" py="4px">
        <Box w="280px">{period({ from, to }, onChange)}</Box>
        {filters.map(({ id, label, options, value }) => (
          <Box key={id} w="160px">
            <SelectField
              hideLabel
              id={`filter-${id}`}
              label={label}
              onChange={(next) => onChange({ [id]: next })}
              options={options}
              value={value}
            />
          </Box>
        ))}
        {!visits && (
          <Box as="search" w="240px">
            {searchBox}
          </Box>
        )}
      </Flex>
      {/* On the narrowest phones the two days need a row of their own. */}
      <Flex display={['flex', 'none']} flexWrap="wrap" gap="8px">
        <Box
          as={visits ? 'div' : 'search'}
          flex="1"
          minW={visits ? '264px' : '0'}
        >
          {visits ? period({ from, to }, onChange) : searchBox}
        </Box>
        <Box selectors={{ '& > button': { px: '13px' } }}>
          <Button
            aria-haspopup="dialog"
            aria-label={words.filter}
            onClick={() => setOpen(true)}
            variant="secondary"
          >
            <FunnelIcon aria-hidden="true" size={20} />
          </Button>
        </Box>
      </Flex>
      <Flex
        alignItems="center"
        display={['flex', 'none']}
        gap="12px"
        justifyContent="space-between"
        minH="18px"
      >
        <Flex alignItems="center" columnGap="12px" flexWrap="wrap" minW="0">
          <Text color="$caption" overflowWrap="anywhere" typography="caption">
            {conditions.join(' · ')}
          </Text>
          {!usual && (
            <Box
              as="button"
              bg="transparent"
              border="none"
              color="$link"
              cursor="pointer"
              flexShrink={0}
              // Fingers need more room than one line of text.
              m="-13px"
              onClick={onClear}
              p="13px"
              type="button"
              typography="caption600"
            >
              {words.clear}
            </Box>
          )}
        </Flex>
        <Text color="$caption" flexShrink={0} ml="auto" typography="caption">
          {total !== undefined && words.total(total)}
        </Text>
      </Flex>
      {open && (
        <FilterSheet
          before={
            visits
              ? undefined
              : {
                  render: (values, change) => (
                    <VStack gap="8px">
                      <Text
                        aria-hidden="true"
                        color="$title"
                        typography="body600"
                      >
                        {text.period}
                      </Text>
                      {period({ from: values.from, to: values.to }, change)}
                    </VStack>
                  ),
                  values: { from, to },
                }
          }
          filters={filters}
          onApply={(values) =>
            // Without days, someone cleared the conditions.
            visits || values.from ? onChange(values) : onClear()
          }
          onClose={() => setOpen(false)}
        />
      )}
    </>
  )
}
