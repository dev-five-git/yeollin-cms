import type { Metadata } from 'next'

import { Dashboard } from '@/components/dashboard/Dashboard'
import { readMenu } from '@/lib/menu-file'

export const metadata: Metadata = { title: '대시보드 - Yeollin CMS' }

export default async function DashboardPage() {
  return <Dashboard menu={await readMenu()} />
}
