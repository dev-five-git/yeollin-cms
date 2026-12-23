'use client'

import { Box, Flex, Grid, Text } from '@devup-ui/react'
import { type ReactNode, useEffect, useRef } from 'react'

import { Button } from '@/components/common/Button'
import { useLocale } from '@/lib/locale'

import { listText } from './list-text'

/** Toasts read it to stay above the bar. */
const ABOVE_BAR = '--above-bar'

/** What to do with the selected rows, at the bottom of the screen. */
export function SelectionBar({
  children,
  count,
  onClear,
}: {
  /** Buttons. The last one has a row of its own on mobile. */
  children: ReactNode
  count: number
  onClear: () => void
}) {
  const text = listText(useLocale())
  const bar = useRef<HTMLElement>(null)

  useEffect(() => {
    const root = document.documentElement
    const measure = () => {
      if (!bar.current) return
      const { top } = bar.current.getBoundingClientRect()
      root.style.setProperty(ABOVE_BAR, `${window.innerHeight - top + 16}px`)
    }
    const observer = new ResizeObserver(measure)
    if (bar.current) observer.observe(bar.current)
    window.addEventListener('resize', measure)
    // Where the list ends, the bar moves up with it.
    window.addEventListener('scroll', measure, true)
    return () => {
      observer.disconnect()
      window.removeEventListener('resize', measure)
      window.removeEventListener('scroll', measure, true)
      root.style.removeProperty(ABOVE_BAR)
    }
  }, [])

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
        gap={['12px', '24px']}
        left={['0', 'auto']}
        m={['0', '0 auto']}
        p={[
          '12px 16px calc(12px + env(safe-area-inset-bottom))',
          '12px 12px 12px 20px',
        ]}
        pos={['fixed', 'sticky']}
        right={['0', 'auto']}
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
            '& > button:last-of-type': { gridColumn: '1 / -1' },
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
