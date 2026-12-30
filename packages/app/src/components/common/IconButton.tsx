import { Button } from '@devup-ui/react'
import type { ComponentProps, ReactNode } from 'react'

/** Square button with only an icon, so `aria-label` has to name it. Figma: 10:3720. */
export function IconButton({
  children,
  outlined = false,
  ...props
}: Omit<ComponentProps<'button'>, 'color'> & {
  'aria-label': string
  children: ReactNode
  outlined?: boolean
}) {
  return (
    <Button
      {...props}
      // 44px for fingers.
      _before={
        outlined
          ? {
              content: '""',
              display: ['block', 'none'],
              inset: '-3px',
              pos: 'absolute',
            }
          : undefined
      }
      _disabled={{
        bg: outlined ? '$gray100' : 'transparent',
        borderColor: outlined ? '$borderLight' : 'transparent',
        color: '$gray400',
        cursor: 'not-allowed',
      }}
      _focusVisible={{
        boxShadow: '0 0 0 2px $containerBackground, 0 0 0 4px $primary',
        outline: 'none',
      }}
      // A row that is lit up has a darker one.
      _hover={{ bg: 'var(--iconHover, var(--gray100))' }}
      alignItems="center"
      bg={outlined ? '$containerBackground' : 'transparent'}
      border="solid 1px"
      borderColor={outlined ? '$border' : 'transparent'}
      borderRadius="8px"
      boxSize={[outlined ? '40px' : '44px', '36px']}
      color="$text"
      cursor="pointer"
      display="inline-flex"
      flexShrink={0}
      justifyContent="center"
      p="0"
      pos="relative"
      type="button"
    >
      {children}
    </Button>
  )
}
