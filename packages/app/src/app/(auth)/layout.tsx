import { readFile } from 'fs/promises'
import path from 'path'

import { AppShell } from '@/components/layout/AppShell'
import { buildMenu, type MenuEntry } from '@/lib/menu'

export default async function AuthLayout({
  children,
}: {
  children: React.ReactNode
}) {
  // Written by prebuild from the plugins this build includes.
  const entries: MenuEntry[] = JSON.parse(
    await readFile(path.join(process.cwd(), 'src', 'menus.json'), 'utf-8'),
  )

  return <AppShell menu={buildMenu(entries)}>{children}</AppShell>
}
