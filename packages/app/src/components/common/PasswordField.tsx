'use client'

import { Button } from '@devup-ui/react'
import { EyeIcon } from '@phosphor-icons/react/dist/ssr/Eye'
import { EyeSlashIcon } from '@phosphor-icons/react/dist/ssr/EyeSlash'
import { useState } from 'react'

import { useLocale } from '@/lib/locale'

import { TextField, type TextFieldProps } from './TextField'

const LABELS = {
  en: { hide: 'Hide password', show: 'Show password' },
  ko: { hide: '비밀번호 숨기기', show: '비밀번호 보기' },
}

/** Password input with a button that reveals what was typed. */
export function PasswordField({
  disabled,
  ...props
}: Omit<TextFieldProps, 'trailing' | 'type'>) {
  const locale = useLocale()
  const [visible, setVisible] = useState(false)
  const Icon = visible ? EyeSlashIcon : EyeIcon

  return (
    <TextField
      {...props}
      disabled={disabled}
      trailing={
        <Button
          // Fingers need more room than the 24px that show.
          _before={{ content: '""', inset: '-10px', pos: 'absolute' }}
          _disabled={{ cursor: 'not-allowed' }}
          _focusVisible={{
            boxShadow: '0 0 0 2px $primary',
            outline: 'none',
          }}
          _hover={{ color: disabled ? '$caption' : '$text' }}
          alignItems="center"
          aria-label={LABELS[locale][visible ? 'hide' : 'show']}
          bg="transparent"
          border="none"
          borderRadius="4px"
          boxSize="24px"
          color="$caption"
          cursor="pointer"
          disabled={disabled}
          display="inline-flex"
          flexShrink={0}
          justifyContent="center"
          mr="-2px"
          onClick={() => setVisible((current) => !current)}
          p="0"
          pos="relative"
          type="button"
        >
          <Icon aria-hidden="true" size={20} />
        </Button>
      }
      type={visible ? 'text' : 'password'}
    />
  )
}
