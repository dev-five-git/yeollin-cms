/**
 * Keeps the data of another build out of the page.
 *
 * Links load the data of their pages before anyone opens them, and vinext 1.4 reads it
 * without a look at the build it is from. After an update of the server, or with
 * something old in a cache, it would bring its stylesheets along, and the short names of
 * their classes mean something else here. Without the data, vinext opens the page anew.
 *
 * Runs before everything else, as text in the page, so it cannot use what is around it.
 */
export function keepOneBuild(build: string): void {
  const nativeFetch = globalThis.fetch.bind(globalThis)
  globalThis.fetch = async (input, init) => {
    const headers = new Headers(
      init?.headers ?? (input instanceof Request ? input.headers : undefined),
    )
    if (headers.get('RSC') !== '1') return nativeFetch(input, init)

    // Asks whether what the browser has kept is still the latest.
    const response = await nativeFetch(input, { ...init, cache: 'no-cache' })
    if (!response.ok) return response
    const [, from] =
      /"deploymentVersion":"([^"]+)"/.exec(await response.clone().text()) ?? []
    return !from || from === build
      ? response
      : new Response(null, { status: 409 })
  }
}
