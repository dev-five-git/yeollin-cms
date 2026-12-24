import { DEMO_NOW, json, pageOf } from '@/lib/demo'
import type { PluginDemo } from '@/lib/plugin-parts'

type Row = Record<string, unknown>

const DELIVERIES = [
  {
    attempts: 1,
    createdAt: '2026-09-01T04:18:01.000Z',
    deliveredAt: '2026-09-01T04:18:02.000Z',
    eventId: 14,
    eventName: 'content.published',
    id: 'delivery-1',
    lastError: null,
    maxAttempts: 5,
    responseStatus: 204,
    status: 'delivered',
    updatedAt: '2026-09-01T04:18:02.000Z',
    webhookId: 'webhook-1',
  },
  {
    attempts: 3,
    createdAt: '2026-09-01T03:42:01.000Z',
    deliveredAt: null,
    eventId: 12,
    eventName: 'media.uploaded',
    id: 'delivery-2',
    lastError: 'The demo endpoint returned HTTP 503.',
    maxAttempts: 5,
    responseStatus: 503,
    status: 'dead_letter',
    updatedAt: '2026-09-01T03:45:01.000Z',
    webhookId: 'webhook-1',
  },
]

export const demo: PluginDemo = (server) => {
  let deliveries: Row[] = DELIVERIES.map((delivery) => ({ ...delivery }))
  let webhooks: Row[] = [
    {
      allowPrivateNetworks: false,
      createdAt: '2026-08-26T03:00:00.000Z',
      enabled: true,
      eventNames: ['content.published', 'media.uploaded'],
      hasSecret: true,
      id: 'webhook-1',
      name: 'Editorial automation',
      timeoutSeconds: 5,
      updatedAt: '2026-08-31T08:20:00.000Z',
      url: 'https://example.com/hooks/yeollin',
    },
  ]
  return {
    answer: ({ body, method, path, url }) => {
      if (path === '/api/webhooks' && method === 'GET') {
        return json({ webhooks })
      }
      if (path === '/api/webhooks' && method === 'POST') {
        const webhook = {
          ...body,
          createdAt: DEMO_NOW,
          hasSecret: true,
          id: `webhook-${server.next()}`,
          updatedAt: DEMO_NOW,
        }
        webhooks.unshift(webhook)
        return json(webhook, 201)
      }
      if (path === '/api/webhooks/deliveries' && method === 'GET') {
        const status = url.searchParams.get('status') ?? ''
        const found = deliveries.filter(
          (delivery) => status === '' || delivery.status === status,
        )
        const { items, page, pageSize } = pageOf(found, url, 25)
        return json({
          deliveries: items,
          page,
          pageSize,
          total: found.length,
        })
      }
      const retry = path.match(
        /^\/api\/webhooks\/deliveries\/([^/]+)\/retry$/,
      )?.[1]
      if (retry && method === 'POST') {
        const delivery = deliveries.find((entry) => entry.id === retry)
        if (!delivery) return json({ error: 'Delivery not found.' }, 404)
        Object.assign(delivery, {
          attempts: 0,
          lastError: null,
          responseStatus: null,
          status: 'pending',
          updatedAt: DEMO_NOW,
        })
        return json(delivery)
      }
      const id = path.match(/^\/api\/webhooks\/([^/]+)$/)?.[1]
      if (!id || id === 'settings') return null
      const webhook = webhooks.find((entry) => entry.id === id)
      if (!webhook) return json({ error: 'Webhook not found.' }, 404)
      if (method === 'PUT') {
        Object.assign(webhook, body, { hasSecret: true, updatedAt: DEMO_NOW })
      }
      if (method === 'DELETE') {
        webhooks = webhooks.filter((item) => item !== webhook)
        deliveries = deliveries.filter((item) => item.webhookId !== id)
      }
      return json(webhook)
    },
    records: [
      {
        action: 'edited',
        actor: 'admin',
        hours: 6,
        kind: 'change',
        name: 'webhooks.updated',
        payload: {
          changes: [
            {
              after: 'hooks.example.com/…c3d4',
              before: 'hooks.example.com/…a1b2',
              key: 'url',
            },
            {
              after: ['forms.submitted', 'content.published'],
              before: ['forms.submitted'],
              key: 'eventNames',
            },
            { after: null, before: null, key: 'secret' },
          ],
          name: '알림 메신저',
        },
      },
      {
        action: 'edited',
        actor: 'editor',
        hours: 7,
        kind: 'change',
        name: 'webhooks.updated',
        payload: {
          changes: [{ after: false, before: true, key: 'enabled' }],
          name: '알림 메신저',
        },
      },
    ],
  }
}
