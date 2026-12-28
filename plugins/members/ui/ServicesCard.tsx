import { Box, Flex, Text, VStack } from '@devup-ui/react'
import { InfoIcon } from '@phosphor-icons/react/dist/ssr/Info'
import type { ReactNode } from 'react'

import { Badge } from '@/components/common/Badge'
import { Button } from '@/components/common/Button'
import { Card } from '@/components/common/Card'
import { Switch } from '@/components/common/Switch'
import { cell, head, oneLine } from '@/components/list/table'
import { wholeCell } from '@/lib/press-row'

import type { Service } from './api'
import type { MembersText } from './members-text'
import type { MemberService } from './settings-api'
import type { SettingsText } from './settings-text'

const GOOGLE = '.apps.googleusercontent.com'

/** The beginning and the end of a key, which are enough to know it by. */
export function shortKey(key: string) {
  if (key.endsWith(GOOGLE)) return `${key.slice(0, 4)}…${GOOGLE.slice(1)}`
  if (key.length > 24) return `${key.slice(0, 8)}…${key.slice(-4)}`
  return key.length > 18 && !key.includes('.')
    ? `${key.slice(0, 6)}…${key.slice(-3)}`
    : key
}

/** Other services that people can join with. Figma: 54:29437 and 124:191284. */
export function ServicesCard({
  names,
  on,
  onOpen,
  onSwitch,
  services,
  text,
}: {
  names: MembersText['services']
  /** Those that are on. */
  on: Service[]
  onOpen: (service: MemberService) => void
  onSwitch: (service: Service, on: boolean) => void
  services: MemberService[]
  text: SettingsText
}) {
  const words = text.services
  const toggle = ({ clientId, service }: MemberService) => {
    const checked = on.includes(service)
    return (
      <Switch
        checked={checked}
        disabled={clientId === null}
        label={names[service]}
        onChange={(next) => onSwitch(service, next)}
        words={text}
      />
    )
  }
  const hint: ReactNode = (
    <Flex alignItems="center" color="$caption" gap="6px">
      <InfoIcon aria-hidden="true" size={16} />
      <Text typography="caption" wordBreak="keep-all">
        {words.needsKey}
      </Text>
    </Flex>
  )
  const secret = ({ clientId, needsSecret }: MemberService) =>
    clientId !== null && (
      <Badge tone={needsSecret ? 'error' : 'neutral'}>
        {needsSecret ? words.again : words.saved}
      </Badge>
    )
  const openButton = (own: MemberService) => (
    <Button
      aria-haspopup="dialog"
      aria-label={words.settingsOf(names[own.service])}
      onClick={() => onOpen(own)}
      size="sm"
      variant="secondary"
    >
      {words.settings}
    </Button>
  )

  return (
    <Card description={words.help} title={words.title}>
      <Box
        border="solid 1px $borderLight"
        borderRadius="12px"
        display={['none', 'block']}
        overflowX="auto"
      >
        <Box
          aria-label={words.title}
          as="table"
          borderCollapse="collapse"
          minW="780px"
          selectors={{ '& tbody tr:last-child > *': { borderBottom: 0 } }}
          tableLayout="fixed"
          w="100%"
        >
          <thead>
            <Box as="tr" bg="$gray100" h="48px">
              <Box {...head} as="th" scope="col" w="180px">
                {words.columns.name}
              </Box>
              <Box {...head} as="th" scope="col" w="150px">
                {words.columns.on}
              </Box>
              <Box {...head} as="th" scope="col">
                {words.columns.clientId}
              </Box>
              <Box {...head} as="th" scope="col" w="150px">
                {words.columns.secret}
              </Box>
              <Box
                {...head}
                aria-label={words.settings}
                as="th"
                scope="col"
                w="100px"
              />
            </Box>
          </thead>
          <tbody>
            {services.map((own) => (
              <Box key={own.service} as="tr" h="56px">
                <Box
                  {...cell}
                  as="th"
                  color="$title"
                  scope="row"
                  typography="body600"
                >
                  {names[own.service]}
                </Box>
                <Box {...cell} as="td" className={wholeCell}>
                  {toggle(own)}
                </Box>
                <Box {...cell} as="td">
                  {own.clientId === null ? (
                    hint
                  ) : (
                    <Text
                      {...oneLine}
                      color="$text"
                      display="block"
                      title={own.clientId}
                      typography="code"
                    >
                      {shortKey(own.clientId)}
                    </Text>
                  )}
                </Box>
                <Box {...cell} as="td">
                  <Flex>
                    {secret(own) || (
                      <Text color="$caption" typography="body">
                        -
                      </Text>
                    )}
                  </Flex>
                </Box>
                <Box {...cell} as="td">
                  <Flex justifyContent="flex-end">{openButton(own)}</Flex>
                </Box>
              </Box>
            ))}
          </tbody>
        </Box>
      </Box>
      <VStack
        as="ul"
        display={['flex', 'none']}
        gap="8px"
        listStyle="none"
        m="0"
        p="0"
      >
        {services.map((own) => (
          <VStack
            key={own.service}
            as="li"
            border="solid 1px $borderLight"
            borderRadius="12px"
            gap="6px"
            p="16px"
          >
            <Text color="$title" typography="body600">
              {names[own.service]}
            </Text>
            {own.clientId !== null && (
              <Text
                color="$caption"
                overflowWrap="anywhere"
                typography="caption"
              >
                {shortKey(own.clientId)}
              </Text>
            )}
            <Flex alignItems="center" flexWrap="wrap" gap="6px 10px">
              {toggle(own)}
              {secret(own) || hint}
            </Flex>
            <Flex pt="4px">{openButton(own)}</Flex>
          </VStack>
        ))}
      </VStack>
    </Card>
  )
}
