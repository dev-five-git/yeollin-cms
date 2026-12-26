/** How far the server is with going back to a backup. */
export interface RestoreProgress {
  /** From 0 to 99. */
  percent: number
  step: 'checking' | 'database' | 'files' | 'starting'
}

let watching = false

/** While a page shows how far a restore is, it stays, although nothing else works. */
export const watchRestore = (on: boolean) => {
  watching = on
}
export const watchesRestore = () => watching
