import { DEMO_NOW, json, pageOf } from '@/lib/demo'
import type { PluginDemo } from '@/lib/plugin-parts'

import type { Delivery, Webhook, WebhookDraft } from './api'
import { NEW_WEBHOOK, problemsOf } from './webhook-draft'
import { EVENTS } from './webhook-events'

interface Row extends Delivery {
  /** When one that is sent again gets there. */
  arrives?: number
  webhookId: string
}

const HOUR = 3_600_000

/** The host and the last letters, as the server shortens it. */
function shortAddress(address: string) {
  const { host, pathname, search } = new URL(address)
  const rest = (pathname + search).slice(1)
  if (!rest) return host
  return `${host}/…${rest.length < 8 ? '' : rest.slice(-4)}`
}

const deliveriesOf = (
  webhookId: string,
  count: number,
  eventNames: string[],
): Row[] =>
  Array.from({ length: count }, (_, index) => ({
    attempts: 1,
    createdAt: new Date(
      Date.parse(DEMO_NOW) - (1 + index * 9) * HOUR,
    ).toISOString(),
    eventName: eventNames[index % eventNames.length],
    failure: null,
    id: `${webhookId}-delivery-${index + 1}`,
    responseStatus: 200,
    status: 'delivered',
    webhookId,
  }))

export const demo: PluginDemo = (server) => {
  let webhooks: (WebhookDraft & { id: string })[] = [
    {
      ...NEW_WEBHOOK,
      eventNames: [
        'content.published',
        'content.updated',
        'content.deleted',
        'media.deleted',
      ],
      id: 'webhook-1',
      name: '홈페이지 캐시 갱신',
      url: 'https://www.example.com/hooks/cms-7f3k',
    },
    {
      ...NEW_WEBHOOK,
      eventNames: ['forms.submitted'],
      id: 'webhook-2',
      name: '알림 메신저',
      url: 'https://hooks.example.com/services/T0/a1b2',
    },
  ]
  let deliveries = [
    ...deliveriesOf('webhook-1', 12, ['content.published', 'content.updated']),
    ...deliveriesOf('webhook-2', 38, ['forms.submitted']),
  ]
  const failed = (id: string, changes: Partial<Row>) =>
    Object.assign(deliveries.find((delivery) => delivery.id === id) ?? {}, {
      attempts: 5,
      responseStatus: null,
      status: 'dead_letter',
      ...changes,
    })
  failed('webhook-2-delivery-1', { failure: 'timeout' })
  failed('webhook-2-delivery-9', { failure: 'status', responseStatus: 500 })

  const settle = () => {
    for (const delivery of deliveries) {
      if (delivery.arrives && delivery.arrives <= Date.now()) {
        const { arrives: _, ...rest } = delivery
        delete delivery.arrives
        Object.assign(delivery, rest, {
          attempts: 1,
          responseStatus: 200,
          status: 'delivered',
        })
      }
    }
  }
  const summaryOf = ({
    enabled,
    eventNames,
    id,
    name,
    url,
  }: (typeof webhooks)[number]): Webhook => {
    const own = deliveries.filter(({ webhookId }) => webhookId === id)
    return {
      address: shortAddress(url),
      deliveries: own.length,
      enabled,
      eventNames,
      id,
      latestDelivery: own[0] ?? null,
      name,
      needsSecret: false,
    }
  }
  /** Code of the first thing that is wrong, as the server tells it. */
  const problemOf = (wanted: WebhookDraft, id?: string, events = false) =>
    webhooks.some((other) => other.id !== id && other.name === wanted.name)
      ? 'NAME_TAKEN'
      : problemsOf(wanted, {
          isNew: !id,
          needsEvents: wanted.enabled || events,
        })[0]
  const refuse = (code: string) => json({ code, error: code }, 400)
  const missing = () =>
    json({ code: 'NOT_FOUND', error: 'Webhook not found' }, 404)

  return {
    answer: ({ body, method, path, url }) => {
      const parts = path.match(/^\/api\/webhooks(?:\/([^/]+))?(?:\/(.+))?$/)
      if (!parts || parts[1] === 'settings') return null
      const [, id, rest] = parts
      settle()
      if (id === 'deliveries') {
        if (rest) {
          const delivery = deliveries.find(
            (entry) => `${entry.id}/retry` === rest,
          )
          if (!delivery) return missing()
          const webhook = webhooks.find(
            (entry) => entry.id === delivery.webhookId,
          )
          if (!webhook?.enabled) return refuse('WEBHOOK_OFF')
          if (!webhook.eventNames.includes(delivery.eventName)) {
            return refuse('EVENT_NOT_CHOSEN')
          }
          Object.assign(delivery, {
            arrives: Date.now() + 5000,
            attempts: 0,
            failure: null,
            responseStatus: null,
            status: 'pending',
          })
          return json(delivery)
        }
        const status = url.searchParams.get('status') ?? ''
        const webhookId = url.searchParams.get('webhookId')
        const found = deliveries.filter(
          (delivery) =>
            (!webhookId || delivery.webhookId === webhookId) &&
            (!status || delivery.status === status),
        )
        const { items, ...page } = pageOf(found, url, 25)
        return json({ ...page, deliveries: items, total: found.length })
      }
      if (!id) {
        if (method === 'GET') {
          return json({ webhooks: webhooks.map(summaryOf) })
        }
        const wanted = { ...NEW_WEBHOOK, ...body } as WebhookDraft
        const code = problemOf(wanted)
        if (code) return refuse(code)
        const webhook = { ...wanted, id: `webhook-${server.next()}` }
        webhooks = [webhook, ...webhooks]
        return json(summaryOf(webhook))
      }
      const webhook = webhooks.find((entry) => entry.id === id)
      if (!webhook) return missing()
      if (method === 'GET') {
        const { secret: _, ...told } = webhook
        return json(told)
      }
      if (method === 'DELETE') {
        webhooks = webhooks.filter((entry) => entry !== webhook)
        deliveries = deliveries.filter((entry) => entry.webhookId !== id)
        return json({ deletedId: id, success: true })
      }
      const wanted = { ...webhook, ...body } as typeof webhook
      const code =
        Object.keys(body).join() === 'enabled' && !body.enabled
          ? undefined
          : problemOf(wanted, id, 'eventNames' in body)
      if (code) return refuse(code)
      Object.assign(webhook, wanted, { secret: '' })
      return json(summaryOf(webhook))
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
              after: 'hooks.example.com/…a1b2',
              before: 'hooks.example.com/…c3d4',
              key: 'url',
            },
            {
              after: ['forms.submitted'],
              before: EVENTS.slice(0, 1).map(({ name }) => name),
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
          changes: [{ after: true, before: false, key: 'enabled' }],
          name: '알림 메신저',
        },
      },
    ],
  }
}
