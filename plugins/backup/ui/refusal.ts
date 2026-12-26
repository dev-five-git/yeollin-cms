import { ContentRequestError } from '@/lib/content'

import type { BackupText } from './backup-text'

/** Why the server has not begun with something, if people can do something about it. The page may
 * not know yet that the folder cannot be used anymore. */
export function refusalOf(cause: unknown, text: BackupText) {
  if (!(cause instanceof ContentRequestError)) return undefined
  if (cause.body.code === 'BUSY') return text.busy
  if (cause.body.code === 'FOLDER_REFUSED') return text.folder.refused.off
  return undefined
}
