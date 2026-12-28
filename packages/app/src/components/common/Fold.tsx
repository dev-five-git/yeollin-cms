import { Box, VStack } from '@devup-ui/react'
import type { ReactNode } from 'react'

/** What a switch above it is about, folded away while the switch is off. */
export function Fold({
  children,
  open,
}: {
  children: ReactNode
  open: boolean
}) {
  return (
    <Box
      _motionReduce={{ transition: 'none' }}
      display="grid"
      gridTemplateRows={open ? '1fr' : '0fr'}
      inert={!open}
      // The parts of a card are 16px apart, which nothing is left of either.
      mt="-16px"
      transition="grid-template-rows 200ms ease-out, visibility 200ms"
      visibility={open ? 'visible' : 'hidden'}
    >
      {/* Room for the rings around what has the focus. */}
      <Box m="0 -4px -4px" minH="0" overflow="hidden">
        <VStack gap="16px" p="16px 4px 4px">
          {children}
        </VStack>
      </Box>
    </Box>
  )
}
