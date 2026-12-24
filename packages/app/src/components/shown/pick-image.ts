interface Described {
  alt: string
}

/**
 * Puts an image into a field. What someone has written about the one before stays, and
 * `onReplaced` says to look at it again.
 */
export function pickImage<Written extends Described>(
  name: keyof Written,
  [image, alt]: [string | null, string],
  {
    onReplaced,
    saved,
    write,
    written,
  }: {
    onReplaced: (replaced: boolean) => void
    saved?: Written
    write: (next: Partial<Written>) => void
    written: Written
  },
) {
  const about = written.alt.trim()
  const before = written[name] ?? saved?.[name]
  if (image && before && image !== before && about && alt !== about) {
    onReplaced(true)
  }
  write({
    [name]: image,
    ...(!about && alt && { alt }),
  } as unknown as Partial<Written>)
}
