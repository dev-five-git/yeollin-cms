import { Flex } from '@devup-ui/react'

export interface BadgeProps {
  children: string
  tone?: 'error' | 'info' | 'neutral' | 'primary' | 'success' | 'warning'
}

/** Figma: 02_Components / Badge (10:4085). */
export function Badge({ children, tone = 'neutral' }: BadgeProps) {
  return (
    <Flex
      alignItems="center"
      as="span"
      bg={
        {
          error: '$errorBg',
          info: '$infoBg',
          neutral: '$gray100',
          primary: '$primaryBg',
          success: '$successBg',
          warning: '$warningBg',
        }[tone]
      }
      borderRadius="12px"
      color={
        {
          error: '$error',
          info: '$info',
          neutral: '$text',
          primary: '$link',
          success: '$success',
          warning: '$warning',
        }[tone]
      }
      flexShrink={0}
      h="24px"
      px="10px"
      typography="caption600"
      whiteSpace="nowrap"
    >
      {children}
    </Flex>
  )
}
