const ENCODED = /(?:%[\da-f]{2})+/gi

/** What reads as it is. Everything else would mean something without its encoding. */
const PLAIN = /[\w.~-]|[^\p{ASCII}\s]/u

/** An address with the letters that people read, such as /공지, as the server keeps it. */
export const readable = (address: string) =>
  address.replace(ENCODED, (encoded) => {
    try {
      return Array.from(decodeURIComponent(encoded), (letter) =>
        PLAIN.test(letter) ? letter : encodeURIComponent(letter),
      ).join('')
    } catch {
      return encoded
    }
  })
