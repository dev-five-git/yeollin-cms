import { downloadExcel } from '@/lib/excel'
import { ExcelFileError, readExcel } from '@/lib/read-excel'

import type { ImportField, ImportRow, Usernames } from './api'
import { importText } from './import-text'

/** Why nobody can look at the rows of a file. */
export type Refusal = 'empty' | 'many' | 'other' | 'type'

export class RefusedFile extends Error {
  constructor(readonly reason: Refusal) {
    super(`the file is refused: ${reason}`)
  }
}

const fieldsOf = (usernames: Usernames): ImportField[] => [
  ...(usernames === 'chosen' ? (['username'] as const) : []),
  'name',
  'email',
  'phone',
]

export const saveTemplate = (
  usernames: Usernames,
  locale: 'en' | 'ko',
  mostRows: number,
): Promise<void> => {
  const { fields, template } = importText(locale)
  return downloadExcel(
    template.name,
    fieldsOf(usernames).map((field) => fields[field]),
    [],
    undefined,
    mostRows,
  )
}

/** Excel drops the zero that a phone number begins with if it takes it for a number. */
const phoneOf = ({ isNumber, text }: { isNumber: boolean; text: string }) =>
  isNumber && !/^(0|82\d{9})/.test(text) ? `0${text}` : text

/**
 * The people in a file that follows the template, in either language. `numbers` are the
 * lines with a username that Excel took for a number, which may have begun with a zero.
 */
export async function readPeople(
  file: File,
  usernames: Usernames,
  mostRows: number,
): Promise<{ numbers: number[]; people: ImportRow[] }> {
  if (!/\.xlsx$/i.test(file.name)) throw new RefusedFile('type')
  const rows = await readExcel(file).catch((cause: unknown) => {
    throw cause instanceof ExcelFileError ? new RefusedFile('type') : cause
  })
  const fields = fieldsOf(usernames)
  const [[headLine, head] = [0, []], ...others] = [...rows]
  const follows = (['ko', 'en'] as const).some((locale) => {
    const names = importText(locale).fields
    return fields.every((field, index) => head[index]?.text === names[field])
  })
  if (!follows || headLine === 0) {
    throw new RefusedFile(rows.size === 0 ? 'empty' : 'other')
  }
  const people = others.flatMap(([line, cells]): ImportRow[] => {
    const entered = fields.flatMap((field, index) => {
      const cell = cells[index]
      if (!cell?.text) return []
      return [[field, field === 'phone' ? phoneOf(cell) : cell.text]]
    })
    // Something may stand beside the template, such as notes.
    return entered.length > 0 ? [{ ...Object.fromEntries(entered), line }] : []
  })
  if (people.length === 0) throw new RefusedFile('empty')
  if (people.length > mostRows) throw new RefusedFile('many')
  const place = fields.indexOf('username')
  const numbers = others
    .filter(([, cells]) => cells[place]?.isNumber)
    .map(([line]) => line)
  return { numbers, people }
}
