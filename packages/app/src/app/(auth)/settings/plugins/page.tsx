import { readFile } from 'fs/promises'
import path from 'path'

import { PluginList } from '@/components/settings/PluginList'

export default async function PluginsPage() {
  // Prebuild wrote it from the plugins this build includes.
  const plugins = await readFile(
    path.join(process.cwd(), 'src', 'plugins.json'),
    'utf-8',
  ).catch(() => '[]')
  return <PluginList plugins={JSON.parse(plugins)} />
}
