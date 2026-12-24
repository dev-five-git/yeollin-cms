export type FileKind = 'document' | 'image'

/** Files that the server takes, by the extension people know them by. */
const FORMATS: Record<FileKind, string[]> = {
  document: ['PDF', 'HWP', 'HWPX', 'DOCX', 'XLSX', 'PPTX'],
  image: ['JPG', 'PNG', 'GIF', 'WEBP'],
}

export const formatNames = (kind: FileKind) => FORMATS[kind].join('·')

/** Refused formats of Office, and what to save them as instead. */
export const OLD_FORMATS: Record<string, string> = {
  DOC: 'DOCX',
  PPT: 'PPTX',
  XLS: 'XLSX',
}

/**
 * For the file dialog. The old formats can be chosen, to hear what to do: a
 * dialog that grays them out gives no reason.
 */
export const ACCEPTED = [
  ...FORMATS.image,
  'JPEG',
  ...FORMATS.document,
  ...Object.keys(OLD_FORMATS),
]
  .map((name) => `.${name.toLowerCase()}`)
  .join(',')

/** The format that the name of a file promises. */
export function formatOfFile({ name }: Pick<File, 'name'>) {
  const extension = name.split('.').at(-1)?.toUpperCase() ?? ''
  return extension === 'JPEG' ? 'JPG' : extension
}

/** Images or documents, or nothing if the format is refused. */
export const kindOfFormat = (format: string) =>
  (['image', 'document'] as const).find((kind) =>
    FORMATS[kind].includes(format),
  )
