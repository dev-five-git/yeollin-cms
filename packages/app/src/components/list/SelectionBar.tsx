import { Flex, Text } from '@devup-ui/react'
import type { ReactNode } from 'react'

import { Button } from '@/components/common/Button'
import { useLocale } from '@/lib/locale'

import { listText } from './list-text'

/** What to do with the selected rows, at the bottom of the screen. */
export function SelectionBar({
  children,
  count,
  onClear,
}: {
  children: ReactNode
  count: number
  onClear: () => void
}) {
  const text = listText(useLocale())
  return (
    <Flex
      alignItems={['stretch', 'center']}
      aria-label={text.selected(count)}
      as="section"
      bg="$containerBackground"
      border="solid 1px $borderLight"
      borderRadius="12px"
      bottom={['16px', '24px']}
      boxShadow="0 4px 16px $shadow"
      flexDirection={['column', 'row']}
      gap={['12px', '24px']}
      m={['0', '0 auto']}
      p={['16px', '12px 12px 12px 20px']}
      pos="sticky"
      w={['100%', 'fit-content']}
      zIndex={10}
    >
      <Text aria-live="polite" color="$link" typography="body600">
        {text.selected(count)}
      </Text>
      <Flex
        flexWrap="wrap"
        gap="8px"
        selectors={{
          '& > button': { flex: ['1 0 calc(50% - 4px)', '0 0 auto'] },
        }}
      >
        <Button onClick={onClear} variant="secondary">
          {text.clearSelection}
        </Button>
        {children}
      </Flex>
    </Flex>
  )
}
