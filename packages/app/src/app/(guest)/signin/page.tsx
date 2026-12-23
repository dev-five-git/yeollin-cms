import type { Metadata } from 'next'

import { SignInForm } from '@/components/auth/SignInForm'

export const metadata: Metadata = { title: '로그인 - Yeollin CMS' }

export default function SignInPage() {
  return <SignInForm />
}
