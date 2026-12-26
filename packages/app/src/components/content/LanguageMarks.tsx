import { Tooltip } from '@devup-ui/components'
import { Flex, Text } from '@devup-ui/react'
import { CheckCircleIcon } from '@phosphor-icons/react/dist/ssr/CheckCircle'
import { CircleIcon } from '@phosphor-icons/react/dist/ssr/Circle'
import { CircleHalfIcon } from '@phosphor-icons/react/dist/ssr/CircleHalf'
import { WarningCircleIcon } from '@phosphor-icons/react/dist/ssr/WarningCircle'

import type { ContentEntry, LanguageState } from '@/lib/content'
import { nativeName } from '@/lib/content-edit'

import type { ContentText } from './list-words'

/** Colors of the states, with those of the design. */
export const STATE_COLORS = {
  complete: '$success',
  draft: '$warning',
  missing: '$caption',
  outdated: '$error',
} as const

const STATE_ICONS = {
  complete: CheckCircleIcon,
  draft: CircleHalfIcon,
  missing: CircleIcon,
  outdated: WarningCircleIcon,
}

/** Filled where it is small and stands without a word. */
export function StateIcon({
  filled = false,
  size,
  state,
}: {
  filled?: boolean
  size: number
  state: LanguageState
}) {
  const Icon = STATE_ICONS[state]
  return (
    <Icon
      // The left half is the filled one.
      mirrored={state === 'draft'}
      size={size}
      weight={filled && state !== 'missing' ? 'fill' : 'regular'}
    />
  )
}

/** How far each language is. The shapes differ, not only the colors. */
export function LanguageMarks({
  languages,
  text,
}: {
  languages: ContentEntry['languages']
  text: ContentText
}) {
  const shown = languages.length > 6 ? languages.slice(0, 5) : languages
  const description = languages
    .map(
      (language) =>
        `${nativeName(language.locale)} ${text.states[language.state]}`,
    )
    .join(', ')

  return (
    <Tooltip content={description}>
      <Flex
        _focusVisible={{ boxShadow: '0 0 0 2px $primary', outline: 'none' }}
        alignItems="center"
        borderRadius="4px"
        columnGap="8px"
        flexWrap="wrap"
        rowGap="2px"
        tabIndex={0}
        w="fit-content"
      >
        <Text
          h="1px"
          overflow="hidden"
          pos="absolute"
          w="1px"
          whiteSpace="nowrap"
        >
          {description}
        </Text>
        {shown.map(({ locale: code, state }) => (
          <Flex key={code} alignItems="center" aria-hidden="true" gap="2px">
            <Text
              color={state === 'missing' ? '$caption' : '$text'}
              typography="caption600"
              whiteSpace="nowrap"
            >
              {code.toUpperCase()}
            </Text>
            <Flex
              color={
                {
                  complete: '$success',
                  draft: '$warning',
                  missing: '$caption',
                  outdated: '$error',
                }[state]
              }
            >
              <StateIcon filled size={14} state={state} />
            </Flex>
          </Flex>
        ))}
        {shown.length < languages.length && (
          <Text aria-hidden="true" color="$caption" typography="caption600">
            +{languages.length - shown.length}
          </Text>
        )}
      </Flex>
    </Tooltip>
  )
}
