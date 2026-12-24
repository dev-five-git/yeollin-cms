const MOST_BYTES = 2 * 1024 * 1024
const LEAST_HEIGHT = 80
const SIGNATURE = '\x89PNG\r\n\x1a\n\0\0\0\rIHDR'

export type LogoMistake = 'content' | 'format' | 'height' | 'size'

/** Width and height, which every PNG image starts with. */
export async function pngSize(file: Blob) {
  const head = await file.slice(0, 24).arrayBuffer()
  if (head.byteLength < 24) return null
  if (String.fromCharCode(...new Uint8Array(head, 0, 16)) !== SIGNATURE) {
    return null
  }
  const view = new DataView(head)
  const [width, height] = [view.getUint32(16), view.getUint32(20)]
  return width && height ? { height, width } : null
}

/** What is wrong with a file, by the rules of the server. */
export async function mistakeOf(file: File): Promise<LogoMistake | undefined> {
  const size = await pngSize(file)
  // Another format does not become a PNG by its name.
  if (!size) return /\.png$/i.test(file.name) ? 'content' : 'format'
  if (file.size > MOST_BYTES) return 'size'
  if (size.height < LEAST_HEIGHT) return 'height'
}
