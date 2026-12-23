import type { Metadata } from 'next'

import { SetupWizard } from '@/components/auth/SetupWizard'

export const metadata: Metadata = { title: '처음 설정 - Yeollin CMS' }

export default function SetupPage() {
  return <SetupWizard />
}
