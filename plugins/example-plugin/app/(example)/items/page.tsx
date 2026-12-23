'use client'

import { Box, Flex, Text } from '@devup-ui/react'

interface ExampleItem {
  id: string
  name: string
  description?: string
  createdAt: string
}

export default function ItemsPage() {
  const items: ExampleItem[] = [
    {
      id: '1',
      name: 'First Item',
      description: 'This is the first example item',
      createdAt: '2024-01-01T00:00:00Z',
    },
    {
      id: '2',
      name: 'Second Item',
      createdAt: '2024-01-02T00:00:00Z',
    },
  ]

  return (
    <Box p={6}>
      <Flex alignItems="center" justifyContent="space-between" mb={4}>
        <Text color="$title" typography="h1">
          Items
        </Text>
      </Flex>

      <Flex flexDirection="column" gap={3}>
        {items.map((item) => (
          <Box
            key={item.id}
            _hover={{ borderColor: '$primary' }}
            bg="$containerBackground"
            border="1px solid $border"
            borderRadius="8px"
            p={4}
          >
            <Flex alignItems="flex-start" justifyContent="space-between">
              <Box>
                <Text color="$title" mb={1} typography="h3">
                  {item.name}
                </Text>
                {item.description && (
                  <Text color="$caption" fontSize="14px">
                    {item.description}
                  </Text>
                )}
              </Box>
              <Text color="$caption" fontSize="12px">
                {/* Fixed, because the build and the browser may differ. */}
                {new Date(item.createdAt).toLocaleDateString('en', {
                  timeZone: 'UTC',
                })}
              </Text>
            </Flex>
          </Box>
        ))}
      </Flex>
    </Box>
  )
}
