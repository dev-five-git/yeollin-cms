/**
 * When this browser was last used and when its session was last renewed.
 *
 * Kept in localStorage so every tab agrees: working in one keeps the others
 * signed in, and a page opened after a long break knows about the break.
 */
const KEYS = {
  renewed: 'yeollin-session-renewed',
  used: 'yeollin-last-used',
} as const

const memory = new Map<string, string>()

function stamp(key: string) {
  const now = String(Date.now())
  memory.set(key, now)
  try {
    localStorage.setItem(key, now)
  } catch {
    // Storage is blocked, so this tab only knows about itself.
  }
}

function readStamp(key: string): number {
  try {
    return Number(localStorage.getItem(key) ?? memory.get(key) ?? 0)
  } catch {
    return Number(memory.get(key) ?? 0)
  }
}

export const markUsed = () => stamp(KEYS.used)
export const markRenewed = () => stamp(KEYS.renewed)
export const lastUsed = () => readStamp(KEYS.used)
export const lastRenewed = () => readStamp(KEYS.renewed)
