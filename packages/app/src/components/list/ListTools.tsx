'use client'

import { Box, Flex, Text } from '@devup-ui/react'
import { FunnelIcon } from '@phosphor-icons/react/dist/ssr/Funnel'
import { MagnifyingGlassIcon } from '@phosphor-icons/react/dist/ssr/MagnifyingGlass'
import { type ReactNode, useEffect, useState } from 'react'

import { Button } from '@/components/common/Button'
import { SelectField } from '@/components/common/SelectField'
import { TextInput } from '@/components/common/TextField'
import { useLocale } from '@/lib/locale'

import { FilterSheet, type ListFilter } from './FilterSheet'
import { listText } from './list-text'

/** Search and filters above a list. Figma: MD-08. */
export function ListTools({
  children,
  filters,
  onChange,
  onSearch,
  placeholder,
  search,
}: {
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

  const chosen = filters.flatMap(({ options, value }) =>
    value
      ? [options.find((option) => option.value === value)?.label ?? value]
      : [],
  )
  const conditions = [...(search ? [`"${search}"`] : []), ...chosen]
  const leads = filters.some(({ leading }) => leading)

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
        alignItems="center"
        gap={['8px', '12px']}
        // Closer to the title of the page than to the list.
        mb={['0', '4px']}
        mt={['0', '-4px']}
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
        <Box display={['none', 'block']} ml="auto">
          {children}
        </Box>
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
              onChange({
                ...Object.fromEntries(filters.map(({ id }) => [id, ''])),
                search: '',
              })
            }}
            p="12px"
            type="button"
            typography="body600"
          >
            {text.clear}
          </Box>
        </Flex>
      )}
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
