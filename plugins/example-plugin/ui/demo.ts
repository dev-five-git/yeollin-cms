import type { PluginDemo } from '@/lib/plugin-parts'

export const demo: PluginDemo = () => ({
  settings: {
    homepageMessage: 'Welcome to the Yeollin CMS demo',
    maintenanceMode: false,
  },
})
