import { Flex, Text, VStack } from '@devup-ui/react'

import { Button } from '@/components/common/Button'
import { Card } from '@/components/common/Card'

import type { BackupState } from './api'
import type { BackupText } from './backup-text'

/** When the server makes backups by itself. Figma: 10:37956 and 124:184106. */
export function ScheduleCard({
  data,
  onChange,
  text,
  time,
}: {
  /** Nothing while it loads. */
  data?: BackupState
  onChange: () => void
  text: BackupText
  time: (moment: string) => string
}) {
  const { automatic, keep } = data?.settings ?? {}
  const words = text.schedule
  const rows = data
    ? [
        [words.frequency, automatic ? words.daily : words.off],
        [words.kept, words.keep(automatic ? keep : undefined)],
        [words.last, data.lastSuccessAt ? time(data.lastSuccessAt) : '-'],
      ]
    : [words.frequency, words.kept, words.last].map((name) => [name, ''])
  return (
    <Card
      aside={
        <Button
          aria-haspopup="dialog"
          aria-label={words.labelOf}
          disabled={!data}
          onClick={onChange}
          size="sm"
          variant="secondary"
        >
          {words.label}
        </Button>
      }
      title={words.title}
    >
      <VStack as="dl" borderTop="solid 1px $border" m="0">
        {rows.map(([name, value]) => (
          <Flex key={name} flexDirection={['column', 'row']}>
            <Flex
              alignItems="center"
              as="dt"
              bg="$gray100"
              borderBottom="solid 1px $borderLight"
              flexShrink={0}
              minH={['52px', '54px']}
              px="16px"
              py="14px"
              w={['100%', '160px']}
            >
              <Text color="$title" typography="body600" wordBreak="keep-all">
                {name}
              </Text>
            </Flex>
            <Flex
              alignItems="center"
              as="dd"
              borderBottom="solid 1px $borderLight"
              flex="1"
              m="0"
              minH={['52px', '54px']}
              minW="0"
              px="16px"
              py="14px"
            >
              <Text color="$text" typography="body" wordBreak="keep-all">
                {value}
              </Text>
            </Flex>
          </Flex>
        ))}
      </VStack>
    </Card>
  )
}
