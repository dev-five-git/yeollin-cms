/**
 * For forms that take a password, a key, a code, or a name. Until the scripts are there, the browser
 * would send them itself, with everything in the address, which stays in the history and in
 * the logs of a proxy. A form that is not in a dialog goes nowhere with this method. One that
 * is in the page from the beginning needs `useEarlyForm` as well.
 */
export const secretForm = { method: 'dialog' } as const
