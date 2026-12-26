/**
 * For forms that take a password, a key, or a code. Until the scripts are there, the browser
 * would send them itself, with everything in the address, which stays in the history and in
 * the logs of a proxy. A form that is not in a dialog goes nowhere with this method.
 */
export const secretForm = { method: 'dialog' } as const
