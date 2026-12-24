import type { PluginActivity } from '@/lib/plugin-parts'
import { collectionTitle, titleOf } from '@/lib/plugins'

const string = (value: unknown) => (typeof value === 'string' ? value : '')

export const activity: PluginActivity = {
  describe: ({ name, payload }, { locale, on, plugins }) => {
    if (name !== 'trash.purged') return undefined
    const kind = string(payload.kind)
    const owner = plugins.find((plugin) => plugin.name === kind)
    return on(
      owner
        ? titleOf(owner, locale)
        : collectionTitle(plugins, kind.replace(/^content\./, ''), locale),
      string(payload.name),
    )
  },
}
