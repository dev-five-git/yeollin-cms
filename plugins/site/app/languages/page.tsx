import type { Metadata } from 'next'

import { Languages } from '@/plugins/site/Languages'

export const metadata: Metadata = { title: '언어 - Yeollin CMS' }

export default function LanguagesPage() {
  return <Languages />
}
