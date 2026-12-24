import { PluginList } from '@/components/settings/PluginList'
import { readPlugins } from '@/lib/menu-file'

export default async function PluginsPage() {
  return <PluginList plugins={await readPlugins()} />
}
