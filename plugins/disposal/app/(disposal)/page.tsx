import { Suspense } from 'react'

import { Disposal } from '@/plugins/disposal/Disposal'

export default function DisposalPage() {
  return (
    <Suspense>
      <Disposal />
    </Suspense>
  )
}
