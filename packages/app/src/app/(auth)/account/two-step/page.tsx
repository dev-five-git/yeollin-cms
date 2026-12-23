import type { Metadata } from 'next'

import { TwoStepSettings } from '@/components/account/TwoStepSettings'

export const metadata: Metadata = { title: '2단계 인증 등록 - Yeollin CMS' }

export default function TwoStepPage() {
  return <TwoStepSettings />
}
