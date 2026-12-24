/** The first 96 bits of an IPv4 address that is written as an IPv6 one. */
const MAPPED = '0'.repeat(80) + '1'.repeat(16)

const binary = (value: number, digits: number) =>
  value.toString(2).padStart(digits, '0')

function bitsOf(address: string): string | null {
  if (!address.includes(':')) {
    const parts = address.split('.')
    return parts.length === 4 &&
      parts.every(
        (part) => /^(0|[1-9]\d{0,2})$/.test(part) && Number(part) < 256,
      )
      ? parts.map((part) => binary(Number(part), 8)).join('')
      : null
  }
  const url = `http://[${address}]`
  if (!/^[\da-f.:]+$/i.test(address) || !URL.canParse(url)) return null
  // The browser writes every address in one way.
  const [head, tail] = new URL(url).hostname
    .slice(1, -1)
    .split('::')
    .map((half) => (half ? half.split(':') : []))
  const groups = tail
    ? [
        ...head,
        ...Array<string>(8 - head.length - tail.length).fill('0'),
        ...tail,
      ]
    : head
  const bits = groups
    .map((group) => binary(Number.parseInt(group, 16), 16))
    .join('')
  return bits.startsWith(MAPPED) ? bits.slice(MAPPED.length) : bits
}

/**
 * The bits that every address of a range starts with, so equal ranges are equal
 * however they are written. Null for a text that is no address and no range such
 * as `203.0.113.0/24`. The server reads them the same way.
 */
export function rangeKey(range: string): string | null {
  const [address, prefix, ...rest] = range.split('/')
  const bits = bitsOf(address)
  if (!bits || rest.length > 0) return null
  if (prefix === undefined) return `${bits.length}:${bits}`
  if (!/^\d+$/.test(prefix) || Number(prefix) > bits.length) return null
  return `${bits.length}:${bits.slice(0, Number(prefix))}`
}
