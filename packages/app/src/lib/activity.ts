/**
 * What the tabs of this browser know about their shared session.
 *
 * Kept in localStorage so every tab agrees: working in one keeps the others
 * signed in, signing out in one ends them all, and a page opened after a long
 * break knows about the break.
 */
const KEYS = {
  ended: 'yeollin-session-ended',
  renewed: 'yeollin-session-renewed',
  used: 'yeollin-last-used',
} as const

/** Why a session ended: the person left, or it ran out or was revoked. */
export type Ending = 'expired' | 'signedOut'

const memory = new Map<string, string>()

function write(key: string, value: string) {
  memory.set(key, value)
  try {
    localStorage.setItem(key, value)
  } catch {
    // Storage is blocked, so this tab only knows about itself.
  }
}

function read(key: string): string {
  try {
    return localStorage.getItem(key) ?? memory.get(key) ?? ''
  } catch {
    return memory.get(key) ?? ''
  }
}

export const markUsed = () => write(KEYS.used, String(Date.now()))
export const markRenewed = () => write(KEYS.renewed, String(Date.now()))
export const lastUsed = () => Number(read(KEYS.used))
export const lastRenewed = () => Number(read(KEYS.renewed))

export const markEnded = (ending: Ending) =>
  write(KEYS.ended, `${Date.now()} ${ending}`)

/** How the session ended, if any tab ended it after the given moment. */
export function endedSince(moment: number): Ending | null {
  const [at, ending] = read(KEYS.ended).split(' ')
  return Number(at) > moment ? (ending as Ending) : null
}
