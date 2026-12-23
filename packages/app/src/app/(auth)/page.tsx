import type { Metadata } from 'next'

import { Dashboard } from '@/components/dashboard/Dashboard'

export const metadata: Metadata = { title: '대시보드 - Yeollin CMS' }

export default function DashboardPage() {
  return <Dashboard />
}
