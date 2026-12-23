import { Box, Flex, Text } from '@devup-ui/react'

export default function HomePage() {
  return (
    <Box p={6}>
      <Text color="$title" mb={4} typography="h1">
        Dashboard
      </Text>
      <Flex flexWrap="wrap" gap={4}>
        <Box
          bg="$containerBackground"
          border="1px solid $border"
          borderRadius="12px"
          flex={1}
          minW="200px"
          p={6}
        >
          <Text color="$caption" mb={2} typography="caption">
            Total Content
          </Text>
          <Text color="$title" typography="h1">
            0
          </Text>
        </Box>
        <Box
          bg="$containerBackground"
          border="1px solid $border"
          borderRadius="12px"
          flex={1}
          minW="200px"
          p={6}
        >
          <Text color="$caption" mb={2} typography="caption">
            Published
          </Text>
          <Text color="$title" typography="h1">
            0
          </Text>
        </Box>
        <Box
          bg="$containerBackground"
          border="1px solid $border"
          borderRadius="12px"
          flex={1}
          minW="200px"
          p={6}
        >
          <Text color="$caption" mb={2} typography="caption">
            Drafts
          </Text>
          <Text color="$title" typography="h1">
            0
          </Text>
        </Box>
      </Flex>
    </Box>
  )
}
