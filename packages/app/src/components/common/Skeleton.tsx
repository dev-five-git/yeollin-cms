import { Box, keyframes } from '@devup-ui/react'

const appear = keyframes({ from: { opacity: 0 }, to: { opacity: 1 } })

/** Gray stand-in for content that takes longer than a second to load. Figma: 10:4488. */
export function Skeleton({ height, width }: { height: string; width: string }) {
  return (
    <Box
      animation={`${appear} 200ms ease-out 1s both`}
      aria-hidden="true"
      bg="$gray200"
      borderRadius="6px"
      h={height}
      maxW="100%"
      w={width}
    />
  )
}
