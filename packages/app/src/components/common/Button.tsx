import { Box } from '@devup-ui/react'
import type { ComponentProps, MouseEvent, ReactNode } from 'react'

export interface ButtonProps extends Omit<ComponentProps<'button'>, 'color'> {
  children: ReactNode
  /** Name to save the file at `href` under. */
  download?: string
  /** Fill the container instead of hugging the label. */
  fullWidth?: boolean
  /** Makes it a link to a file, which opens in a new tab. */
  href?: string
  /** Icon shown before the label. */
  icon?: ReactNode
  size?: 'md' | 'sm'
  variant?: 'danger' | 'dangerSecondary' | 'primary' | 'secondary' | 'text'
}

/**
 * Figma: 02_Components / Button (10:3672). On mobile `md` is as high as the fields next to it, or
 * as `--buttonHeight` where buttons stand alone: in bars, dialogs, and before signing in.
 */
export function Button({
  'aria-busy': busy,
  children,
  disabled,
  download,
  fullWidth = false,
  href,
  icon,
  onClick,
  size = 'md',
  type = 'button',
  variant = 'primary',
  ...props
}: ButtonProps) {
  // Turned off for real while it waits, it would lose the focus, and the keyboard would start
  // over at the top of the page if that fails.
  const state =
    busy && disabled
      ? {
          'aria-disabled': true,
          // Nor does it send its form.
          onClick: (event: MouseEvent) => event.preventDefault(),
        }
      : { disabled, onClick }
  return (
    <Box
      {...props}
      {...state}
      aria-busy={busy}
      {...(href !== undefined && {
        download,
        href,
        rel: 'noreferrer',
        target: download === undefined ? '_blank' : undefined,
      })}
      _active={{
        bg: {
          primary: '$primaryDarkest',
          secondary: '$gray200',
          danger: '$errorDarkest',
          text: '$primaryBgDark',
          dangerSecondary: '$errorBg',
        }[variant],
        color: {
          primary: '#FFF',
          secondary: '$text',
          danger: '#FFF',
          text: '$primaryDark',
          dangerSecondary: '$errorDark',
        }[variant],
      }}
      // 44px for fingers, also with two letters. A `minW` would let buttons that share a row get
      // narrower than their words.
      _before={{
        content: '""',
        display: ['block', 'none'],
        inset: { md: '-3px 0', sm: '-5px -3px' }[size],
        pos: 'absolute',
      }}
      _focusVisible={{
        boxShadow: '0 0 0 2px $containerBackground, 0 0 0 4px $primary',
        outline: 'none',
      }}
      _hover={{
        bg: {
          primary: '$primaryDark',
          secondary: '$gray100',
          danger: '$errorDarkest',
          text: '$primaryBg',
          dangerSecondary: '$errorBg',
        }[variant],
      }}
      alignItems="center"
      as={href === undefined ? 'button' : 'a'}
      bg={
        {
          primary: '$primary',
          secondary: '$containerBackground',
          danger: '$errorDark',
          text: 'transparent',
          dangerSecondary: '$containerBackground',
        }[variant]
      }
      border="solid 1px"
      borderColor={
        {
          primary: 'transparent',
          secondary: '$border',
          danger: 'transparent',
          text: 'transparent',
          dangerSecondary: '$border',
        }[variant]
      }
      borderRadius="8px"
      color={
        {
          primary: '#FFF',
          secondary: '$text',
          danger: '#FFF',
          text: '$link',
          dangerSecondary: '$error',
        }[variant]
      }
      cursor="pointer"
      display="inline-flex"
      // Full-width buttons in one row share it evenly.
      flexShrink={fullWidth ? 1 : 0}
      gap={{ md: '8px', sm: '6px' }[size]}
      h={
        {
          md: ['var(--buttonHeight, 40px)', '40px'],
          sm: ['36px', '32px'],
        }[size]
      }
      justifyContent="center"
      pos="relative"
      px={
        // The 1px transparent border counts toward the padding of borderless variants.
        {
          md: {
            primary: '19px',
            secondary: '20px',
            danger: '19px',
            text: '15px',
            dangerSecondary: '20px',
          }[variant],
          sm: {
            primary: '7px',
            secondary: '8px',
            danger: '7px',
            text: '7px',
            dangerSecondary: '8px',
          }[variant],
        }[size]
      }
      selectors={{
        '&:is(:disabled, [aria-disabled=true])': {
          bg: {
            primary: '$gray200',
            secondary: '$gray100',
            danger: '$gray200',
            text: 'transparent',
            dangerSecondary: '$errorBg',
          }[variant],
          borderColor: {
            primary: 'transparent',
            secondary: '$borderLight',
            danger: 'transparent',
            text: 'transparent',
            dangerSecondary: '$borderLight',
          }[variant],
          color: '$gray400',
          cursor: 'not-allowed',
        },
      }}
      textDecoration="none"
      transition="160ms ease-out"
      transitionProperty="background-color, border-color, color, box-shadow"
      type={href === undefined ? type : undefined}
      typography={({ md: 'body600', sm: 'caption600' } as const)[size]}
      w={fullWidth ? '100%' : 'auto'}
      whiteSpace="nowrap"
    >
      {icon}
      {children}
      {/* Balances the icon: the gap before it moves the label to the middle. */}
      {icon && <Box aria-hidden="true" as="span" />}
    </Box>
  )
}
