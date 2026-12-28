// Pretendard 1.3.9 (SIL OFL 1.1) ships with the app so that installs without
// internet access still render it.
import 'pretendard/dist/web/variable/pretendardvariable-dynamic-subset.css'

import { globalCss, ThemeScript } from '@devup-ui/react'
import { resetCss } from '@devup-ui/reset-css'
import type { Metadata } from 'next'

import { DocumentLanguage } from '@/components/layout/DocumentLanguage'
import { FontPreload } from '@/components/layout/FontPreload'
import { KeepScale } from '@/components/layout/KeepScale'
import { TabIcons } from '@/components/layout/TabIcons'
import { Providers } from '@/components/providers'
import { holdEarlyForms } from '@/lib/early-form'
import { defineFallbackFonts } from '@/lib/fallback-fonts'
import { keepScale } from '@/lib/keep-scale'
import { keepOneBuild } from '@/lib/one-build'

function escapeScriptClosingTag(script: string): string {
  return script.replace(/<\/script/giu, '\\u003c/script')
}

/** Set by vinext, for builds only. */
const build = process.env.__VINEXT_BUILD_ID
const oneBuild =
  process.env.NODE_ENV === 'production' &&
  build &&
  escapeScriptClosingTag(`(${keepOneBuild})(${JSON.stringify(build)})`)

const beforeScripts = escapeScriptClosingTag(
  `(${holdEarlyForms})();(${keepScale})()`,
)

export const metadata: Metadata = {
  title: 'Yeollin CMS',
  description: 'Open, extensible CMS framework',
  // Nothing here is for visitors of the site, not even the way in.
  robots: { follow: false, index: false },
}

resetCss()

defineFallbackFonts()

globalCss({
  body: {
    bg: '$background',
    color: '$text',
    typography: 'body',
  },
  'button, input, select, textarea': {
    fontFamily: 'inherit',
    letterSpacing: 'inherit',
  },
  // 4.98:1 on white. The reset also fades placeholders, which would undo that.
  '::placeholder': {
    color: '$caption',
    opacity: 1,
  },
})

export default function RootLayout({
  children,
}: {
  children: React.ReactNode
}) {
  return (
    <html lang="ko" suppressHydrationWarning>
      <head>
        {oneBuild && <script data-one-build="">{oneBuild}</script>}
        <script data-before-scripts="">{beforeScripts}</script>
        <ThemeScript />
        <FontPreload />
      </head>
      <body>
        <Providers>
          <DocumentLanguage />
          <TabIcons />
          <KeepScale />
          {children}
        </Providers>
      </body>
    </html>
  )
}
