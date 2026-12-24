import type { WebhookDraft } from './api'
import type { WebhooksText } from './webhooks-text'

export type Problem = keyof WebhooksText['errors']

/** Where the problem shows. */
export const FIELDS: Record<Problem, string> = {
  ADDRESS_HAS_EXTRAS: 'webhook-address',
  ADDRESS_INVALID: 'webhook-address',
  EVENTS_REQUIRED: 'webhook-events',
  NAME_INVALID: 'webhook-name',
  NAME_TAKEN: 'webhook-name',
  PRIVATE_ADDRESS: 'webhook-address',
  SECRET_INVALID: 'webhook-secret',
  TIMEOUT_INVALID: 'webhook-timeout',
}

export const NEW_WEBHOOK: WebhookDraft = {
  allowPrivateNetworks: false,
  enabled: true,
  eventNames: [],
  name: '',
  secret: '',
  timeoutSeconds: 10,
  url: '',
}

const SECRET_CHARACTERS = 32

/** Everything that is wrong at once. The server checks it all again. */
export function problemsOf(
  draft: WebhookDraft,
  {
    events = draft.eventNames,
    isNew = false,
    needsEvents = draft.enabled,
  }: {
    /** Those that count, if some are of plugins that are left out. */
    events?: string[]
    isNew?: boolean
    /** One that is off can keep having none. */
    needsEvents?: boolean
  } = {},
): Problem[] {
  const address = parsed(draft.url)
  const { length } = draft.secret
  const { timeoutSeconds: seconds } = draft
  return [
    !draft.name.trim() && 'NAME_INVALID',
    !address && 'ADDRESS_INVALID',
    address &&
      (address.username || address.password || address.hash) &&
      'ADDRESS_HAS_EXTRAS',
    address &&
      !draft.allowPrivateNetworks &&
      isPrivate(address.hostname) &&
      'PRIVATE_ADDRESS',
    (isNew || length > 0) && length < SECRET_CHARACTERS && 'SECRET_INVALID',
    needsEvents && events.length === 0 && 'EVENTS_REQUIRED',
    !(Number.isInteger(seconds) && seconds >= 1 && seconds <= 30) &&
      'TIMEOUT_INVALID',
  ].filter((problem): problem is Problem => Boolean(problem))
}

function parsed(address: string) {
  try {
    const url = new URL(address.trim())
    return /^https?:$/.test(url.protocol) ? url : null
  } catch {
    return null
  }
}

/** Whether the address itself names the network of the server. */
const isPrivate = (host: string) =>
  /^(.+\.)?localhost$|^(0|10|127)\.|^192\.168\.|^169\.254\.|^172\.(1[6-9]|2\d|3[01])\.|^\[(::1?\]|f[cde])/.test(
    host,
  )

/** Letters that nobody can guess, 32 of them. */
export function newSecret() {
  const bytes = crypto.getRandomValues(new Uint8Array(24))
  return btoa(String.fromCodePoint(...bytes))
    .replaceAll('+', '-')
    .replaceAll('/', '_')
}

/** Only what is different, so nothing else goes back to how it was. */
export function changesOf(
  before: Omit<WebhookDraft, 'secret'>,
  after: WebhookDraft,
): Partial<WebhookDraft> {
  const { secret, ...rest } = after
  const changed = Object.entries(rest).filter(
    ([key, value]) =>
      JSON.stringify(value) !==
      JSON.stringify(before[key as keyof typeof before]),
  )
  return { ...Object.fromEntries(changed), ...(secret && { secret }) }
}
