import { FileIcon } from '@phosphor-icons/react/dist/ssr/File'
import { FileDocIcon } from '@phosphor-icons/react/dist/ssr/FileDoc'
import { FilePdfIcon } from '@phosphor-icons/react/dist/ssr/FilePdf'
import { FilePptIcon } from '@phosphor-icons/react/dist/ssr/FilePpt'
import { FileXlsIcon } from '@phosphor-icons/react/dist/ssr/FileXls'
import { ImageIcon } from '@phosphor-icons/react/dist/ssr/Image'

const ICONS: Record<string, typeof FileIcon> = {
  DOCX: FileDocIcon,
  GIF: ImageIcon,
  HWP: FileIcon,
  JPG: ImageIcon,
  PDF: FilePdfIcon,
  PNG: ImageIcon,
  PPTX: FilePptIcon,
  WEBP: ImageIcon,
  XLSX: FileXlsIcon,
}

/** Stands for a file that has no picture. */
export function FormatIcon({ format }: { format: string }) {
  const Icon = ICONS[format] ?? FileIcon
  return <Icon aria-hidden="true" size={32} />
}
