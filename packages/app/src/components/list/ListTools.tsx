'use client'

import { Box, Flex, Text, VStack } from '@devup-ui/react'
import { FunnelIcon } from '@phosphor-icons/react/dist/ssr/Funnel'
import { type ReactNode, useState } from 'react'

import { Button } from '@/components/common/Button'
import { PeriodField } from '@/components/common/PeriodField'
import { SelectField } from '@/components/common/SelectField'
import { useLocale } from '@/lib/locale'

import { clearedFilters, FilterSheet, type ListFilter } from './FilterSheet'
import { listText } from './list-text'
import { SearchBox } from './SearchBox'

/** Days that a list can be narrowed to. They come as `from` and `to`. */
export interface ListDays {
  /** What it means to leave them out. */
  empty: string
  /** Empty like `to` if nobody has chosen any. */
  from: string
  label: string
  to: string
  /** Today at the site, once known. */
  today?: string
}

/** Search and filters above a list. Figma: MD-08. */
export function ListTools({
  after,
  before,
  children,
  days,
  dense = false,
  filters,
  forSearch = false,
  onChange,
  onSearch,
  only,
  placeholder,
  search,
}: {
  /** More of the last filter: next to it, or below where there is no room. */
  after?: ReactNode
  /** At the beginning of the row, or above it where there is no room. */
  before?: ReactNode
  /** Buttons at the end of the row. */
  children?: ReactNode
  /** After the filters, or above them in the sheet on mobile. */
  days?: ListDays
  /** Narrower boxes, where there are three filters. */
  dense?: boolean
  filters: ListFilter[]
  /** The page is there to search, and tells itself what people look for. */
  forSearch?: boolean
  onChange: (values: Record<string, string>) => void
  onSearch: (search: string) => void
  /**
   * What another page has narrowed the list to, such as one person. There is no filter for it,
   * so the page always says so, and it only goes with all the others.
   */
  only?: { id: string; label: string }
  placeholder: string
  search: string
}) {
  const locale = useLocale()
  const text = listText(locale)
  const [open, setOpen] = useState(false)
  /** A new box, in case someone clears what they have only just typed. */
  const [box, setBox] = useState(0)

  const chosen = filters.flatMap(({ always, options, value }) =>
    value || always
      ? [options.find((option) => option.value === value)?.label ?? value]
      : [],
  )
  // Without filters, the box itself shows the only condition.
  const others = filters.length
    ? [
        ...(search && !forSearch ? [`"${search}"`] : []),
        ...chosen,
        ...(days?.from ? [`${days.from} ~ ${days.to}`] : []),
      ]
    : []
  const leads = filters.some(({ leading }) => leading)
  const searchWidth = forSearch ? 480 : leads || dense || before ? 280 : 320
  const clearable =
    Boolean(only) ||
    (Boolean(search) && !forSearch) ||
    Boolean(days?.from) ||
    filters.some(({ leading, value }) => value && !leading)
  const noDays = days && { from: '', to: '' }

  const period = (
    { empty, label, today }: ListDays,
    range: { from: string; to: string },
    change: (range: { from: string; to: string }) => void,
  ) => (
    <PeriodField
      empty={empty}
      label={label}
      locale={locale}
      onChange={change}
      range={range}
      today={today}
    />
  )

  const selects = (leading: boolean) =>
    filters
      .filter((filter) => Boolean(filter.leading) === leading)
      .map(({ id, label, options, value }) => (
        <Box
          key={id}
          display={['none', 'block']}
          flex={
            leading
              ? '0 1 280px'
              : forSearch || dense || days
                ? '0 0 140px'
                : '0 0 160px'
          }
          minW="0"
        >
          <SelectField
            hideLabel
            id={`filter-${id}`}
            label={label}
            narrow
            onChange={(next) => onChange({ [id]: next })}
            options={options}
            value={value}
          />
        </Box>
      ))

  return (
    <>
      <Flex
        flexDirection={['column', 'row']}
        flexWrap={['nowrap', 'wrap']}
        gap={[before ? '16px' : '12px', '12px']}
        // Closer to the title of the page than to the list.
        mb={['0', '4px']}
        mt={['0', '-4px']}
      >
        {before}
        <Flex
          alignItems="center"
          // With more behind it, as wide as its boxes, so there may be room left.
          flex={[
            '0 0 auto',
            days
              ? '0 1 var(--boxes)'
              : after
                ? '0 1 744px'
                : before
                  ? '1 1 420px'
                  : '1',
          ]}
          gap={['8px', '12px']}
          minW="0"
          styleVars={{
            boxes: `${searchWidth + filters.length * 152}px`,
            search: `${searchWidth}px`,
          }}
        >
          {selects(true)}
          <Box as="search" flex={['1', '0 1 var(--search)']} minW="0">
            <SearchBox
              key={box}
              focused={forSearch && !search}
              onSearch={onSearch}
              placeholder={placeholder}
              search={search}
            />
          </Box>
          {selects(false)}
          {filters.length > 0 && (
            <Box
              display={['block', 'none']}
              selectors={{ '& > button': { px: '13px' } }}
            >
              <Button
                aria-haspopup="dialog"
                aria-label={text.filter}
                onClick={() => setOpen(true)}
                variant="secondary"
              >
                <FunnelIcon aria-hidden="true" size={20} />
              </Button>
            </Box>
          )}
          {children && (
            <Box display={['none', 'block']} ml="auto">
              {children}
            </Box>
          )}
        </Flex>
        {(after || days) && (
          <Box display={['none', 'block']} flex="0 0 280px">
            {after ?? (days && period(days, days, onChange))}
          </Box>
        )}
      </Flex>
      {(only || others.length > 0) && (
        <Flex
          alignItems="center"
          display={['flex', only ? 'flex' : 'none']}
          gap="12px"
          minH="24px"
        >
          <Text
            color="$text"
            flex={['1', '0 1 auto']}
            minW="0"
            overflowWrap="anywhere"
            typography="body"
          >
            {only?.label}
            {others.length > 0 && (
              // Where there is more room, their boxes show them.
              <Box as="span" display={['inline', 'none']}>
                {(only ? ' · ' : '') + others.join(' · ')}
              </Box>
            )}
          </Text>
          {clearable && (
            <Box
              as="button"
              bg="transparent"
              border="none"
              color="$link"
              cursor="pointer"
              flexShrink={0}
              m="-12px"
              onClick={() => {
                if (forSearch) {
                  onChange(clearedFilters(filters))
                  return
                }
                setBox(box + 1)
                onChange({
                  ...clearedFilters(filters),
                  ...noDays,
                  ...(only && { [only.id]: '' }),
                  search: '',
                })
              }}
              p="12px"
              type="button"
              typography="body600"
            >
              {text.clear}
            </Box>
          )}
        </Flex>
      )}
      {after && <Box display={['block', 'none']}>{after}</Box>}
      {open && (
        <FilterSheet
          before={
            days && {
              render: (values, change) => (
                <VStack gap="8px">
                  <Text aria-hidden="true" color="$title" typography="body600">
                    {days.label}
                  </Text>
                  {period(days, { from: values.from, to: values.to }, change)}
                </VStack>
              ),
              values: { from: days.from, to: days.to },
            }
          }
          filters={filters}
          onApply={(values) => onChange({ ...noDays, ...values })}
          onClose={() => setOpen(false)}
        />
      )}
    </>
  )
}
