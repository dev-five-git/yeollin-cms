'use client'

import { Button } from '@devup-ui/react'
import { EyeIcon } from '@phosphor-icons/react/dist/ssr/Eye'
import { EyeSlashIcon } from '@phosphor-icons/react/dist/ssr/EyeSlash'
import { useState } from 'react'

import { TextField, type TextFieldProps } from './TextField'

/** Password input with a button that reveals what was typed. */
export function PasswordField({
  disabled,
  ...props
}: Omit<TextFieldProps, 'trailing' | 'type'>) {
  const [visible, setVisible] = useState(false)
  const Icon = visible ? EyeSlashIcon : EyeIcon

  return (
    <TextField
      {...props}
      disabled={disabled}
      trailing={
        <Button
          _disabled={{ cursor: 'not-allowed' }}
          _focusVisible={{
            boxShadow: '0 0 0 2px $primary',
            outline: 'none',
          }}
          _hover={{ color: disabled ? '$caption' : '$text' }}
          alignItems="center"
          aria-label={visible ? '비밀번호 숨기기' : '비밀번호 보기'}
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
          type="button"
        >
          <Icon aria-hidden="true" size={20} />
        </Button>
      }
      type={visible ? 'text' : 'password'}
    />
  )
}
