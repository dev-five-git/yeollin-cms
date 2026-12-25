import { Suspense } from 'react'

import { MailTemplates } from '@/plugins/mail/MailTemplates'

export default function MailPage() {
  return (
    <Suspense>
      <MailTemplates />
    </Suspense>
  )
}
