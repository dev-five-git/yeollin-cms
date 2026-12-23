const FALLBACK = '/'

/**
 * Where to go after sign-in, taken from the `next` query parameter.
 *
 * The value is attacker-controlled: a crafted link must not be able to send a
 * freshly signed-in administrator to another site, so anything that does not
 * resolve to a page on this origin falls back to the dashboard.
 */
export function returnPath(search: string, origin: string): string {
  const next = new URLSearchParams(search).get('next')
  if (!next?.startsWith('/')) return FALLBACK

  try {
    const url = new URL(next, origin)
    // Resolving dot segments can leave a leading `//` ("/a/..//host"), which a
    // later navigation would read as another host.
    if (
      url.origin !== origin ||
      /^\/(\/|(api|signin)(\/|$))/.test(url.pathname)
    ) {
      return FALLBACK
    }
    return url.pathname + url.search
  } catch {
    return FALLBACK
  }
}
