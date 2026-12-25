/** Whether it looks like an address for emails. The server checks it as well. */
export const isEmail = (text: string) =>
  /^[^\s@]+@[^\s@.]+(\.[^\s@.]+)+$/.test(text.trim())
