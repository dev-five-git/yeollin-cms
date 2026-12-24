'use client'

import { Box, Flex, Text } from '@devup-ui/react'
import { FunnelIcon } from '@phosphor-icons/react/dist/ssr/Funnel'
import { MagnifyingGlassIcon } from '@phosphor-icons/react/dist/ssr/MagnifyingGlass'
import { type ReactNode, useEffect, useState } from 'react'

import { Button } from '@/components/common/Button'
import { SelectField } from '@/components/common/SelectField'
import { TextInput } from '@/components/common/TextField'
import { useLocale } from '@/lib/locale'

import { clearedFilters, FilterSheet, type ListFilter } from './FilterSheet'
import { listText } from './list-text'

/** Search and filters above a list. Figma: MD-08. */
export function ListTools({
  after,
  children,
  filters,
  onChange,
  onSearch,
  placeholder,
  search,
}: {
  /** More of the last filter: next to it, or below where there is no room. */
  after?: ReactNode
  /** Buttons at the end of the row. */
  children?: ReactNode
  filters: ListFilter[]
  onChange: (values: Record<string, string>) => void
  onSearch: (search: string) => void
  placeholder: string
  search: string
}) {
  const text = listText(useLocale())
  const [typed, setTyped] = useState(search)
  const [known, setKnown] = useState(search)
  const [open, setOpen] = useState(false)
  // Conditions that were cleared elsewhere also empty the box.
  if (known !== search) {
    setKnown(search)
    if (typed.trim() !== search) setTyped(search)
  }

  useEffect(() => {
    if (typed.trim() === search) return
    const timer = setTimeout(() => onSearch(typed.trim()), 300)
    return () => clearTimeout(timer)
  }, [onSearch, search, typed])

  const chosen = filters.flatMap(({ always, options, value }) =>
    value || always
      ? [options.find((option) => option.value === value)?.label ?? value]
      : [],
  )
  // Without filters, the box itself shows the only condition.
  const conditions = filters.length
    ? [...(search ? [`"${search}"`] : []), ...chosen]
    : []
  const leads = filters.some(({ leading }) => leading)
  const clearable =
    Boolean(search) || filters.some(({ leading, value }) => value && !leading)

  const selects = (leading: boolean) =>
    filters
      .filter((filter) => Boolean(filter.leading) === leading)
      .map(({ id, label, options, value }) => (
        <Box
          key={id}
          display={['none', 'block']}
          flex={leading ? '0 1 280px' : '0 0 160px'}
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
        gap="12px"
        // Closer to the title of the page than to the list.
        mb={['0', '4px']}
        mt={['0', '-4px']}
      >
        <Flex
          alignItems="center"
          // With `after`, as wide as its boxes, so there may be room left.
          flex={['0 0 auto', after ? '0 1 744px' : '1']}
          gap={['8px', '12px']}
          minW="0"
        >
          {selects(true)}
          <Box
            as="search"
            flex={['1', leads ? '0 1 280px' : '0 1 320px']}
            minW="0"
          >
            <TextInput
              aria-label={placeholder}
              onChange={(event) => setTyped(event.target.value)}
              onKeyDown={(event) => {
                if (event.key === 'Enter' && !event.nativeEvent.isComposing)
                  onSearch(typed.trim())
              }}
              placeholder={placeholder}
              trailing={
                <Flex color="$text" flexShrink={0} order={-1}>
                  <MagnifyingGlassIcon aria-hidden="true" size={20} />
                </Flex>
              }
              type="search"
              value={typed}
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
                setTyped('')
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
