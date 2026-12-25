import { Box } from '@devup-ui/react'

const DAY = /(\d{4}-\d{2}-\d{2})/

/** Text in which no line ends in the middle of a day such as 2026-11-15. */
export function WholeDays({ children }: { children: string }) {
  return children.split(DAY).map((part, index) =>
    index % 2 ? (
      <Box key={index} as="span" whiteSpace="nowrap">
        {part}
      </Box>
    ) : (
      part
    ),
  )
}
