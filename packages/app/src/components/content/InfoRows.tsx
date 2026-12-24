import { Flex, Text, VStack } from '@devup-ui/react'
import type { ReactNode } from 'react'

/** What is known about an entry, one line each. */
export function InfoRows({ rows }: { rows: [string, ReactNode][] }) {
  return (
    <VStack as="dl" gap="16px" m="0">
      {rows.map(([term, value]) => (
        <Flex key={term} alignItems="center" gap="12px">
          <Text
            as="dt"
            color="$caption"
            flexShrink={0}
            typography="body"
            w="96px"
          >
            {term}
          </Text>
          <Text
            as="dd"
            color="$text"
            flex="1"
            m="0"
            minW="0"
            overflowWrap="anywhere"
            typography="body"
          >
            {value}
          </Text>
        </Flex>
      ))}
    </VStack>
  )
}
