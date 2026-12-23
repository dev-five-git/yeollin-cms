import { AppShell } from '@/components/layout/AppShell'
import { readMenu } from '@/lib/menu-file'

export default async function AuthLayout({
  children,
}: {
  children: React.ReactNode
}) {
  return <AppShell menu={await readMenu()}>{children}</AppShell>
}
