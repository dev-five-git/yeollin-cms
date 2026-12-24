'use client'

import { Box, Flex, Text, VStack } from '@devup-ui/react'
import type { ReactNode } from 'react'

import { Alert } from '@/components/common/Alert'
import { DayField } from '@/components/common/DayField'
import { FieldError } from '@/components/common/Field'
import { SideCard } from '@/components/content/SideCard'
import { useLocale } from '@/lib/locale'

import type { Days } from './shown'
import type { ShownText } from './shown-text'

/** The days on the site, and whatever else every language shares. */
export function ShowingCard({
  after,
  appears,
  before,
  error,
  id,
  onChange,
  owner,
  text,
  values,
}: {
  after?: ReactNode
  /** Whether saving puts it on the site at once. */
  appears: boolean
  before?: ReactNode
  /** What is wrong with the days. */
  error?: string
  /** Begins the IDs of the fields. */
  id: string
  /** Left out in the tabs of the other languages, which only show it. */
  onChange?: (values: Partial<Days>) => void
  /** The language whose tab can change it, in its own words. */
  owner: string
  text: ShownText
  values: Days
}) {
  const locale = useLocale()
  const locked = !onChange
  const day = (name: 'endsOn' | 'startsOn', label: string, empty?: string) => (
    <Box
      flex={['1', '0 0 150px']}
      id={name === 'endsOn' ? `${id}-lastDay` : undefined}
      minW="0"
    >
      <DayField
        disabled={locked}
        empty={empty}
        invalid={
          // Only an end before the start is about both days.
          name === 'endsOn' ? Boolean(error) : error === text.period.error
        }
        label={label}
        locale={locale}
        onChange={(value) => onChange?.({ [name]: value })}
        tooEarly={text.period.error}
        value={values[name]}
      />
    </Box>
  )

  return (
    <SideCard
      help={locked ? text.showingSettings.help(owner) : undefined}
      title={text.showingSettings.title}
    >
      <VStack gap="20px">
        {before}
        <VStack gap="8px" id={`${id}-endsOn`}>
          <Text color="$title" typography="body600">
            {text.period.label}
          </Text>
          <Flex alignItems="center" gap="8px">
            {day('startsOn', text.period.start, '')}
            <Text aria-hidden="true" color="$caption" typography="body">
              ~
            </Text>
            {day('endsOn', text.period.end, text.period.stays)}
          </Flex>
          {error && <FieldError id={`${id}-endsOn`}>{error}</FieldError>}
        </VStack>
        {appears && !locked && <Alert title={text.period.now} tone="info" />}
        {after}
      </VStack>
    </SideCard>
  )
}
