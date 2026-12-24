import font84 from 'pretendard/dist/web/variable/woff2-dynamic-subset/PretendardVariable.subset.84.woff2?url'
import font85 from 'pretendard/dist/web/variable/woff2-dynamic-subset/PretendardVariable.subset.85.woff2?url'
import font86 from 'pretendard/dist/web/variable/woff2-dynamic-subset/PretendardVariable.subset.86.woff2?url'
import font87 from 'pretendard/dist/web/variable/woff2-dynamic-subset/PretendardVariable.subset.87.woff2?url'
import font88 from 'pretendard/dist/web/variable/woff2-dynamic-subset/PretendardVariable.subset.88.woff2?url'
import font89 from 'pretendard/dist/web/variable/woff2-dynamic-subset/PretendardVariable.subset.89.woff2?url'
import font90 from 'pretendard/dist/web/variable/woff2-dynamic-subset/PretendardVariable.subset.90.woff2?url'
import font91 from 'pretendard/dist/web/variable/woff2-dynamic-subset/PretendardVariable.subset.91.woff2?url'

/** The parts of the font with the letters that every screen begins with. */
const FIRST = [font84, font85, font86, font87, font88, font89, font90, font91]

/**
 * Asks for them along with the page, after what it takes to show the first text: that
 * one is in a fallback font of the same size. The browser gets the others as it needs
 * them.
 *
 * `preload` of React would only do so once the scripts run, as the pages are exported.
 */
export function FontPreload() {
  return FIRST.map((href) => (
    <link
      key={href}
      as="font"
      crossOrigin="anonymous"
      fetchPriority="low"
      href={href}
      rel="preload"
      type="font/woff2"
    />
  ))
}
