import { isApplePhoneOrTablet } from './apple'

/** Until the keyboard has noticed. */
const NOTICED_MS = 60

/**
 * Before something is put into a text that someone is writing in. Languages such as Korean
 * are written in syllables, and the keyboard holds the last one until something else has
 * the focus. It would write it again over the end of what was put in.
 *
 * `goOn` puts it in and brings the focus back.
 */
export function finishSyllable(goOn: () => void) {
  const { activeElement } = document
  if (!(activeElement instanceof HTMLElement)) return goOn()
  if (!isApplePhoneOrTablet()) {
    activeElement.blur()
    return goOn()
  }
  // Without another field to go to, the keyboard would leave the screen and come back.
  const rest = document.createElement('input')
  rest.setAttribute('aria-hidden', 'true')
  rest.tabIndex = -1
  Object.assign(rest.style, {
    fontSize: '16px',
    height: '1px',
    left: '0',
    opacity: '0',
    pointerEvents: 'none',
    position: 'fixed',
    top: '50%',
    width: '1px',
  })
  document.body.append(rest)
  rest.focus({ preventScroll: true })
  setTimeout(() => {
    goOn()
    rest.remove()
  }, NOTICED_MS)
}
