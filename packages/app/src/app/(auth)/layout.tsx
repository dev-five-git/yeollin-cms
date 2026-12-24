import { AppShell } from '@/components/layout/AppShell'
import { keepsDeleted, readMenu } from '@/lib/menu-file'

export default async function AuthLayout({
  children,
}: {
  children: React.ReactNode
}) {
  return (
    <AppShell keepsDeleted={await keepsDeleted()} menu={await readMenu()}>
      {children}
    </AppShell>
  )
}
