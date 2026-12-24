import type { Metadata } from 'next'

import { readMenu } from '@/lib/menu-file'
import { Dashboard } from '@/plugins/dashboard/Dashboard'

export const metadata: Metadata = { title: '대시보드 - Yeollin CMS' }

export default async function DashboardPage() {
  return <Dashboard menu={await readMenu()} />
}
