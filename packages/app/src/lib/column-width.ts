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

/**
 * Of the column that says how far each language is. Two are beside each other, and more take a
 * second line. `two` and `more` are the widths in a window of 1440px. Figma: 212:48380.
 */
export const marksWidth = (languages: number, two = 130, more = 240) =>
  languages > 2 ? columnWidth(190, more) : columnWidth(130, two)
