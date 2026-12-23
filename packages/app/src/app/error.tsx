'use client'

import { ErrorCard } from '@/components/error/ErrorCard'

/** Something outside the pages failed, so the menu cannot be relied on. */
export default function AdminFailed() {
  return <ErrorCard kind="failed" />
}
