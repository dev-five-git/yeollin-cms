import type { Metadata } from 'next'

import { MissingPage } from '@/components/layout/MissingPage'
import { readMenu } from '@/lib/menu-file'

export const metadata: Metadata = {
  title: '페이지를 찾을 수 없습니다 - Yeollin CMS',
}

export default async function NotFound() {
  return <MissingPage menu={await readMenu()} />
}
