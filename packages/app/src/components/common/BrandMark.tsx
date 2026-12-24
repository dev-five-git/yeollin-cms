import { Center, Image, Text } from '@devup-ui/react'

import type { Brand, Logo } from '@/lib/site'

/** Not wider than this, whatever the shape of the logo. */
const MOST_WIDTH = 160

/**
 * The logo that fits the theme, or the first character of the site. The name is
 * always written next to it. Figma: 명세 (10:16477).
 */
export function BrandMark({
  brand: { dark, light, mark },
  large = false,
}: {
  brand: Brand
  /** The first character on the sign-in page. */
  large?: boolean
}) {
  if (light && dark) {
    return light.url === dark.url ? (
      <LogoImage logo={light} />
    ) : (
      <>
        <LogoImage logo={light} theme="light" />
        <LogoImage logo={dark} theme="dark" />
      </>
    )
  }
  return (
    <Center
      aria-hidden="true"
      bg="$primary"
      borderRadius={large ? '10px' : ['7px', '8px']}
      boxSize={large ? '40px' : ['28px', '32px']}
      flexShrink={0}
    >
      <Text color="#FFF" typography={large ? 'h3' : 'body700'}>
        {mark}
      </Text>
    </Center>
  )
}

function LogoImage({
  logo: { height, url, width },
  theme,
}: {
  logo: Logo
  /** Only shows in this one. */
  theme?: 'dark' | 'light'
}) {
  return (
    <Image
      _themeDark={{ display: theme === 'light' ? 'none' : 'block' }}
      alt=""
      display={theme === 'dark' ? 'none' : 'block'}
      flexShrink={0}
      h={['28px', '32px']}
      maxW={`${MOST_WIDTH}px`}
      objectFit="contain"
      objectPosition="left center"
      src={url}
      // Keeps its place until the image is there.
      style={{ aspectRatio: `${width} / ${height}` }}
    />
  )
}
