import { Box, Flex, Text, VStack } from '@devup-ui/react'
import { PlusIcon } from '@phosphor-icons/react/dist/ssr/Plus'

import { Button } from '@/components/common/Button'
import { Card } from '@/components/common/Card'
import { FieldError } from '@/components/common/Field'
import { TextInput } from '@/components/common/TextField'

import type { SettingsText } from './settings-text'

export const RETURN_URL = 'return-url'

/** Where people may come back to from a service. Figma: 54:29437 and 292:147183. */
export function ReturnUrlsCard({
  error,
  onAdd,
  onRemove,
  onType,
  text,
  typed,
  urls,
}: {
  error?: string
  onAdd: () => void
  onRemove: (url: string) => void
  onType: (text: string) => void
  text: SettingsText
  /** An address that is not in the list yet. */
  typed: string
  urls: string[]
}) {
  const words = text.returnUrls
  return (
    <Card description={words.help} title={words.title}>
      {urls.length === 0 ? (
        <Text color="$caption" typography="body" wordBreak="keep-all">
          {words.empty}
        </Text>
      ) : (
        <VStack
          as="ul"
          border="solid 1px $borderLight"
          borderRadius="8px"
          listStyle="none"
          m="0"
          p="0"
        >
          {urls.map((url, index) => (
            <Flex
              key={url}
              alignItems="center"
              as="li"
              borderTop={index > 0 ? 'solid 1px $borderLight' : 'none'}
              gap="12px"
              pl="16px"
              pr="8px"
              py="8px"
            >
              <Text
                color="$text"
                flex="1"
                minW="0"
                overflowWrap="anywhere"
                typography="code"
              >
                {url}
              </Text>
              <Button
                aria-label={words.removeOf(url)}
                onClick={() => {
                  onRemove(url)
                  document.getElementById(RETURN_URL)?.focus()
                }}
                size="sm"
                variant="secondary"
              >
                {words.remove}
              </Button>
            </Flex>
          ))}
        </VStack>
      )}
      <VStack gap="8px">
        <Flex alignItems="center" gap="12px">
          <Box flex="1" minW="0">
            <TextInput
              aria-describedby={error && `${RETURN_URL}-error`}
              aria-label={words.label}
              autoCapitalize="none"
              autoComplete="off"
              id={RETURN_URL}
              inputMode="url"
              invalid={Boolean(error)}
              onChange={({ currentTarget }) => onType(currentTarget.value)}
              onKeyDown={(event) => {
                if (event.key !== 'Enter' || event.nativeEvent.isComposing) {
                  return
                }
                event.preventDefault()
                onAdd()
              }}
              placeholder="https://"
              value={typed}
            />
          </Box>
          <Button
            icon={<PlusIcon aria-hidden="true" size={20} />}
            onClick={onAdd}
            variant="secondary"
          >
            {text.add}
          </Button>
        </Flex>
        {error && <FieldError id={RETURN_URL}>{error}</FieldError>}
      </VStack>
    </Card>
  )
}
