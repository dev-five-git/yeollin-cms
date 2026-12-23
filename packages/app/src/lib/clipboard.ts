import { showToast } from './toast'

/** Copy and say so. Browsers refuse this on plain http, except on localhost. */
export async function copyText(value: string, copied: string, failed: string) {
  try {
    await navigator.clipboard.writeText(value)
    showToast(copied)
  } catch {
    showToast(failed, 'error')
  }
}
