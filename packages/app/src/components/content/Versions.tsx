import { Box, Flex, Image, Text, VStack } from '@devup-ui/react'

import { imageAddress, useImageInfo } from '@/lib/images'

function ImageVersion({ reference }: { reference: string }) {
  const info = useImageInfo(reference)
  return (
    <VStack gap="8px">
      <Image
        alt=""
        borderRadius="4px"
        maxH="160px"
        objectFit="contain"
        src={imageAddress(reference)}
        w="100%"
      />
      {info && (
        <Text color="$text" overflowWrap="anywhere" typography="caption">
          {info.originalName}
        </Text>
      )}
    </VStack>
  )
}

function Version({
  children,
  empty,
  image = false,
  label,
  latest = false,
}: {
  children: string
  /** Stands in for a field without a value. */
  empty: string
  image?: boolean
  label: string
  latest?: boolean
}) {
  return (
    <VStack flex="1" gap="4px" minW="0">
      <Text color="$caption" typography="caption">
        {label}
      </Text>
      <Box
        bg={latest ? '$gray100' : 'transparent'}
        border="solid 1px $border"
        borderRadius="8px"
        flex="1"
        px="12px"
        py="10px"
      >
        {image && children ? (
          <ImageVersion reference={children} />
        ) : (
          <Text
            color={children ? '$text' : '$caption'}
            overflowWrap="anywhere"
            typography="body"
            whiteSpace="pre-wrap"
          >
            {children || empty}
          </Text>
        )}
      </Box>
    </VStack>
  )
}

/** Two versions of one field next to each other. The second one is newer. */
export function Versions({
  empty,
  image,
  label,
  note,
  newer,
  older,
}: {
  empty: string
  /** The values are references to images. */
  image?: boolean
  label: string
  /** What the values do not tell. */
  note?: string
  newer: { label: string; value: string }
  older: { label: string; value: string }
}) {
  return (
    <VStack gap="8px">
      <Text color="$text" typography="body600">
        {label}
      </Text>
      <Flex flexDir={['column', 'row']} gap={['12px', '16px']}>
        <Version empty={empty} image={image} label={older.label}>
          {older.value}
        </Version>
        <Version empty={empty} image={image} label={newer.label} latest>
          {newer.value}
        </Version>
      </Flex>
      {note && (
        <Text color="$caption" typography="caption" wordBreak="keep-all">
          {note}
        </Text>
      )}
    </VStack>
  )
}
