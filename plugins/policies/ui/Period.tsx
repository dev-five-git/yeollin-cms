import { Box } from '@devup-ui/react'

import type { VersionSummary } from './api'
import type { PoliciesText } from './policies-text'

/** Days in force, such as 2025-06-01 ~ 2026-02-28. Lines only break between the two. */
export function Period({
  text,
  version: { effectiveOn, endedOn },
}: {
  text: PoliciesText
  version: VersionSummary
}) {
  return (
    <>
      <Box as="span" whiteSpace="nowrap">
        {`${effectiveOn} ~`}
      </Box>{' '}
      <Box as="span" whiteSpace="nowrap">
        {endedOn ?? text.now}
      </Box>
    </>
  )
}
