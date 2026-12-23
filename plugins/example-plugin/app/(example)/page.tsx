'use client'

import { Box, Flex, Text } from '@devup-ui/react'

export default function ExampleDashboard() {
  return (
    <Box p={6}>
      <Text color="$title" mb={4} typography="h1">
        Example Plugin
      </Text>
      <Flex flexDirection="column" gap={4}>
        <Box
          bg="$containerBackground"
          border="1px solid $border"
          borderRadius="8px"
          p={4}
        >
          <Text color="$title" mb={2} typography="h3">
            Welcome
          </Text>
          <Text color="$caption">
            This is an example plugin demonstrating Yeollin CMS plugin
            architecture.
          </Text>
        </Box>
      </Flex>
    </Box>
  )
}
