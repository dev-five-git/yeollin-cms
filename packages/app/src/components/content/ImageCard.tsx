'use client'

import { Center, Flex, Image, Text, VStack } from '@devup-ui/react'
import { ImageIcon } from '@phosphor-icons/react/dist/ssr/Image'
import { useState } from 'react'

import { Button } from '@/components/common/Button'
import { TextField } from '@/components/common/TextField'
import { nativeName } from '@/lib/content-edit'
import { fileSize } from '@/lib/file-size'
import { imageAddress, ImagePicker, useImageInfo } from '@/lib/images'

import type { EditorWords } from './editor-words'
import { SideCard } from './SideCard'

/** The image of an entry and its description in one language. */
export function ImageCard({
  alt,
  altError,
  altRequired,
  clears,
  disabled = false,
  image,
  onAlt,
  onImage,
  owner,
  words,
}: {
  alt: string
  altError?: string
  altRequired: boolean
  /** Saving empties the descriptions in the other languages. */
  clears: boolean
  /** Nobody can change anything of the entry now. */
  disabled?: boolean
  /** Reference in the media library, or empty. */
  image: string
  onAlt: (alt: string) => void
  /** Left out where the image can only be looked at. */
  onImage?: (image: string | null, alt: string) => void
  /** Code of the language where the image can be changed. */
  owner: string
  words: EditorWords
}) {
  const [picking, setPicking] = useState(false)
  const info = useImageInfo(image)

  return (
    <SideCard title={words.image}>
      {image ? (
        <VStack gap="8px">
          <Image
            alt=""
            bg="$gray100"
            border="solid 1px $borderLight"
            borderRadius="8px"
            h="180px"
            objectFit="contain"
            src={imageAddress(image)}
            w="100%"
          />
          {info && (
            <Text
              color="$caption"
              overflowWrap="anywhere"
              textAlign="center"
              typography="caption"
            >
              {info.originalName} · {fileSize(info.sizeBytes)}
            </Text>
          )}
        </VStack>
      ) : (
        <Center
          bg="$gray100"
          border="solid 1px $borderLight"
          borderRadius="8px"
          color="$caption"
          flexDir="column"
          gap="8px"
          h="180px"
        >
          <ImageIcon aria-hidden="true" size={32} />
          <Text typography="caption">{words.imageMissing}</Text>
        </Center>
      )}
      {disabled ? null : onImage ? (
        <Flex gap="8px">
          <Button
            icon={
              image ? (
                <Flex color="$caption">
                  <ImageIcon aria-hidden="true" size={16} />
                </Flex>
              ) : undefined
            }
            onClick={() => setPicking(true)}
            size="sm"
            variant="secondary"
          >
            {image ? words.change : words.pick}
          </Button>
          {image && (
            <Button
              onClick={() => onImage(null, '')}
              size="sm"
              variant="dangerSecondary"
            >
              {words.remove}
            </Button>
          )}
        </Flex>
      ) : (
        <Text color="$caption" typography="caption" wordBreak="keep-all">
          {image
            ? words.imageElsewhere(nativeName(owner))
            : words.imageMissingElsewhere(nativeName(owner))}
        </Text>
      )}
      {clears && (
        <Text color="$caption" typography="caption" wordBreak="keep-all">
          {words.imageClears}
        </Text>
      )}
      {image && (
        <TextField
          disabled={disabled}
          error={altError}
          help={words.altHelp}
          id="content-alt"
          label={words.alt}
          maxLength={240}
          onChange={(event) => onAlt(event.target.value)}
          placeholder={words.altPlaceholder}
          value={alt}
          warning={altRequired || alt.trim() ? undefined : words.altWarning}
        />
      )}
      {picking && onImage && ImagePicker && (
        <ImagePicker
          onClose={() => setPicking(false)}
          onPick={(picked) => {
            onImage(picked.src, picked.alt)
            setPicking(false)
          }}
          // Only the default language can change the image.
          suggestAlt
        />
      )}
    </SideCard>
  )
}
