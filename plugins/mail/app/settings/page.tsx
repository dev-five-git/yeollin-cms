import { Suspense } from 'react'

import { MailSettings } from '@/plugins/mail/MailSettings'

export default function MailSettingsPage() {
  return (
    <Suspense>
      <MailSettings />
    </Suspense>
  )
}
