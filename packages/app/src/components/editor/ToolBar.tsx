'use client'

import { Box, Flex } from '@devup-ui/react'
import { type ReactNode, useEffect, useRef, useState } from 'react'

/**
 * Groups of tools above the text. On mobile they are one row that scrolls
 * sideways, and fades out where more follow. Figma: 222:38506.
 */
export function ToolBar({
  children,
  label,
}: {
  children: ReactNode
  label: string
}) {
  const row = useRef<HTMLDivElement>(null)
  const [more, setMore] = useState(false)
  const measure = (element: HTMLElement) =>
    setMore(element.scrollWidth - element.clientWidth - element.scrollLeft > 4)

  useEffect(() => {
    const element = row.current
    if (!element) return
    const observer = new ResizeObserver(() => measure(element))
    observer.observe(element)
    return () => observer.disconnect()
  }, [])

  return (
    <Box pos="relative">
      <Flex
        ref={row}
        alignItems="center"
        aria-label={label}
        bg="$gray100"
        borderBottom="solid 1px $border"
        borderRadius="7px 7px 0 0"
        flexWrap={['nowrap', 'wrap']}
        gap="2px"
        onScroll={(event: React.UIEvent<HTMLElement>) =>
          measure(event.currentTarget)
        }
        overflowX={['auto', 'visible']}
        px="8px"
        py="6px"
        role="toolbar"
        scrollbarWidth="none"
      >
        {children}
      </Flex>
      {more && (
        <Box
          bg="linear-gradient(90deg, transparent, $gray100 75%)"
          borderRadius="0 7px 0 0"
          bottom="1px"
          pointerEvents="none"
          pos="absolute"
          right="0"
          top="0"
          w="32px"
        />
      )}
    </Box>
  )
}
