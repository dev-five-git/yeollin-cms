'use client'

import { Flex } from '@devup-ui/react'
import { createContext, type ReactNode, useContext } from 'react'

const Tinted = createContext(false)

/** Around badges in a chosen row or next to the title of a page, where the ground is not white. */
export function TintedGround({
  children,
  tinted = true,
}: {
  children: ReactNode
  tinted?: boolean
}) {
  return <Tinted value={tinted}>{children}</Tinted>
}

export interface BadgeProps {
  children: string
  tone?: 'error' | 'info' | 'neutral' | 'primary' | 'success' | 'warning'
}

/** Figma: 02_Components / Badge (10:4085). */
export function Badge({ children, tone = 'neutral' }: BadgeProps) {
  const tinted = useContext(Tinted)
  return (
    <Flex
      alignItems="center"
      as="span"
      bg={
        tinted
          ? '$containerBackground'
          : {
              error: '$errorBg',
              info: '$infoBg',
              neutral: '$gray100',
              primary: '$primaryBg',
              success: '$successBg',
              warning: '$warningBg',
            }[tone]
      }
      border="solid 1px"
      borderColor={tinted ? '$border' : 'transparent'}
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
      px="9px"
      typography="caption600"
      whiteSpace="nowrap"
    >
      {children}
    </Flex>
  )
}
