'use client'

import { usePathname } from 'next/navigation'
import { useEffect } from 'react'

import { dismissError } from '@/lib/toast'

import { ToastArea } from './ToastArea'

/** Messages of the page. Errors go away with the screen that they are about. */
export function Toaster() {
  const pathname = usePathname()
  useEffect(() => dismissError, [pathname])
  return <ToastArea />
}
