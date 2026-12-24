import { saveFile } from './save-file'

/**
 * Save rows as an Excel file, unless someone stopped it in the meantime. Numbers
 * stay numbers, so they can be summed.
 */
export async function downloadExcel(
  name: string,
  header: string[],
  rows: (number | string)[][],
  signal?: AbortSignal,
) {
  // Few people download, so the writer is not part of the page.
  const { default: writeExcelFile } =
    await import('write-excel-file/universal-single-thread')
  const blob = await writeExcelFile(
    [
      header.map((value) => ({ fontWeight: 'bold' as const, value })),
      ...rows.map((row) => row.map((value) => ({ value }))),
    ],
    { columns: header.map(() => ({ width: 18 })), stickyRowsCount: 1 },
  ).toBlob()

  signal?.throwIfAborted()
  saveFile(blob, `${name}.xlsx`)
}
