import { Suspense } from 'react'

import { Memos } from '@/plugins/example-memo-plugin/Memos'

export default function MemosPage() {
  // The address says which memo is open.
  return (
    <Suspense>
      <Memos />
    </Suspense>
  )
}
