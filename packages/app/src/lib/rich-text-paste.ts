/** Addresses that the server keeps in a link. */
export function isLinkAddress(address: string) {
  if (/^\/(?![/\\])/.test(address)) return true
  return /^(https?:\/\/[^\s/]|mailto:[^\s]|tel:[^\s])/i.test(address)
}

/** The formats of the document, in those of the editor. */
export function cleanPaste(html: string) {
  // Copied from an editor of ours, so it already fits.
  if (html.includes('data-pm-slice')) return { html, images: 0 }
  const { body } = new DOMParser().parseFromString(html, 'text/html')

  // They would come without a description, and the media library lacks them.
  const images = body.querySelectorAll('img:not([src^="media:"])')
  for (const image of images) image.remove()

  // The title of the page is the only h1, so every heading moves down.
  for (const heading of body.querySelectorAll('h1,h2,h3,h4,h5,h6')) {
    const next = document.createElement(heading.tagName === 'H1' ? 'h2' : 'h3')
    next.append(...heading.childNodes)
    heading.replaceWith(next)
  }
  // Google Docs wraps everything in a <b> that is not bold.
  for (const bold of body.querySelectorAll<HTMLElement>('b,strong')) {
    if (/^(normal|400)$/.test(bold.style.fontWeight)) {
      bold.replaceWith(...bold.childNodes)
    }
  }
  return { html: body.innerHTML, images: images.length }
}
