/** Side, corners, and letter in pixels. Phones cut the corners of the last one. */
const SIZES = [
  { corner: 4, letter: 11, side: 16 },
  { corner: 8, letter: 22, side: 32 },
  { corner: 0, letter: 108, side: 180 },
] as const

export interface TabIcon {
  /** Address of the image. */
  href: string
  side: number
}

/** The color of the light theme in both, as tabs have a color of their own. */
function primary() {
  const probe = document.createElement('i')
  probe.style.cssText = 'color:var(--primary);color-scheme:light;display:none'
  document.body.append(probe)
  const { color } = getComputedStyle(probe)
  probe.remove()
  return color
}

/**
 * The first character of the site on the color of the admin, as in the header.
 *
 * Drawn here because only the browser has both the name and the font. A letter
 * inside of an SVG would show in whatever font the tab bar has. Figma: 260:68126.
 */
export async function drawTabIcons(mark: string): Promise<TabIcon[]> {
  await document.fonts.load("700 32px 'Pretendard Variable'", mark)
  const color = primary()
  return SIZES.map(({ corner, letter, side }) => {
    const canvas = document.createElement('canvas')
    canvas.width = side
    canvas.height = side
    const context = canvas.getContext('2d')
    if (context) {
      context.fillStyle = color
      context.beginPath()
      context.roundRect(0, 0, side, side, corner)
      context.fill()
      context.fillStyle = '#FFF'
      context.font = `700 ${letter}px 'Pretendard Variable', sans-serif`
      context.textAlign = 'center'
      // In the middle of its line, where a browser would put it.
      const { fontBoundingBoxAscent: up, fontBoundingBoxDescent: down } =
        context.measureText(mark)
      context.fillText(mark, side / 2, (side + up - down) / 2)
    }
    return { href: canvas.toDataURL('image/png'), side }
  })
}
