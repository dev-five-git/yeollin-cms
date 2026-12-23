'use client'

import { BottomSheet } from '@devup-ui/components'
import { css, Flex, VStack } from '@devup-ui/react'
import { useState } from 'react'

import { Button } from '@/components/common/Button'
import { SelectField } from '@/components/common/SelectField'
import { useLocale } from '@/lib/locale'

import { listText } from './list-text'

export interface ListFilter {
  id: string
  label: string
  /** The first one means no condition. Its value is empty. */
  options: { label: string; value: string }[]
  value: string
}

/** Filters on mobile. They count once applied. Figma: 212:48499. */
export function FilterSheet({
  filters,
  onApply,
  onClose,
}: {
  filters: ListFilter[]
  onApply: (values: Record<string, string>) => void
  onClose: () => void
}) {
  const locale = useLocale()
  const text = listText(locale)
  const [values, setValues] = useState(() =>
    Object.fromEntries(filters.map(({ id, value }) => [id, value])),
  )
  const apply = (next: Record<string, string>) => {
    onApply(next)
    onClose()
  }

  return (
    <BottomSheet
      classNames={{ content: css({ px: '16px' }) }}
      colors={{ backdrop: 'var(--overlay)' }}
      handleLabel={locale === 'en' ? 'Close' : '닫기'}
      onClose={onClose}
      open
      title={text.filter}
    >
      <VStack gap="24px" pb="12px">
        <VStack gap="16px">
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
        <Flex gap="12px" selectors={{ '& > button': { flex: '1' } }}>
          <Button
            onClick={() =>
              apply(Object.fromEntries(filters.map(({ id }) => [id, ''])))
            }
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
