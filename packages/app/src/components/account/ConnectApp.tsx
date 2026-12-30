'use client'

import {
  Box,
  Button as ButtonBase,
  Center,
  Flex,
  Text,
  VStack,
} from '@devup-ui/react'
import { CopyIcon } from '@phosphor-icons/react/dist/ssr/Copy'
import { type FormEvent, useState } from 'react'
import { encode } from 'uqr'

import { Alert } from '@/components/common/Alert'
import { Button } from '@/components/common/Button'
import { codeDigits } from '@/components/common/CodeInput'
import { FieldError } from '@/components/common/Field'
import { TextInput } from '@/components/common/TextField'
import { copyText } from '@/lib/clipboard'
import { useLocale } from '@/lib/locale'
import { secretForm } from '@/lib/secret-form'
import { useBrand } from '@/lib/site'
import { type Answer, type Enrollment, otpAddress } from '@/lib/two-step'

import { refusalText, type TwoStepText } from './account-text'

/** Connect an authenticator app and prove it works. */
export function ConnectApp({
  onConfirm,
  onConnected,
  secret,
  text,
  username,
}: {
  /** Sends the first code from the app. */
  onConfirm: (code: string) => Promise<Answer<{ recoveryCodes: string[] }>>
  onConnected: (recoveryCodes: string[]) => void
  secret: Enrollment['secret']
  text: TwoStepText
  username: string
}) {
  const brand = useBrand(useLocale())
  const [code, setCode] = useState('')
  const [error, setError] = useState<string>()
  const [notice, setNotice] = useState('')
  const [pending, setPending] = useState(false)

  const refuse = (reason: string) => {
    setError(reason)
    const input = document.getElementById('otp-code')
    if (input instanceof HTMLInputElement) input.select()
  }

  const submit = async (event: FormEvent) => {
    event.preventDefault()
    if (pending) return
    setNotice('')
    if (code.length < 6) return refuse(text.code.empty)

    setPending(true)
    const answer = await onConfirm(code)
    if ('data' in answer) return onConnected(answer.data.recoveryCodes)
    setPending(false)
    if (answer.refusal === 'code') refuse(text.code.invalid)
    else setNotice(refusalText(answer.refusal, text))
  }

  return (
    <VStack gap="24px">
      <Flex flexDirection={['column', 'row']} gap="24px">
        <Center
          // Scanners need dark modules on a light ground, in dark mode too.
          bg="#FFF"
          border="solid 1px $border"
          borderRadius="8px"
          flexShrink={0}
          h="176px"
          w={['100%', '176px']}
        >
          <QrCode
            label={text.qr.label}
            value={otpAddress(brand.title, username, secret)}
          />
        </Center>
        <VStack flex="1" gap="12px" minW="0">
          <Text
            as="h2"
            color="$title"
            m="0"
            typography="h3"
            wordBreak="keep-all"
          >
            {text.qr.heading}
          </Text>
          <Text color="$text" typography="body" wordBreak="keep-all">
            {text.qr.description}
          </Text>
          <Flex alignItems="center" gap="8px">
            <Text
              bg="$gray100"
              borderRadius="6px"
              color="$title"
              px="12px"
              py="8px"
              typography="body600"
            >
              {secret.match(/.{1,4}/g)?.join(' ')}
            </Text>
            <ButtonBase
              // 44px for fingers.
              _before={{
                content: '""',
                display: ['block', 'none'],
                inset: '-3px',
                pos: 'absolute',
              }}
              _focusVisible={{
                boxShadow: '0 0 0 2px $containerBackground, 0 0 0 4px $primary',
                outline: 'none',
              }}
              _hover={{ bg: '$gray100' }}
              alignItems="center"
              aria-label={text.code.copy}
              bg="$containerBackground"
              border="solid 1px $border"
              borderRadius="8px"
              boxSize={['40px', '38px']}
              color="$text"
              cursor="pointer"
              display="flex"
              flexShrink={0}
              justifyContent="center"
              onClick={() =>
                copyText(secret, text.code.copied, text.copyFailed)
              }
              p="0"
              pos="relative"
              type="button"
            >
              <CopyIcon aria-hidden="true" size={20} />
            </ButtonBase>
          </Flex>
        </VStack>
      </Flex>
      <Box bg="$borderLight" h="1px" />
      <VStack {...secretForm} as="form" gap="12px" noValidate onSubmit={submit}>
        <Text as="h2" color="$title" m="0" typography="h3" wordBreak="keep-all">
          <label htmlFor="otp-code">{text.code.heading}</label>
        </Text>
        <VStack gap="12px">
          <Flex gap="12px">
            <Box flex="0 1 200px" minW="0">
              <TextInput
                aria-describedby={error && 'otp-code-error'}
                autoComplete="one-time-code"
                id="otp-code"
                inputMode="numeric"
                invalid={Boolean(error)}
                name="otp-code"
                onChange={(event) => {
                  setCode(codeDigits(event.target.value))
                  setError(undefined)
                }}
                placeholder={text.code.placeholder}
                type="text"
                value={code}
              />
            </Box>
            <Button aria-busy={pending} disabled={pending} type="submit">
              {text.code.submit}
            </Button>
          </Flex>
          {error && <FieldError id="otp-code">{error}</FieldError>}
        </VStack>
        {notice && <Alert title={notice} tone="error" />}
      </VStack>
    </VStack>
  )
}

function QrCode({ label, value }: { label: string; value: string }) {
  // On a screen nothing covers the code, so prefer larger modules to redundancy.
  const { data, size } = encode(value, { border: 0, ecc: 'L' })
  const path = data
    .flatMap((row, y) =>
      row.map((dark, x) => (dark ? `M${x} ${y}h1v1h-1z` : '')),
    )
    .join('')
  return (
    <svg
      aria-label={label}
      height={148}
      role="img"
      shapeRendering="crispEdges"
      viewBox={`0 0 ${size} ${size}`}
      width={148}
    >
      <path d={path} fill="#101828" />
    </svg>
  )
}
