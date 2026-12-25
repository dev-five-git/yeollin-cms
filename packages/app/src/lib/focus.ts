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

/** About a second, for a page that loads again. */
const MOST_FRAMES = 60

/**
 * Goes to what has moved to the place of something that is gone, or to the last one, or to
 * `otherwise` if nothing is left. Waits for dialogs, which give the focus back when they
 * close, to a button that may be gone by then.
 */
export function focusAt(selector: string, index: number, otherwise: string) {
  const visible = (wanted: string) =>
    [...document.querySelectorAll<HTMLElement>(wanted)].filter((element) =>
      element.checkVisibility(),
    )
  const look = (frames: number) =>
    requestAnimationFrame(() => {
      if (document.querySelector('dialog[open]')) return look(frames)
      const all = visible(selector)
      const next = all[index] ?? all.at(-1) ?? visible(otherwise)[0]
      if (next) next.focus()
      else if (frames > 0) look(frames - 1)
    })
  look(MOST_FRAMES)
}
