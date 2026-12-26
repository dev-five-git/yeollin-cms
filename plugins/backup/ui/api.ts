import { queryOptions } from '@tanstack/react-query'

import { requestTo } from '@/components/entry/request'
import type { Locale } from '@/lib/locale'

type Words = Record<Locale, string>

export interface BackupSettings {
  /** Every night at four. */
  automatic: boolean
  /** How many automatic ones stay. */
  keep: number
}

/** Without a larger choice, as nothing stays for more than 30 days. */
export const COUNTS = [7, 14, 30]

/** A disk that is too small. In bytes. */
export interface RoomNeeded {
  /** Another one that only has the backups, or the one that the site works on. */
  disk: 'backups' | 'site'
  free: number
  /** By deleting all but the latest. Nothing if there is only one, or if that is no use. */
  frees: number | null
  needed: number
}

export interface Backup {
  /** Nothing if it waits for a newer one that works. */
  goesOn: string | null
  id: string
  isDamaged: boolean
  kind: 'automatic' | 'beforeRestore' | 'manual'
  madeAt: string
  size: number
}

/** What someone should know after a restore. */
export interface Aftermath {
  /** What to do about it. */
  advice: Words[]
  /** The same if someone deletes the backup. */
  adviceOnDeleting: Words[]
  /** Of what was there before, if there is one. */
  backup: null | string
  /** Records from after the backup that are not in the site. */
  lost: Words[]
  /** Whether what was there before has a backup, has a damaged one, still waits for one, or
   * cannot be read. */
  state: 'damaged' | 'gone' | 'kept' | 'waits'
  /** The day on which that backup goes, or the last one of what waits. */
  until: null | string
}

export interface BackupState {
  aftermaths: Aftermath[]
  backups: Backup[]
  /** Whether the server can start again by itself. */
  canRestore: boolean
  /** Automatic ones since the last that worked. */
  failed: {
    count: number
    reason:
      'folderMissing' | 'folderOfAnother' | 'folderRefused' | 'noRoom' | 'other'
    /** Nothing if there is enough by now. */
    room: null | RoomNeeded
  } | null
  /** Why the site still has what it had. */
  failedRestore: 'reading' | 'starting' | null
  folder: {
    /** Whether it is on another disk than the site. */
    isApart: boolean
    /** Whether the backups in it are known, also if nobody can write to it anymore. */
    isReadable: boolean
    path: string
    state: 'missing' | 'ofAnother' | 'ready' | 'refused'
  }
  lastSuccessAt: null | string
  settings: BackupSettings
  work: 'making' | 'restoring' | null
}

/** What going back to a backup means. */
export interface RestoreOutlook {
  /** What to do about `comesBack` if that server is gone. */
  advice: Words[]
  /** What may, as another server has made the backup and only that one knows what is gone. */
  comesBack: Words[]
  /** What is as it was then, and what to do about it. */
  goesBack: Words[]
  missingPlugins: { personalData: boolean; title: Words }[]
  /** The secrets in it cannot be read here. */
  otherKey: boolean
  room: null | RoomNeeded
  /** It `waits` as long as it would delete what was there before the last restore. */
  state: 'checking' | 'damaged' | 'newer' | 'noRoom' | 'ready' | 'waits'
  /** What does not come back. */
  staysErased: Words[]
  /** What stops working with another key. */
  withoutKey: Words[]
}

/** Why everyone's data leaves the server. The server knows the same ones. */
export type DownloadReason = 'keep' | 'move' | 'other'

export const request = requestTo('/api/backup')

const WHILE_WORKING = 2000

export const backupsQuery = queryOptions({
  queryFn: () => request<BackupState>(''),
  queryKey: ['backup'],
  // The server goes on with it by itself.
  refetchInterval: ({ state }) => (state.data?.work ? WHILE_WORKING : false),
  staleTime: 0,
})

/** What becomes free without it. */
export const roomQuery = (id: string) =>
  queryOptions({
    queryFn: () => request<{ frees: number }>(`/${id}/room`),
    queryKey: ['backup', 'room', id],
    staleTime: 0,
  })

/** The server reads everything, and answers now and then that it is not done. */
export async function check(
  id: string,
  signal: AbortSignal,
): Promise<RestoreOutlook> {
  for (;;) {
    const outlook = await request<RestoreOutlook>(
      `/restores/${id}/check`,
      'POST',
    )
    signal.throwIfAborted()
    if (outlook.state !== 'checking') return outlook
  }
}
