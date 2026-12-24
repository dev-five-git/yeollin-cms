/** Whom to go on with when `gone` leaves a list: the next one, or else the one before. */
export function beside(ids: string[], gone: string) {
  const index = ids.indexOf(gone)
  return ids[index + 1] ?? ids[index - 1]
}

/**
 * Goes to the first of these that people can see, by selector, once the page shows what
 * has changed. Without this the focus is lost with a row that is gone.
 */
export function focusFirst(selectors: string[]) {
  requestAnimationFrame(() =>
    requestAnimationFrame(() => {
      const visible = selectors
        .flatMap((selector) => [
          ...document.querySelectorAll<HTMLElement>(selector),
        ])
        .find((element) => element.checkVisibility())
      visible?.focus()
    }),
  )
}
