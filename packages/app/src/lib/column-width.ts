/** Windows from which a list shows as it is drawn, and down to which it shows every column. */
const WIDE = 1440
const NARROW = 1280

/**
 * How wide a list has to be at least. Beside the menu there is room for this much in a window
 * of 1280px. Below that it scrolls.
 */
export const LIST_WIDTH = 940

/** Width of a column in a window of 1280px, and in one of 1440px. */
export const columnWidth = (narrow: number, wide: number) =>
  `clamp(${narrow}px, ${narrow}px + (100vw - ${NARROW}px) * ${(wide - narrow) / (WIDE - NARROW)}, ${wide}px)`

const MARK = 42
/** Room for the languages of an entry: 130px for two. More than six show as five and a number. */
export const marksWidth = (languages: number) =>
  130 + MARK * (Math.min(Math.max(languages, 2), 6) - 2)
