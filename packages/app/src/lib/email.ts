/** Whether it looks like an address for emails. The server checks it as well. */
export const isEmail = (text: string) =>
  /^[^\s@]+@[^\s@.]+(\.[^\s@.]+)+$/.test(text.trim())

/** The addresses that someone has written, each of them once. */
export const addressesIn = (notify: string) => {
  // People also paste them with commas in between.
  const written = notify.split(/[\n,;]/).map((address) => address.trim())
  return written.filter(
    (address, at) =>
      address &&
      written.findIndex(
        (other) => other.toLowerCase() === address.toLowerCase(),
      ) === at,
  )
}
