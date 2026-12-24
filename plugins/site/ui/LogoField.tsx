'use client'

import {
  Center,
  Flex,
  Image,
  Input,
  keyframes,
  Text,
  VStack,
} from '@devup-ui/react'
import { CircleNotchIcon } from '@phosphor-icons/react/dist/ssr/CircleNotch'
import { UploadSimpleIcon } from '@phosphor-icons/react/dist/ssr/UploadSimple'
import { useRef } from 'react'

import { Button } from '@/components/common/Button'
import { FieldError } from '@/components/common/Field'
import { fileSize } from '@/lib/file-size'

import type { Background } from './api'
import type { BrandingText } from './branding-text'

const spin = keyframes({ to: { transform: 'rotate(360deg)' } })

/** A logo that is in use, or that someone chose and did not save yet. */
export interface ShownLogo {
  name: string
  sizeBytes: number
  url: string
}

/** One logo on the background it is for. Figma: SI-02 (10:16271). */
export function LogoField({
  background,
  busy,
  error,
  logo,
  mark,
  onChoose,
  onRemove,
  other,
  text,
}: {
  background: Background
  /** The file is on its way to the server. */
  busy: boolean
  error?: string
  logo?: ShownLogo
  /** First character of the site, which stands in for a logo. */
  mark: string
  onChoose: (file: File) => void
  onRemove: () => void
  /** The logo for the other background, which is used on both. */
  other?: ShownLogo
  text: BrandingText
}) {
  const input = useRef<HTMLInputElement>(null)
  const id = `logo-${background}`
  const shown = logo ?? other
  return (
    <VStack flexShrink={0} gap="12px" maxW="100%" w={['100%', '287px']}>
      <Text color="$title" id={`${id}-name`} typography="body600">
        {text.logos[background]}
      </Text>
      <Flex
        alignItems="center"
        bg="$containerBackground"
        border="solid 1px $borderLight"
        borderRadius="8px"
        h="120px"
        px="24px"
        // Always as it looks there, whatever theme the admin has now.
        style={{ colorScheme: background }}
      >
        {shown ? (
          <Image
            alt=""
            maxH="40px"
            maxW="100%"
            objectFit="contain"
            objectPosition="left center"
            src={shown.url}
          />
        ) : (
          <Center
            aria-hidden="true"
            bg="$primary"
            borderRadius="10px"
            boxSize="40px"
          >
            <Text color="#FFF" typography="h3">
              {mark}
            </Text>
          </Center>
        )}
      </Flex>
      <VStack gap="8px">
        <Text
          color="$caption"
          id={`${id}-note`}
          overflowWrap="anywhere"
          typography="caption"
          wordBreak="keep-all"
        >
          {logo
            ? `${logo.name} · ${fileSize(logo.sizeBytes)}`
            : other
              ? text.shared[background]
              : text.noLogo}
        </Text>
        <Flex alignItems="center" gap="8px">
          <Button
            aria-busy={busy}
            aria-describedby={error ? `${id}-note ${id}-error` : `${id}-note`}
            // Which of the two logos, and what happens to it.
            aria-labelledby={`${id}-name ${id}`}
            disabled={busy}
            icon={
              busy ? (
                <Flex
                  _motionReduce={{ animationDuration: '4s' }}
                  animation={`${spin} 1s linear infinite`}
                >
                  <CircleNotchIcon aria-hidden="true" size={16} />
                </Flex>
              ) : (
                <Flex color="$caption">
                  <UploadSimpleIcon aria-hidden="true" size={16} />
                </Flex>
              )
            }
            id={id}
            onClick={() => input.current?.click()}
            size="sm"
            variant="secondary"
          >
            {logo ? text.change : text.upload}
          </Button>
          {logo && (
            // Takes the rest of the row on mobile.
            <Flex flex={['1', 'none']}>
              <Button
                aria-labelledby={`${id}-name ${id}-remove`}
                disabled={busy}
                fullWidth
                id={`${id}-remove`}
                onClick={onRemove}
                size="sm"
                variant="dangerSecondary"
              >
                {text.remove}
              </Button>
            </Flex>
          )}
        </Flex>
      </VStack>
      {error && <FieldError id={id}>{error}</FieldError>}
      <Input
        ref={input}
        // Other images can be chosen to hear why they do not fit.
        accept="image/*"
        aria-label={`${text.logos[background]} ${text.upload}`}
        display="none"
        onChange={({ currentTarget }) => {
          const [file] = currentTarget.files ?? []
          if (file) onChoose(file)
          // The same file can be chosen again.
          currentTarget.value = ''
        }}
        type="file"
      />
    </VStack>
  )
}
