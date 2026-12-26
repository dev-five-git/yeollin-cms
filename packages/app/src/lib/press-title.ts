import type { MouseEvent } from 'react'

const OWN = 'a,button,dialog,input,label,[role]'

/**
 * A press on a card counts as one on its title, the first link or button in it, which
 * asks first if there are edits. A switch or a menu on the card keeps its press, and so
 * does what they have opened.
 */
export function pressTitle({ currentTarget, target }: MouseEvent<HTMLElement>) {
  const own = (target as Element).closest(OWN)
  if (!currentTarget.contains(target as Node)) return
  if (own && own !== currentTarget && currentTarget.contains(own)) return
  currentTarget.querySelector<HTMLElement>('a,button')?.click()
}
