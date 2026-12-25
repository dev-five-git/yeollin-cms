import { Suspense } from 'react'

import { MailHistory } from '@/plugins/mail/MailHistory'

export default function MailHistoryPage() {
  return (
    <Suspense>
      <MailHistory />
    </Suspense>
  )
}
