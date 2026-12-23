import type { Metadata } from 'next'

import { AccountSettings } from '@/components/account/AccountSettings'

export const metadata: Metadata = { title: '내 계정 - Yeollin CMS' }

export default function AccountPage() {
  return <AccountSettings />
}
