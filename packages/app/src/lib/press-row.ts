import { css } from '@devup-ui/react'
import type { MouseEvent } from 'react'

const OWN = 'a,button,input,label,[role],[data-own]'

/**
 * Whether someone has just marked a text of a row, to copy it. That is no press on the row, which
 * would also say in the activity log that they have seen the page of a member.
 */
export function marksText(row: HTMLElement) {
  const marked = window.getSelection()
  return marked?.type === 'Range' && marked.containsNode(row, true)
}

/**
 * Opens what a row of a table is about, wherever someone presses it. Controls keep their press,
 * and so does a cell with `data-own`.
 */
export const pressRow =
  (open: (row: HTMLElement) => void) =>
  ({ currentTarget, target }: MouseEvent<HTMLElement>) => {
    // What a menu shows is not inside the row on the page.
    if (!currentTarget.contains(target as Node)) return
    const own = (target as Element).closest(OWN)
    if (own && own !== currentTarget && currentTarget.contains(own)) return
    if (!marksText(currentTarget)) open(currentTarget)
  }

/** The same as a press on the first link in the row, which asks first if there are edits. */
export const pressRowLink = pressRow((row) =>
  row.querySelector<HTMLElement>('a[href]')?.click(),
)

/**
 * For a cell with one control and nothing else, such as a checkbox, a switch, a link of its own, or
 * the button of a menu: a press anywhere in the cell is one on it. Figma: 383:138848.
 */
export const wholeCell = css({
  pos: 'relative',
  selectors: {
    // As large as the cell. What it opens is in the cell too, and stays as it is.
    '& a::before, & button:not([role=menuitem], dialog *, [role=dialog] *)::before':
      {
        content: '""',
        inset: '0',
        pos: 'absolute',
      },
    // These have a place of their own, so they reach far beyond the cell, which cuts them off.
    // It would do so with an open menu. A `clipPath` would leave the table room to scroll there.
    '& [role=switch]::before, & label::after': {
      content: '""',
      inset: '-200px',
      pos: 'absolute',
    },
    '&:has([role=switch], label)': { overflow: 'clip' },
  },
})
