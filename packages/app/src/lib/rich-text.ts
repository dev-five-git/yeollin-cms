/** Formatted text as the content API answers it. */
export interface RichText {
  html: string
}

export const isRichText = (value: unknown): value is RichText =>
  typeof value === 'object' &&
  value !== null &&
  Object.keys(value).length === 1 &&
  'html' in value &&
  typeof value.html === 'string'

const BLOCKS = 'p,h2,h3,li,blockquote,tr'

/** The text with its line breaks, without its format. */
export function plainText({ html }: RichText) {
  const { body } = new DOMParser().parseFromString(html, 'text/html')
  for (const line of body.querySelectorAll('br')) line.replaceWith('\n')
  for (const block of body.querySelectorAll(BLOCKS)) block.append('\n\n')
  return (body.textContent ?? '').trimEnd()
}
