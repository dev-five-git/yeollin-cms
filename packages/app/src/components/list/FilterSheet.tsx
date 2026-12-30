'use client'

import { BottomSheet } from '@devup-ui/components'
import { css, Flex, Text, VStack } from '@devup-ui/react'
import { XIcon } from '@phosphor-icons/react/dist/ssr/X'
import { type ReactNode, useState } from 'react'

import { Button } from '@/components/common/Button'
import { IconButton } from '@/components/common/IconButton'
import { SelectField } from '@/components/common/SelectField'
import { useLocale } from '@/lib/locale'

import { listText } from './list-text'

export interface ListFilter {
  /** Said above the list on mobile even if it is the usual one. */
  always?: boolean
  id: string
  label: string
  /**
   * What the list is about. It comes before the search, with room for names, and
   * stays when the conditions are cleared.
   */
  leading?: boolean
  /** The first one means no condition. Its value is empty. */
  options: { label: string; value: string }[]
  value: string
}

/** The filters without the conditions that people set. */
export const clearedFilters = (filters: ListFilter[]) =>
  Object.fromEntries(
    filters.map(({ id, leading, value }) => [id, leading ? value : '']),
  )

/** Filters on mobile. They count once applied. Figma: 212:48499. */
export function FilterSheet({
  before,
  filters,
  onApply,
  onClose,
}: {
  /** Other conditions above the filters. `values` come back with the filters. */
  before?: {
    render: (
      values: Record<string, string>,
      change: (values: Record<string, string>) => void,
    ) => ReactNode
    values: Record<string, string>
  }
  filters: ListFilter[]
  /** Clearing gives the filters alone. */
  onApply: (values: Record<string, string>) => void
  onClose: () => void
}) {
  const locale = useLocale()
  const text = listText(locale)
  const [values, setValues] = useState<Record<string, string>>(() => ({
    ...before?.values,
    ...Object.fromEntries(filters.map(({ id, value }) => [id, value])),
  }))
  const apply = (next: Record<string, string>) => {
    onApply(next)
    onClose()
  }

  return (
    <BottomSheet
      aria-label={text.filter}
      classNames={{ content: css({ px: '16px' }) }}
      colors={{ backdrop: 'var(--overlay)' }}
      handleLabel={locale === 'en' ? 'Close' : '닫기'}
      onClose={onClose}
      open
    >
      <VStack gap="24px" pb="12px">
        <Flex alignItems="center" gap="12px">
          <Text as="h2" color="$title" flex="1" m="0" typography="h2">
            {text.filter}
          </Text>
          <IconButton
            aria-label={locale === 'en' ? 'Close' : '닫기'}
            onClick={onClose}
          >
            <XIcon aria-hidden="true" size={20} />
          </IconButton>
        </Flex>
        <VStack gap="16px">
          {before?.render(values, (next) => setValues({ ...values, ...next }))}
          {filters.map(({ id, label, options }) => (
            <SelectField
              key={id}
              id={`sheet-${id}`}
              label={label}
              onChange={(value) => setValues({ ...values, [id]: value })}
              options={options}
              value={values[id]}
            />
          ))}
        </VStack>
        <Flex
          gap="12px"
          selectors={{ '& > button': { flex: '1' } }}
          styleVars={{ buttonHeight: '44px' }}
        >
          <Button
            onClick={() => apply(clearedFilters(filters))}
            variant="secondary"
          >
            {text.clear}
          </Button>
          <Button onClick={() => apply(values)}>{text.apply}</Button>
        </Flex>
      </VStack>
    </BottomSheet>
  )
}
