import type { Metadata } from 'next'

import { Branding } from '@/plugins/site/Branding'

export const metadata: Metadata = { title: '브랜딩 - Yeollin CMS' }

export default function BrandingPage() {
  return <Branding />
}
