import { ProgressBar } from '@devup-ui/components'
import { Button, Center, css, Flex, Image, Text, VStack } from '@devup-ui/react'
import { CheckIcon } from '@phosphor-icons/react/dist/ssr/Check'
import { XIcon } from '@phosphor-icons/react/dist/ssr/X'
import type { ReactNode } from 'react'

import type { Upload } from '@/components/files/use-uploads'
import { fileSize } from '@/lib/file-size'
import { formatOfFile } from '@/lib/files'

import { formatOf, isImage, type MediaItem } from './api'
import { FormatIcon } from './FormatIcon'
import type { MediaText } from './media-text'

function Lines({
  children,
  detail,
  name,
}: {
  children?: ReactNode
  detail: string
  name: string
}) {
  return (
    <VStack gap={children ? '4px' : '2px'} p="4px" w="100%">
      <Text
        color="$title"
        overflow="hidden"
        textOverflow="ellipsis"
        typography="body600"
        whiteSpace="nowrap"
      >
        {name}
      </Text>
      <Text color="$caption" typography="caption">
        {detail}
      </Text>
      {children}
    </VStack>
  )
}

/** A file in the grid. Pressing it shows or hides its details. */
export function MediaCard({
  item,
  onPress,
  selected,
}: {
  item: MediaItem
  onPress: () => void
  selected: boolean
}) {
  return (
    <Button
      _focusVisible={{
        boxShadow: '0 0 0 2px $containerBackground, 0 0 0 4px $primary',
        outline: 'none',
      }}
      _hover={{ borderColor: selected ? '$primary' : '$gray300' }}
      aria-pressed={selected}
      bg="$containerBackground"
      border="solid 1px"
      borderColor={selected ? '$primary' : '$borderLight'}
      borderRadius="12px"
      // The second pixel of the border does not move what is inside.
      boxShadow={selected ? 'inset 0 0 0 1px $primary' : 'none'}
      cursor="pointer"
      display="flex"
      flexDirection="column"
      gap="8px"
      id={`media-${item.id}`}
      onClick={onPress}
      p="8px"
      pos="relative"
      textAlign="left"
      title={item.originalName}
      type="button"
      w="100%"
    >
      <Center
        bg={isImage(item) ? '$gray200' : '$gray100'}
        borderRadius="8px"
        color="$caption"
        h="120px"
        overflow="hidden"
        w="100%"
      >
        {isImage(item) ? (
          <Image
            alt=""
            boxSize="100%"
            // Dragging it must not look like a file from outside.
            draggable={false}
            loading="lazy"
            objectFit="cover"
            src={item.url}
          />
        ) : (
          <FormatIcon format={formatOf(item)} />
        )}
      </Center>
      <Lines
        detail={`${formatOf(item)} · ${fileSize(item.sizeBytes)}`}
        name={item.originalName}
      />
      {selected && (
        <Flex
          bg="$primary"
          borderRadius="12px"
          color="#FFF"
          p="2px"
          pos="absolute"
          right="13px"
          top="13px"
        >
          <CheckIcon aria-hidden="true" size={16} />
        </Flex>
      )}
    </Button>
  )
}

/** A file on its way to the server. Figma: 222:36292. */
export function UploadCard({
  onCancel,
  text,
  upload: { file, progress },
}: {
  onCancel: () => void
  text: MediaText
  upload: Upload
}) {
  const format = formatOfFile(file)
  const state = progress === null ? text.waiting : text.uploading(progress)
  return (
    <VStack
      bg="$containerBackground"
      border="solid 1px $borderLight"
      borderRadius="12px"
      gap="8px"
      p="8px"
      pos="relative"
    >
      <Center
        bg="$primaryBg"
        borderRadius="8px"
        color="$caption"
        h="120px"
        w="100%"
      >
        <FormatIcon format={format} />
      </Center>
      <Lines detail={`${format} · ${state}`} name={file.name}>
        <ProgressBar
          aria-label={file.name}
          aria-valuetext={state}
          classNames={{ track: css({ borderRadius: '3px', h: '6px' }) }}
          colors={{ track: 'var(--gray200)' }}
          // Not green once everything is sent, as the server still has to answer.
          status="progress"
          value={progress ?? 0}
        />
      </Lines>
      <Button
        _focusVisible={{ boxShadow: '0 0 0 2px $primary', outline: 'none' }}
        _hover={{ bg: '$gray100' }}
        alignItems="center"
        aria-label={text.cancelUpload(file.name)}
        bg="$containerBackground"
        border="none"
        borderRadius="8px"
        boxSize={['44px', '36px']}
        color="$text"
        cursor="pointer"
        display="flex"
        justifyContent="center"
        onClick={onCancel}
        p="0"
        pos="absolute"
        right={['2px', '6px']}
        top={['0', '4px']}
        type="button"
      >
        <XIcon aria-hidden="true" size={20} />
      </Button>
    </VStack>
  )
}
