'use client'

import { Center, Flex, Image, Text, VStack } from '@devup-ui/react'
import { ImageIcon } from '@phosphor-icons/react/dist/ssr/Image'
import { useState } from 'react'

import { Button } from '@/components/common/Button'
import { FieldError } from '@/components/common/Field'
import { imageAddress, ImagePicker, useImageInfo } from '@/lib/images'

import type { ShownText } from './shown-text'

/** An image of the media library, with the buttons to change it. */
export function ImageSlot({
  error,
  height,
  help,
  id,
  image,
  label,
  missing,
  onChange,
  suggestAlt,
  text,
}: {
  error?: string
  height: string
  /** Below the buttons. */
  help?: string
  id: string
  /** Reference in the media library. */
  image: string | null
  /** Shown above it. Left out if it is the only one. */
  label?: string
  /** What people see without one. */
  missing: string
  onChange: (image: string | null, alt: string) => void
  /** Whether the media library has the description in this language. */
  suggestAlt: boolean
  text: ShownText
}) {
  const [picking, setPicking] = useState(false)
  const [size, setSize] = useState({ image: '', words: '' })
  const info = useImageInfo(image ?? '')
  const words = text.image
  const named = (action: string) => (label ? `${label}: ${action}` : undefined)

  return (
    <VStack flex="1" gap="8px" id={id} minW="0">
      {label && (
        <Text color="$title" typography="body600">
          {label}
        </Text>
      )}
      <Center
        bg="$gray100"
        border="solid 1px"
        borderColor={error ? '$error' : '$borderLight'}
        borderRadius="8px"
        color="$gray400"
        flexDir="column"
        gap="8px"
        h={height}
        overflow="hidden"
        px="12px"
        py="8px"
      >
        {image ? (
          <>
            <Image
              alt=""
              flex="1"
              maxW="100%"
              minH="0"
              objectFit="contain"
              onLoad={({ currentTarget }) =>
                setSize({
                  image,
                  words: `${currentTarget.naturalWidth}×${currentTarget.naturalHeight}`,
                })
              }
              src={imageAddress(image)}
            />
            <Text
              color="$caption"
              maxW="100%"
              overflow="hidden"
              textOverflow="ellipsis"
              typography="caption"
              whiteSpace="nowrap"
            >
              {[size.image === image && size.words, info?.originalName]
                .filter(Boolean)
                .join(' · ')}
            </Text>
          </>
        ) : (
          <>
            <ImageIcon aria-hidden="true" size={32} />
            <Text
              color="$caption"
              textAlign="center"
              typography="caption"
              wordBreak="keep-all"
            >
              {missing}
            </Text>
          </>
        )}
      </Center>
      {error && <FieldError id={id}>{error}</FieldError>}
      <Flex gap="8px">
        <Button
          aria-label={named(image ? words.change : words.pick)}
          icon={
            <Flex color="$caption">
              <ImageIcon aria-hidden="true" size={16} />
            </Flex>
          }
          onClick={() => setPicking(true)}
          size="sm"
          variant="secondary"
        >
          {image ? words.change : words.pick}
        </Button>
        {image && (
          <Button
            aria-label={named(words.remove)}
            onClick={() => onChange(null, '')}
            size="sm"
            variant="dangerSecondary"
          >
            {words.remove}
          </Button>
        )}
      </Flex>
      {help && (
        <Text color="$caption" typography="caption" wordBreak="keep-all">
          {help}
        </Text>
      )}
      {picking && ImagePicker && (
        <ImagePicker
          onClose={() => setPicking(false)}
          // The description is a field of its own next to this.
          onlyImage
          onPick={(picked) => {
            onChange(picked.src, picked.alt)
            setPicking(false)
          }}
          suggestAlt={suggestAlt}
        />
      )}
    </VStack>
  )
}
