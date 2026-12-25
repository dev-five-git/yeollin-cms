'use client'

import { Box, Flex, Text } from '@devup-ui/react'
import { FunnelIcon } from '@phosphor-icons/react/dist/ssr/Funnel'
import { type ReactNode, useState } from 'react'

import { Button } from '@/components/common/Button'
import { SelectField } from '@/components/common/SelectField'
import { useLocale } from '@/lib/locale'

import { clearedFilters, FilterSheet, type ListFilter } from './FilterSheet'
import { listText } from './list-text'
import { SearchBox } from './SearchBox'

/** Search and filters above a list. Figma: MD-08. */
export function ListTools({
  after,
  before,
  children,
  dense = false,
  filters,
  forSearch = false,
  onChange,
  onSearch,
  placeholder,
  search,
}: {
  /** More of the last filter: next to it, or below where there is no room. */
  after?: ReactNode
  /** At the beginning of the row, or above it where there is no room. */
  before?: ReactNode
  /** Buttons at the end of the row. */
  children?: ReactNode
  /** Narrower boxes, where there are three filters. */
  dense?: boolean
  filters: ListFilter[]
  /** The page is there to search, and tells itself what people look for. */
  forSearch?: boolean
  onChange: (values: Record<string, string>) => void
  onSearch: (search: string) => void
  placeholder: string
  search: string
}) {
  const text = listText(useLocale())
  const [open, setOpen] = useState(false)
  /** A new box, in case someone clears what they have only just typed. */
  const [box, setBox] = useState(0)

  const chosen = filters.flatMap(({ always, options, value }) =>
    value || always
      ? [options.find((option) => option.value === value)?.label ?? value]
      : [],
  )
  // Without filters, the box itself shows the only condition.
  const conditions = filters.length
    ? [...(search && !forSearch ? [`"${search}"`] : []), ...chosen]
    : []
  const leads = filters.some(({ leading }) => leading)
  const clearable =
    (Boolean(search) && !forSearch) ||
    filters.some(({ leading, value }) => value && !leading)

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
              : forSearch || dense
                ? '0 0 140px'
                : '0 0 160px'
          }
          minW="0"
        >
          <SelectField
            hideLabel
            id={`filter-${id}`}
            label={label}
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
          // With `after`, as wide as its boxes, so there may be room left.
          flex={['0 0 auto', after ? '0 1 744px' : before ? '1 1 420px' : '1']}
          gap={['8px', '12px']}
          minW="0"
        >
          {selects(true)}
          <Box
            as="search"
            flex={[
              '1',
              forSearch
                ? '0 1 480px'
                : leads || dense || before
                  ? '0 1 280px'
                  : '0 1 320px',
            ]}
            minW="0"
          >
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
        {after && (
          <Box display={['none', 'block']} flex="0 0 280px">
            {after}
          </Box>
        )}
      </Flex>
      {conditions.length > 0 && (
        <Flex
          alignItems="center"
          display={['flex', 'none']}
          gap="12px"
          minH="24px"
        >
          <Text
            color="$text"
            flex="1"
            overflowWrap="anywhere"
            typography="body"
          >
            {conditions.join(' · ')}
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
                onChange({ ...clearedFilters(filters), search: '' })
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
          filters={filters}
          onApply={onChange}
          onClose={() => setOpen(false)}
        />
      )}
    </>
  )
}
