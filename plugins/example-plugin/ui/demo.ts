import { json } from '@/lib/demo'
import type { PluginDemo } from '@/lib/plugin-parts'

const ITEMS = [
  {
    createdAt: '2024-01-01T00:00:00Z',
    description: 'This is the first example item',
    id: '1',
    name: 'First Item',
  },
  { createdAt: '2024-01-02T00:00:00Z', id: '2', name: 'Second Item' },
]

export const demo: PluginDemo = () => ({
  answer: ({ path }) =>
    path === '/api/example-plugin/items' ? json(ITEMS) : null,
  settings: {
    homepageMessage: '열린 CMS 데모에 오신 것을 환영합니다',
    maintenanceMode: false,
  },
})
