/**
 * Safari on iPhones enlarges the page once someone goes to a field with letters below
 * 16px, and leaves it like that, so that the buttons at the bottom are cut off. It does not
 * with a limit, and people can still enlarge the page themselves. Other browsers would
 * keep them from that, so only Apple's get one.
 *
 * Runs before everything else as well, as text in the page, since people go to a field
 * before the scripts are there. So it cannot use what is around it.
 */
export function keepScale(): void {
  const limit = () => {
    // The same as in `apple.ts`.
    const isApple =
      /iPhone|iPad|iPod/.test(navigator.userAgent) ||
      (/Mac/.test(navigator.platform) && navigator.maxTouchPoints > 1)
    if (!isApple) return
    // React adds the tag once more if it finds another one than it has made.
    for (const tag of document.querySelectorAll<HTMLMetaElement>(
      'meta[name=viewport]',
    ))
      if (!tag.content.includes('maximum-scale'))
        tag.content += ', maximum-scale=1'
  }
  limit()
  if (document.readyState === 'loading')
    document.addEventListener('DOMContentLoaded', limit)
}
