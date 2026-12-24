/**
 * The setup of two-step verification that this browser started while signing in.
 *
 * A phone may drop the page while its owner puts the key in the app. Signing in
 * again then has to show the same key. What is kept here gives nobody the key
 * without the password.
 */
const KEY = 'yeollin-otp-setup'
const KEPT_MS = 10 * 60_000

interface Setup {
  enrollment: string
  startedAt: number
  username: string
}

/** The server takes both for one account. */
const normal = (username: string) => username.trim().toLowerCase()

export function keepSetup(username: string, enrollment: string) {
  const setup: Setup = {
    enrollment,
    startedAt: Date.now(),
    username: normal(username),
  }
  try {
    localStorage.setItem(KEY, JSON.stringify(setup))
  } catch {
    // Storage is blocked, so signing in again shows another key.
  }
}

export function keptSetup(username: string): string | undefined {
  try {
    const setup = JSON.parse(
      localStorage.getItem(KEY) ?? 'null',
    ) as Setup | null
    return setup?.username === normal(username) &&
      Date.now() - setup.startedAt < KEPT_MS
      ? setup.enrollment
      : undefined
  } catch {
    return undefined
  }
}

export function forgetSetup() {
  try {
    localStorage.removeItem(KEY)
  } catch {
    // Nothing was kept.
  }
}
