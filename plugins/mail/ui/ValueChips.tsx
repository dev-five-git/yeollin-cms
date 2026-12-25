import { Button, Flex, Text, VStack } from '@devup-ui/react'

import { useLocale } from '@/lib/locale'

import type { MailsText } from './mails-text'
import { inBraces, type MailValue } from './values'

/** What a mail can have. Pressing one puts it into the text. */
export function ValueChips({
  onInsert,
  text,
  values,
}: {
  onInsert: (text: string) => void
  text: MailsText
  values: MailValue[]
}) {
  const locale = useLocale()
  return (
    <VStack gap="8px">
      <Text color="$caption" typography="caption600" wordBreak="keep-all">
        {text.values}
      </Text>
      <Flex flexWrap="wrap" gap="6px">
        {values.map(({ key, name, needed }) => (
          <Button
            key={key}
            _focusVisible={{ boxShadow: '0 0 0 2px $primary', outline: 'none' }}
            _hover={{ bg: '$primaryBgDark' }}
            bg="$primaryBg"
            border="none"
            borderRadius="6px"
            color="$link"
            cursor="pointer"
            onClick={() => onInsert(inBraces(name[locale]))}
            // The place in the text stays where it is.
            onMouseDown={(event) => event.preventDefault()}
            px="10px"
            py="4px"
            type="button"
            typography="caption600"
          >
            {inBraces(name[locale])}
            {needed && ` · ${text.needed}`}
          </Button>
        ))}
      </Flex>
    </VStack>
  )
}
