'use client'

import { ErrorPage } from '@/components/error/ErrorPage'

/** A page failed. The header and menu around it still work. */
export default function PageFailed() {
  return <ErrorPage kind="failed" />
}
