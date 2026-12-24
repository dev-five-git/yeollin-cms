'use client'

import { Flex, Text } from '@devup-ui/react'

import { useLocale } from '@/lib/locale'

import { chosenOf, EVENTS } from './webhook-events'
import type { WebhooksText } from './webhooks-text'

/** How many events have room in a row. */
const SHOWN = 2

/** What a webhook asks for, as short as it has to be in the list. */
export function EventTags({
  names,
  text,
}: {
  names: string[]
  text: WebhooksText
}) {
  const locale = useLocale()
  const chosen = chosenOf(names).map(({ short }) => short[locale])
  if (chosen.length === 0) {
    return (
      <Text color="$caption" typography="caption">
        {text.noEvents}
      </Text>
    )
  }
  const all = chosen.length === EVENTS.length
  const shown = all ? [text.allEvents] : chosen.slice(0, SHOWN)
  const more = all ? 0 : chosen.length - shown.length
  return (
    <>
      <Flex display={['none', 'flex']} flexWrap="wrap" gap="6px">
        {[...shown, ...(more > 0 ? [text.more(more)] : [])].map((name) => (
          <Text
            key={name}
            as="span"
            bg="$gray100"
            borderRadius="6px"
            color="$text"
            px="10px"
            py="4px"
            typography="caption"
            whiteSpace="nowrap"
          >
            {name}
          </Text>
        ))}
      </Flex>
      <Text
        color="$caption"
        display={['block', 'none']}
        typography="caption"
        wordBreak="keep-all"
      >
        {shown.join(' · ')}
        {more > 0 && ` ${text.more(more)}`}
      </Text>
    </>
  )
}
