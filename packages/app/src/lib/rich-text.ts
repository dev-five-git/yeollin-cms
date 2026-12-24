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

/** Every block of the editor, with what stands between the parts inside of it. */
const BLOCKS: Record<string, string> = {
  BLOCKQUOTE: '\n\n',
  BODY: '\n\n',
  H1: '',
  H2: '',
  H3: '',
  LI: '\n',
  OL: '\n',
  P: '',
  TABLE: '\n',
  TBODY: '\n',
  TD: '\n',
  TH: '\n',
  THEAD: '\n',
  TR: '\t',
  UL: '\n',
}

function textOf(node: Node): string {
  if (node.nodeName === 'BR') return '\n'
  if (!node.hasChildNodes()) return node.textContent ?? ''
  const parts: string[] = []
  let inLine = false
  for (const child of node.childNodes) {
    const block = child.nodeName in BLOCKS
    if (inLine && !block) parts[parts.length - 1] += textOf(child)
    else parts.push(textOf(child))
    inLine = !block
  }
  const between = BLOCKS[node.nodeName] ?? ''
  // An empty cell keeps its place in the row.
  return between.includes('\n')
    ? parts.filter((part) => part.trim()).join(between)
    : parts.join(between)
}

/** The text with its line breaks, without its format. */
export const plainText = ({ html }: RichText) =>
  textOf(new DOMParser().parseFromString(html, 'text/html').body)
