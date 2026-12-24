import { AppShell } from '@/components/layout/AppShell'
import { readBuild, readMenu } from '@/lib/menu-file'

export default async function AuthLayout({
  children,
}: {
  children: React.ReactNode
}) {
  return (
    <AppShell menu={await readMenu()} plugins={await readBuild()}>
      {children}
    </AppShell>
  )
}
