/** Counted in letters, as the server does. */
export const LEAST_PASSWORD = 10

/** Rows of the keyboard that people type from one end to the other. */
const KEYS = '1234567890qwertyuiopasdfghjklzxcvbnm'

export type PasswordProblem = 'obvious' | 'ofAccount' | 'short'

/** The same few letters again and again, or one after the other. */
function isObvious(letters: string[]) {
  const repeats = [1, 2, 3, 4].some((length) =>
    letters.slice(length).every((letter, index) => letter === letters[index]),
  )
  const runs = (step: number) =>
    letters.slice(1).every((letter, index) => {
      const before = letters[index]
      const digits = /^\d\d$/.test(before + letter)
      const way = (letter.codePointAt(0) ?? 0) - (before.codePointAt(0) ?? 0)
      // Zero comes after nine.
      return way === step || (digits && way === -9 * step)
    })
  return (
    repeats ||
    runs(1) ||
    runs(-1) ||
    KEYS.includes(letters.join('')) ||
    KEYS.includes(letters.toReversed().join(''))
  )
}

/**
 * Why the server would refuse a password of the account with that username and
 * email. It has the same rule in `plugins/auth/src/password_rule.rs`.
 */
export function passwordProblem(
  password: string,
  { email = '', username = '' }: { email?: string; username?: string },
): PasswordProblem | undefined {
  if ([...password].length < LEAST_PASSWORD) return 'short'
  const plain = password.toLowerCase()
  const address = email.trim().toLowerCase()
  const own = [username.trim().toLowerCase(), address, address.split('@')[0]]
  if (own.includes(plain)) return 'ofAccount'
  return isObvious([...plain]) ? 'obvious' : undefined
}
