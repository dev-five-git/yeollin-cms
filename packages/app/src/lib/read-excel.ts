/** A cell with what is in it, and whether Excel keeps it as a number. */
export interface ExcelCell {
  isNumber: boolean
  text: string
}

/** The file is no `.xlsx` file, or is damaged. */
export class ExcelFileError extends Error {}

const END = 0x06054b50
const ENTRY = 0x02014b50
/** Without a comment, and with the longest one. */
const END_LENGTHS = [22, 22 + 0xffff]
/** Kept as it is, and compressed. */
const [STORED, DEFLATED] = [0, 8]

/** What is in a ZIP archive, by name. Each file is only unpacked when someone asks. */
function filesIn(buffer: ArrayBuffer) {
  const view = new DataView(buffer)
  let end = buffer.byteLength - END_LENGTHS[0]
  const last = Math.max(0, buffer.byteLength - END_LENGTHS[1])
  while (end >= last && view.getUint32(end, true) !== END) end -= 1
  if (end < last) throw new ExcelFileError('This is no archive.')

  const files = new Map<string, () => Promise<string>>()
  let at = view.getUint32(end + 16, true)
  for (let left = view.getUint16(end + 10, true); left > 0; left -= 1) {
    if (view.getUint32(at, true) !== ENTRY) {
      throw new ExcelFileError('The archive is damaged.')
    }
    const method = view.getUint16(at + 10, true)
    const size = view.getUint32(at + 20, true)
    const [name, extra, comment] = [28, 30, 32].map((place) =>
      view.getUint16(at + place, true),
    )
    const start = view.getUint32(at + 42, true)
    files.set(
      new TextDecoder().decode(new Uint8Array(buffer, at + 46, name)),
      () => {
        // The name and the extras may be of another length there.
        const from =
          start +
          30 +
          view.getUint16(start + 26, true) +
          view.getUint16(start + 28, true)
        const packed = new Blob([new Uint8Array(buffer, from, size)])
        if (method === STORED) return packed.text()
        if (method !== DEFLATED) {
          throw new ExcelFileError('The archive is packed in another way.')
        }
        return new Response(
          packed.stream().pipeThrough(new DecompressionStream('deflate-raw')),
        ).text()
      },
    )
    at += 46 + name + extra + comment
  }
  return files
}

const parse = (text: string) =>
  new DOMParser().parseFromString(text, 'application/xml')

/** The text of a cell, without how to pronounce it. */
const textIn = (element: Element) =>
  [...element.getElementsByTagNameNS('*', 't')]
    .filter(({ parentElement }) => parentElement?.localName !== 'rPh')
    .map(({ textContent }) => textContent)
    .join('')

/** Such as 2 for `C7`. */
const columnOf = (place: string) =>
  [...place.replace(/\d+$/, '')].reduce(
    (sum, letter) => sum * 26 + letter.charCodeAt(0) - 64,
    0,
  ) - 1

/**
 * The rows of the first sheet by their number in Excel, without empty ones. There is
 * no need for a library, as browsers can unpack and read all of it.
 */
export async function readExcel(file: Blob): Promise<Map<number, ExcelCell[]>> {
  try {
    const files = filesIn(await file.arrayBuffer())
    const read = async (name: string) => {
      const text = await files.get(name)?.()
      return text === undefined ? undefined : parse(text)
    }
    const workbook = await read('xl/workbook.xml')
    const first = workbook?.getElementsByTagNameNS('*', 'sheet')[0]
    const id = [...(first?.attributes ?? [])].find(
      ({ localName, prefix }) => prefix && localName === 'id',
    )?.value
    const links = await read('xl/_rels/workbook.xml.rels')
    const target = [
      ...(links?.getElementsByTagNameNS('*', 'Relationship') ?? []),
    ]
      .find((link) => link.getAttribute('Id') === id)
      ?.getAttribute('Target')
    const sheet =
      target &&
      (await read(target.startsWith('/') ? target.slice(1) : `xl/${target}`))
    if (!sheet) throw new ExcelFileError('There is no sheet.')

    const strings = [
      ...((await read('xl/sharedStrings.xml'))?.getElementsByTagNameNS(
        '*',
        'si',
      ) ?? []),
    ].map(textIn)
    const rows = new Map<number, ExcelCell[]>()
    let line = 0
    for (const row of sheet.getElementsByTagNameNS('*', 'row')) {
      line = Number(row.getAttribute('r')) || line + 1
      const cells: ExcelCell[] = []
      for (const cell of row.getElementsByTagNameNS('*', 'c')) {
        const place = cell.getAttribute('r')
        const type = cell.getAttribute('t') ?? 'n'
        const value =
          cell.getElementsByTagNameNS('*', 'v')[0]?.textContent ?? ''
        const text =
          type === 's'
            ? strings[Number(value)]
            : type === 'inlineStr'
              ? textIn(cell)
              : value
        cells[place ? columnOf(place) : cells.length] = {
          isNumber: type === 'n' && text !== '',
          text: (text ?? '').trim(),
        }
      }
      // Excel leaves out empty cells in between.
      const whole = Array.from(
        cells,
        (cell) => cell ?? { isNumber: false, text: '' },
      )
      if (whole.some(({ text }) => text)) rows.set(line, whole)
    }
    return rows
  } catch (cause) {
    throw cause instanceof ExcelFileError
      ? cause
      : new ExcelFileError('The file cannot be read.', { cause })
  }
}
