const UNITS = ['KB', 'MB', 'GB', 'TB']

export function fileSize(bytes: number) {
  let size = Math.max(1, bytes / 1024)
  let unit = 0
  while (size >= 1024 && unit < UNITS.length - 1) {
    size /= 1024
    unit += 1
  }
  return `${unit ? size.toFixed(1) : Math.round(size)}${UNITS[unit]}`
}
