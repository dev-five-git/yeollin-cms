import { saveFile } from './save-file'

/**
 * Save rows as an Excel file, unless someone stopped it in the meantime. Numbers
 * stay numbers, so they can be summed. For people to fill in, `blanks` is the number of
 * empty rows in which Excel keeps what they type as it is, such as 0012.
 */
export async function downloadExcel(
  name: string,
  header: string[],
  rows: (number | string)[][],
  signal?: AbortSignal,
  blanks = 0,
) {
  // Few people download, so the writer is not part of the page.
  const { default: writeExcelFile } =
    await import('write-excel-file/universal-single-thread')
  const blob = await writeExcelFile(
    [
      header.map((value) => ({ fontWeight: 'bold' as const, value })),
      ...rows.map((row) => row.map((value) => ({ value }))),
      ...Array.from({ length: blanks }, () =>
        header.map(() => ({ format: '@', type: String })),
      ),
    ],
    { columns: header.map(() => ({ width: 18 })), stickyRowsCount: 1 },
  ).toBlob()

  signal?.throwIfAborted()
  saveFile(blob, `${name}.xlsx`)
}
