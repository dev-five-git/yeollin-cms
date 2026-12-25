import { keepPreviousData, queryOptions } from '@tanstack/react-query'

import { type RequestNumber, throwIfMade } from '@/lib/make-once'

/** What someone chooses about a webhook. */
export interface WebhookDraft {
  allowPrivateNetworks: boolean
  enabled: boolean
  eventNames: string[]
  name: string
  /** Nobody can read it again, so it is empty unless it changes. */
  secret: string
  timeoutSeconds: number
  url: string
}

export type DeliveryStatus = 'dead_letter' | 'delivered' | 'pending'

export interface Delivery {
  attempts: number
  createdAt: string
  eventName: string
  /** Why the last attempt failed, by the names of `FAILURES`. */
  failure: string | null
  id: string
  responseStatus: number | null
  status: DeliveryStatus
}

/** As the list shows it, so without the whole address. */
export interface Webhook {
  /** The host and the last letters. */
  address: string
  deliveries: number
  enabled: boolean
  eventNames: string[]
  id: string
  latestDelivery: Delivery | null
  name: string
  /** Nothing is sent until someone enters the secret again. */
  needsSecret: boolean
}

export interface DeliveryConditions {
  page: number
  pageSize: number
  status: '' | DeliveryStatus
  webhookId: string
}

export class WebhookError extends Error {
  constructor(
    readonly status: number,
    readonly code = '',
  ) {
    super(`webhooks answered ${status}`)
  }
}

async function request<T>(
  path: string,
  method = 'GET',
  body?: object,
  number?: RequestNumber,
): Promise<T> {
  const response = await fetch(`/api/webhooks${path}`, {
    body: body && JSON.stringify(body),
    headers: body && { 'Content-Type': 'application/json', ...number },
    method,
  })
  const answer = await response.json()
  if (!response.ok) {
    throwIfMade(answer)
    throw new WebhookError(response.status, answer.code)
  }
  return answer
}

/** Of the list and the history. */
export const webhookKey = ['webhooks']

/** How often to look whether a delivery has arrived. */
const WAITING_MS = 3000

const waits = (delivery?: Delivery | null) => delivery?.status === 'pending'

export const webhooksQuery = queryOptions({
  queryFn: async () => (await request<{ webhooks: Webhook[] }>('')).webhooks,
  queryKey: [...webhookKey, 'list'],
  refetchInterval: ({ state }) =>
    state.data?.some(({ latestDelivery }) => waits(latestDelivery)) &&
    WAITING_MS,
  // They are sent whenever something happens on the site.
  staleTime: 0,
})

export const deliveriesQuery = (conditions: DeliveryConditions) =>
  queryOptions({
    enabled: Boolean(conditions.webhookId),
    placeholderData: keepPreviousData,
    queryFn: () => {
      const query = new URLSearchParams({
        page: String(conditions.page),
        pageSize: String(conditions.pageSize),
        webhookId: conditions.webhookId,
      })
      if (conditions.status) query.set('status', conditions.status)
      return request<{ deliveries: Delivery[]; total: number }>(
        `/deliveries?${query}`,
      )
    },
    queryKey: [...webhookKey, 'deliveries', conditions],
    refetchInterval: ({ state }) =>
      state.data?.deliveries.some(waits) && WAITING_MS,
    staleTime: 0,
  })

/** The only answer with the whole address, which is forgotten once nobody needs it. */
export const webhookQuery = (id: string | undefined, onGone: () => void) =>
  queryOptions({
    enabled: id !== undefined,
    gcTime: 0,
    queryFn: async (): Promise<Omit<WebhookDraft, 'secret'>> => {
      try {
        const {
          allowPrivateNetworks,
          enabled,
          eventNames,
          name,
          timeoutSeconds,
          url,
        } = await request<WebhookDraft>(`/${id}`)
        return {
          allowPrivateNetworks,
          enabled,
          eventNames,
          name,
          timeoutSeconds,
          url,
        }
      } catch (cause) {
        if (cause instanceof WebhookError && cause.status === 404) onGone()
        throw cause
      }
    },
    queryKey: ['webhook-address', id],
    retry: false,
    staleTime: Infinity,
  })

export const createWebhook = (draft: WebhookDraft, number: RequestNumber) =>
  request<Webhook>('', 'POST', draft, number)

/** Whatever is left out stays as it is on the server. */
export const changeWebhook = (id: string, changes: Partial<WebhookDraft>) =>
  request<Webhook>(`/${id}`, 'PATCH', changes)

export const deleteWebhook = (id: string) =>
  request<unknown>(`/${id}`, 'DELETE')

export const sendAgain = (delivery: string) =>
  request<Delivery>(`/deliveries/${delivery}/retry`, 'POST')
