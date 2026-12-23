import { Center, Flex, Text } from '@devup-ui/react'

/** Logo and name. Fixed until the branding page can change them. */
export function Brand({ title }: { title: string }) {
  return (
    <Flex alignItems="center" flex="1" gap={['10px', '12px']} minW="0">
      <Center
        aria-hidden="true"
        bg="$primary"
        borderRadius={['7px', '8px']}
        boxSize={['28px', '32px']}
        flexShrink={0}
      >
        <Text color="#FFF" typography="body700">
          Y
        </Text>
      </Center>
      <Text
        color="$title"
        fontSize={['15px', '17px']}
        overflow="hidden"
        textOverflow="ellipsis"
        typography="bodyLg600"
        whiteSpace="nowrap"
      >
        {title}
      </Text>
    </Flex>
  )
}
