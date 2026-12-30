'use client'

import { Box, Flex, Grid, Text } from '@devup-ui/react'
import { type ReactNode, useRef } from 'react'

import { Button } from '@/components/common/Button'
import { useAboveBar } from '@/lib/above-bar'
import { useLocale } from '@/lib/locale'

import { listText } from './list-text'

/** What to do with the selected rows, at the bottom of the screen. Figma: 10:9131. */
export function SelectionBar({
  children,
  count,
  onClear,
}: {
  /** Buttons, two in a row on mobile. An odd one has the last row to itself. */
  children: ReactNode
  count: number
  onClear: () => void
}) {
  const text = listText(useLocale())
  const bar = useRef<HTMLElement>(null)

  useAboveBar(bar, 16)

  return (
    <>
      {/* Lets the last row scroll out from behind the bar. */}
      <Box display={['block', 'none']} h="var(--above-bar, 0px)" />
      <Flex
        ref={bar}
        alignItems={['stretch', 'center']}
        aria-label={text.selected(count)}
        as="section"
        bg="$containerBackground"
        border="solid 1px $borderLight"
        borderRadius={['0', '12px']}
        borderWidth={['1px 0 0', '1px']}
        bottom={['0', '24px']}
        boxShadow="0 4px 16px $shadow"
        flexDirection={['column', 'row']}
        gap={['8px', '24px']}
        left={['0', 'auto']}
        m={['0', '0 auto']}
        p={[
          '12px 16px calc(12px + env(safe-area-inset-bottom))',
          '12px 12px 12px 20px',
        ]}
        pos={['fixed', 'sticky']}
        right={['0', 'auto']}
        styleVars={{ buttonHeight: '44px' }}
        zIndex={10}
      >
        <Flex alignItems="center" justifyContent="space-between">
          <Text aria-live="polite" color="$link" typography="body600">
            {text.selected(count)}
          </Text>
          <Box display={['block', 'none']} mr="-16px">
            <Button onClick={onClear} variant="text">
              {text.clearSelection}
            </Button>
          </Box>
        </Flex>
        <Grid
          alignItems="center"
          display={['grid', 'flex']}
          gap="8px"
          gridTemplateColumns="1fr 1fr"
          selectors={{
            '& > button:last-of-type:nth-of-type(odd)': {
              gridColumn: '1 / -1',
            },
          }}
        >
          <Box display={['none', 'block']}>
            <Button onClick={onClear} variant="secondary">
              {text.clearSelection}
            </Button>
          </Box>
          {children}
        </Grid>
      </Flex>
    </>
  )
}
