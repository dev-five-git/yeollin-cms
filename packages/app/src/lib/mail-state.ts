import { queryOptions } from '@tanstack/react-query'

/**
 * Whether mails can go out. Null if no plugin of the application sends any, so that
 * screens leave out what only mails are for.
 */
export type MailState = 'needsPassword' | 'notSetUp' | 'ready' | null

export const mailStateQuery = queryOptions({
  queryFn: async (): Promise<MailState> => {
    const response = await fetch('/api/mail-state')
    if (!response.ok) {
      throw new Error(`mail-state answered ${response.status}`)
    }
    const { state } = (await response.json()) as { state: MailState }
    return state
  },
  queryKey: ['mail-state'],
  // Someone may have connected a server in the meantime.
  staleTime: 0,
})
