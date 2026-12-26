import { Button, Flex, Text } from '@devup-ui/react'

import type { LanguageState } from '@/lib/content'
import { nativeName } from '@/lib/content-edit'

import { StateIcon } from './LanguageMarks'

/** Languages of an entry with how far each one is, if that matters. Figma: MD-07 (10:4182). */
export function LanguageTabs({
  label,
  onChange,
  states,
  tabs,
  value,
  wrap = false,
}: {
  label: string
  onChange: (locale: string) => void
  /** What the states are called. */
  states?: Record<LanguageState, string>
  tabs: { locale: string; state?: LanguageState }[]
  value: string
  /** Goes on in the next row where there is no room, instead of scrolling. */
  wrap?: boolean
}) {
  return (
    <Flex
      aria-label={label}
      flexWrap={wrap ? 'wrap' : 'nowrap'}
      gap="8px"
      overflowX="auto"
      role="tablist"
    >
      {tabs.map(({ locale, state }) => {
        const selected = locale === value
        return (
          <Button
            key={locale}
            _focusVisible={{
              boxShadow: 'inset 0 0 0 2px $primary',
              outline: 'none',
            }}
            _hover={{ bg: selected ? '$primaryBg' : '$gray100' }}
            alignItems="center"
            aria-selected={selected}
            bg={selected ? '$primaryBg' : '$containerBackground'}
            border="solid 1px"
            borderColor={selected ? '$primary' : '$border'}
            borderRadius="8px"
            cursor="pointer"
            display="flex"
            flexShrink={0}
            gap="10px"
            h="44px"
            onClick={() => onChange(locale)}
            px="16px"
            py="0"
            role="tab"
            type="button"
          >
            <Text color={selected ? '$link' : '$text'} typography="body600">
              {nativeName(locale)}
            </Text>
            {state && states && (
              <Flex
                alignItems="center"
                color={
                  {
                    complete: '$success',
                    draft: '$warning',
                    missing: '$caption',
                    outdated: '$error',
                  }[state]
                }
                gap="4px"
              >
                <StateIcon size={16} state={state} />
                <Text typography="caption600">{states[state]}</Text>
              </Flex>
            )}
          </Button>
        )
      })}
    </Flex>
  )
}
