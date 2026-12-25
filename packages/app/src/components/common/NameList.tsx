import { Text, VStack } from '@devup-ui/react'

import { WholeDays } from './WholeDays'

const NAMED = 3

/** Names what a dialog is about. Figma: MD-01 (10:23365). */
export function NameList({
  more,
  names,
  spaced = false,
}: {
  /** Stands for the names that there is no room for. */
  more: (count: number) => string
  names: string[]
  /** For names of different kinds of things. */
  spaced?: boolean
}) {
  const rest = names.length - NAMED
  return (
    <VStack
      bg="$gray100"
      borderRadius="8px"
      gap={spaced ? '4px' : '0'}
      px="16px"
      py="12px"
    >
      {names.slice(0, NAMED).map((name, index) => (
        <Text
          key={index}
          color="$title"
          overflowWrap="anywhere"
          typography="body600"
        >
          <WholeDays>{name}</WholeDays>
        </Text>
      ))}
      {rest > 0 && (
        <Text color="$title" typography="body600">
          {more(rest)}
        </Text>
      )}
    </VStack>
  )
}
