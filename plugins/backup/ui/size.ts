const KB = 1024
const MB = 1024 * KB
const GB = 1024 * MB

/** Such as 482MB or 1.1GB. */
export function sizeOf(bytes: number) {
  if (bytes >= GB) return `${(bytes / GB).toFixed(1)}GB`
  if (bytes >= MB) return `${Math.round(bytes / MB)}MB`
  return `${Math.max(1, Math.round(bytes / KB))}KB`
}

/** Both in the same unit, and never as if there were enough. */
export function roomOf({ free, needed }: { free: number; needed: number }) {
  const [unit, name, digits] =
    needed >= GB ? [GB, 'GB', 10] : ([MB, 'MB', 1] as const)
  const amount = (value: number) =>
    `${(value / digits).toFixed(digits === 10 ? 1 : 0)}${name}`
  return {
    free: amount(Math.floor((free / unit) * digits)),
    needed: amount(Math.ceil((needed / unit) * digits)),
  }
}

/** Less than this does not help anyone. */
export const isHardlyAny = (bytes: number) => bytes < MB
