import { Box, Flex, Grid, Text, VStack } from '@devup-ui/react'
import { readFile } from 'fs/promises'
import path from 'path'

import { AppLink } from '@/components/common/AppLink'

interface PluginInfo {
  name: string
  version: string
  author: string | null
  description: string | null
  license: string | null
}

async function getPlugins(): Promise<PluginInfo[]> {
  try {
    const pluginsPath = path.join(process.cwd(), 'src', 'plugins.json')
    const content = await readFile(pluginsPath, 'utf-8')
    return JSON.parse(content)
  } catch {
    return []
  }
}

interface PluginCardProps {
  plugin: PluginInfo
}

function PluginCard({ plugin }: PluginCardProps) {
  return (
    <Box
      _hover={{ borderColor: '$primary' }}
      bg="$containerBackground"
      border="1px solid $border"
      borderRadius="12px"
      p={5}
      transition="all 0.2s ease"
    >
      <Flex alignItems="flex-start" justifyContent="space-between" mb={3}>
        <Flex alignItems="center" gap={3}>
          <Box
            alignItems="center"
            bg="$primaryBg"
            borderRadius="10px"
            display="flex"
            fontSize="24px"
            h="48px"
            justifyContent="center"
            w="48px"
          >
            🧩
          </Box>
          <VStack alignItems="flex-start" gap={1}>
            <Text color="$title" typography="h3">
              {plugin.name}
            </Text>
            {plugin.author ? (
              <Text color="$caption" typography="caption">
                by {plugin.author}
              </Text>
            ) : null}
          </VStack>
        </Flex>
        <Box bg="$background" borderRadius="6px" px={2} py={1}>
          <Text color="$caption" typography="caption">
            v{plugin.version}
          </Text>
        </Box>
      </Flex>
      {plugin.description ? (
        <Text color="$caption" typography="body">
          {plugin.description}
        </Text>
      ) : (
        <Text color="$caption" fontStyle="italic" typography="body">
          No description provided
        </Text>
      )}
    </Box>
  )
}

export default async function PluginsPage() {
  const plugins = await getPlugins()

  return (
    <Box p={6}>
      <VStack alignItems="flex-start" gap={6}>
        <Flex alignItems="center" gap={4}>
          <AppLink href="/settings">
            <Text
              _hover={{ color: '$primary' }}
              color="$caption"
              cursor="pointer"
              typography="body"
            >
              Settings
            </Text>
          </AppLink>
          <Text color="$caption">/</Text>
          <Text color="$text" typography="body">
            Plugins
          </Text>
        </Flex>

        <VStack alignItems="flex-start" gap={2}>
          <Text color="$title" typography="h1">
            Installed Plugins
          </Text>
          <Text color="$caption" typography="body">
            {plugins.length} plugin{plugins.length !== 1 ? 's' : ''} installed
          </Text>
        </VStack>

        {plugins.length === 0 ? (
          <Box
            bg="$containerBackground"
            border="1px solid $border"
            borderRadius="12px"
            p={8}
            textAlign="center"
            w="100%"
          >
            <Text color="$caption" mb={2} typography="h3">
              No plugins installed
            </Text>
            <Text color="$caption" typography="body">
              Plugins extend the functionality of your CMS
            </Text>
          </Box>
        ) : (
          <Grid columns={['1fr', null, '1fr 1fr']} gap={4} w="100%">
            {plugins.map((plugin) => (
              <PluginCard key={plugin.name} plugin={plugin} />
            ))}
          </Grid>
        )}
      </VStack>
    </Box>
  )
}
