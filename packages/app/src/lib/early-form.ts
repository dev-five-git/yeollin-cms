import { useEffect, useLayoutEffect, useRef, useState } from 'react'

/**
 * Shows that a form waits if someone sends it before the scripts of the page are there.
 *
 * On a slow connection people see a form seconds before it works. The button looks turned off
 * from their first press on, and `useEarlyForm` sends the form once it can. The fields stay as
 * they are, so that people can go on typing.
 *
 * Runs before everything else, as text in the page, so it cannot use what is around it.
 */
export function holdEarlyForms(): void {
  addEventListener('submit', (event) => {
    const form = event.target as HTMLFormElement
    // React has dealt with those that work already.
    if (event.defaultPrevented || form.getAttribute('method') !== 'dialog')
      return
    form.dataset.early = ''
    const button = form.querySelector('[type=submit]')
    button?.setAttribute('aria-busy', 'true')
    button?.setAttribute('aria-disabled', 'true')
  })
}

/**
 * For a form with `secretForm` that is in the page before the scripts are. Goes on with what
 * people have done until then. `fill` gets what they typed, if the fields keep their values in
 * a state, as that would begin empty.
 */
export function useEarlyForm(fill?: (name: string, value: string) => void) {
  const form = useRef<HTMLFormElement>(null)
  const [early, setEarly] = useState(false)
  // Only what is typed before the first render counts.
  const begin = useRef(fill)

  // Before anything else is drawn, which would empty the fields.
  useLayoutEffect(() => {
    const own = form.current
    if (!own) return
    for (const [name, value] of new FormData(own))
      if (typeof value === 'string' && value) begin.current?.(name, value)
    setEarly(own.dataset.early !== undefined)
  }, [])

  // One step later, when the form knows what was typed.
  useEffect(() => {
    const own = form.current
    if (!early || !own) return
    delete own.dataset.early
    const button = own.querySelector('[type=submit]')
    button?.setAttribute('aria-busy', 'false')
    button?.removeAttribute('aria-disabled')
    own.requestSubmit()
  }, [early])

  return form
}
