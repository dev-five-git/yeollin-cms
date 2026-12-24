'use client'

import { Box, Flex, Text, VStack } from '@devup-ui/react'

import { Alert } from '@/components/common/Alert'
import { DayField } from '@/components/common/DayField'
import { FieldError } from '@/components/common/Field'
import { SelectField } from '@/components/common/SelectField'
import { TextField } from '@/components/common/TextField'
import { SideCard } from '@/components/content/SideCard'
import { useLocale } from '@/lib/locale'

import type { Position } from './api'
import type { BannersText } from './banners-text'

/** What every language of a banner shares. */
export interface Shared {
  /** Empty if it stays. */
  endsOn: string
  name: string
  positionId: string
  /** Empty for the day on which someone saves it. */
  startsOn: string
}

export function ShowingCard({
  appears,
  errors,
  onChange,
  owner,
  positions,
  text,
  values,
}: {
  /** Whether saving puts it on the site at once. */
  appears: boolean
  errors: Record<string, string>
  /** Left out in the tabs of the other languages, which only show it. */
  onChange?: (values: Partial<Shared>) => void
  /** The language whose tab can change it, in its own words. */
  owner: string
  positions: Position[]
  text: BannersText
  values: Shared
}) {
  const locale = useLocale()
  const locked = !onChange
  const change = (next: Partial<Shared>) => onChange?.(next)
  const day = (name: 'endsOn' | 'startsOn', label: string, empty?: string) => (
    <Box
      flex={['1', '0 0 150px']}
      id={name === 'endsOn' ? 'banner-lastDay' : undefined}
      minW="0"
    >
      <DayField
        disabled={locked}
        empty={empty}
        invalid={
          // Only an end before the start is about both days.
          name === 'endsOn'
            ? Boolean(errors.endsOn)
            : errors.endsOn === text.period.error
        }
        label={label}
        locale={locale}
        onChange={(value) => change({ [name]: value })}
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
        <SelectField
          disabled={locked}
          id="banner-positionId"
          label={text.position}
          onChange={(positionId) => change({ positionId })}
          options={positions.map(({ id, name }) => ({
            label: name,
            value: id,
          }))}
          value={values.positionId}
        />
        <VStack gap="8px" id="banner-endsOn">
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
          {errors.endsOn && (
            <FieldError id="banner-endsOn">{errors.endsOn}</FieldError>
          )}
        </VStack>
        {appears && !locked && <Alert title={text.period.now} tone="info" />}
        <TextField
          disabled={locked}
          error={errors.name}
          help={text.name.help}
          id="banner-name"
          label={text.name.label}
          maxLength={200}
          onChange={(event) => change({ name: event.target.value })}
          placeholder={text.name.placeholder}
          value={values.name}
        />
      </VStack>
    </SideCard>
  )
}
