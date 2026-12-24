import type { Locale } from '@/lib/locale'
import type { WebhookEvent } from '@/lib/plugin-parts'
import { parts } from '@/plugin-parts/activity'

/** Everything that the plugins of the build tell webhooks, in their order. */
export const EVENTS: WebhookEvent[] = Object.values(parts).flatMap(
  ({ webhookEvents = [] }) => webhookEvents,
)

/** Short name of an event, if a plugin of the build has it. */
export const eventName = (event: string, locale: Locale) =>
  EVENTS.find(({ name }) => name === event)?.short[locale]

/** Those that are chosen, in the order in which they can be chosen. */
export const chosenOf = (names: string[]) =>
  EVENTS.filter(({ name }) => names.includes(name))
