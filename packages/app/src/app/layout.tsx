import { globalCss, ThemeScript } from '@devup-ui/react'
import { resetCss } from '@devup-ui/reset-css'
import type { Metadata } from 'next'
import localFont from 'next/font/local'

import { Providers } from '@/components/providers'
import {
  installStaticExportRscTransport,
  STATIC_EXPORT_DEPLOYMENT_ID,
} from '@/lib/static-export-rsc-transport'

function escapeScriptClosingTag(script: string): string {
  return script.replace(/<\/script/giu, '\\u003c/script')
}

const staticExportRscTransport = escapeScriptClosingTag(
  `(${installStaticExportRscTransport.toString()})(${JSON.stringify(STATIC_EXPORT_DEPLOYMENT_ID)}, ${JSON.stringify(process.env.VITE_YEOLLIN_BASE_PATH ?? '')})`,
)

const needsStaticExportRscTransport =
  process.env.NODE_ENV === 'production' &&
  process.env.VITE_YEOLLIN_DEMO === 'true'

export const metadata: Metadata = {
  title: 'Yeollin CMS',
  description: 'Open, extensible CMS framework',
  // Nothing here is for visitors of the site, not even the way in.
  robots: { follow: false, index: false },
}

resetCss()

// Pretendard 1.3.9 (SIL OFL 1.1) ships with the app so that installs without
// internet access still render it. The theme reads it through --font-pretendard.
const pretendard = localFont({
  src: './fonts/PretendardVariable.woff2',
  variable: '--font-pretendard',
  weight: '45 920',
  display: 'swap',
})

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
    <html className={pretendard.variable} lang="en" suppressHydrationWarning>
      <head>
        {needsStaticExportRscTransport && (
          <script data-vinext-static-rsc-transport="">
            {staticExportRscTransport}
          </script>
        )}
        <ThemeScript />
      </head>
      <body>
        <Providers>{children}</Providers>
      </body>
    </html>
  )
}
