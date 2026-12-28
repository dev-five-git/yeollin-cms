'use client'

import { Box, Flex, Text, VStack } from '@devup-ui/react'
import { DesktopIcon } from '@phosphor-icons/react/dist/ssr/Desktop'
import { PlusIcon } from '@phosphor-icons/react/dist/ssr/Plus'
import { TrashIcon } from '@phosphor-icons/react/dist/ssr/Trash'
import type { KeyboardEvent, MouseEvent } from 'react'

import { Button } from '@/components/common/Button'
import { Card } from '@/components/common/Card'
import { FieldError } from '@/components/common/Field'
import { Fold } from '@/components/common/Fold'
import { IconButton } from '@/components/common/IconButton'
import { Switch } from '@/components/common/Switch'
import { TextInput } from '@/components/common/TextField'

import type { AccessText } from './access-text'
import { type AllowedAddress, MOST_NOTE_CHARACTERS } from './security-api'

export type AddressMistake = keyof AccessText['addresses']['errors']

/** Id of the field for a new address. */
export const NEW_ADDRESS = 'new-address'

const cell = {
  borderBottom: 'solid 1px $borderLight',
  px: '16px',
  py: '8px',
  textAlign: 'left',
} as const

/** Where administrators may sign in from. Figma: SE-02 (10:17461). */
export function AllowedAddresses({
  addresses,
  entry,
  limited,
  mistake,
  onAdd,
  onDelete,
  onEntry,
  onLimit,
  text,
  yourAddress,
}: {
  addresses: AllowedAddress[]
  /** What is typed for the next address. */
  entry: AllowedAddress
  limited: boolean
  mistake?: AddressMistake
  onAdd: () => void
  onDelete: (address: AllowedAddress) => void
  onEntry: (entry: AllowedAddress) => void
  onLimit: (limited: boolean) => void
  text: AccessText['addresses']
  yourAddress: string
}) {
  const deleteButton = (address: AllowedAddress) => (
    <IconButton
      aria-label={text.delete(address.range)}
      onClick={({ currentTarget }: MouseEvent<HTMLButtonElement>) => {
        // This button is about to go, so the next one takes the focus.
        const row = currentTarget.closest('tr, li')
        const other = row?.nextElementSibling ?? row?.previousElementSibling
        const next = other
          ? other.querySelector('button')
          : document.getElementById(NEW_ADDRESS)
        next?.focus()
        onDelete(address)
      }}
    >
      <TrashIcon aria-hidden="true" size={20} />
    </IconButton>
  )
  const addOnEnter = ({ key, nativeEvent }: KeyboardEvent) => {
    if (key === 'Enter' && !nativeEvent.isComposing) onAdd()
  }
  // An empty list is about the whole card, not about what is typed.
  const refused = mistake !== undefined && mistake !== 'empty'
  const error = mistake && (
    <FieldError id={NEW_ADDRESS}>{text.errors[mistake]}</FieldError>
  )

  return (
    <Card
      aside={
        <Switch
          checked={limited}
          label={text.title}
          onChange={onLimit}
          words={text}
        />
      }
      title={text.title}
    >
      <Text color="$caption" typography="caption" wordBreak="keep-all">
        {text.help}
      </Text>
      <Fold open={limited}>
        <Flex
          alignItems="center"
          bg="$gray100"
          borderRadius="8px"
          gap="8px"
          px="16px"
          py="10px"
        >
          <Flex aria-hidden="true" color="$caption" flexShrink={0}>
            <DesktopIcon size={20} />
          </Flex>
          <Text color="$caption" flexShrink={0} typography="body">
            {text.yours}
          </Text>
          <Text color="$title" overflowWrap="anywhere" typography="body600">
            {yourAddress}
          </Text>
        </Flex>

        {addresses.length > 0 && (
          <>
            <Box
              border="solid 1px $borderLight"
              borderRadius="12px"
              display={['none', 'block']}
              overflow="hidden"
            >
              <Box
                aria-label={text.title}
                as="table"
                borderCollapse="collapse"
                selectors={{ '& tbody tr:last-child td': { borderBottom: 0 } }}
                tableLayout="fixed"
                w="100%"
              >
                <thead>
                  <Box as="tr" bg="$gray100" h="48px">
                    {[text.range, text.note].map((title) => (
                      <Box
                        key={title}
                        {...cell}
                        as="th"
                        borderColor="$border"
                        color="$text"
                        scope="col"
                        typography="body700"
                      >
                        {title}
                      </Box>
                    ))}
                    <Box
                      {...cell}
                      aria-label={text.actions}
                      as="th"
                      borderColor="$border"
                      scope="col"
                      w="72px"
                    />
                  </Box>
                </thead>
                <tbody>
                  {addresses.map((address) => (
                    <Box key={address.range} as="tr" h="56px">
                      <Box
                        {...cell}
                        as="td"
                        color="$title"
                        overflowWrap="anywhere"
                        typography="body600"
                      >
                        {address.range}
                      </Box>
                      <Box
                        {...cell}
                        as="td"
                        color="$text"
                        overflowWrap="anywhere"
                        typography="body"
                      >
                        {address.note}
                      </Box>
                      <Box {...cell} as="td">
                        <Flex>{deleteButton(address)}</Flex>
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
              {addresses.map((address) => (
                <Flex
                  key={address.range}
                  as="li"
                  border="solid 1px $borderLight"
                  borderRadius="12px"
                  gap="12px"
                  p="16px"
                >
                  <VStack flex="1" gap="6px" justifyContent="center" minW="0">
                    <Text
                      color="$title"
                      overflowWrap="anywhere"
                      typography="body600"
                    >
                      {address.range}
                    </Text>
                    {address.note && (
                      <Text
                        color="$caption"
                        overflowWrap="anywhere"
                        typography="caption"
                      >
                        {`${text.note} ${address.note}`}
                      </Text>
                    )}
                  </VStack>
                  {deleteButton(address)}
                </Flex>
              ))}
            </VStack>
          </>
        )}

        <Flex
          alignItems={['stretch', 'flex-start']}
          flexDirection={['column', 'row']}
          gap="8px"
        >
          <VStack flex={['none', '1']} gap="8px" minW="0">
            <TextInput
              aria-describedby={mistake && `${NEW_ADDRESS}-error`}
              aria-label={text.range}
              autoCapitalize="none"
              autoComplete="off"
              id={NEW_ADDRESS}
              invalid={refused}
              onChange={({ currentTarget }) =>
                onEntry({ ...entry, range: currentTarget.value })
              }
              onKeyDown={addOnEnter}
              placeholder={text.placeholder}
              spellCheck={false}
              value={entry.range}
            />
            {refused && error}
          </VStack>
          <Box flex={['none', '1']} minW="0">
            <TextInput
              aria-label={text.note}
              autoComplete="off"
              maxLength={MOST_NOTE_CHARACTERS}
              onChange={({ currentTarget }) =>
                onEntry({ ...entry, note: currentTarget.value })
              }
              onKeyDown={addOnEnter}
              placeholder={text.note}
              value={entry.note}
            />
          </Box>
          <Flex selectors={{ '& > button': { flex: ['1', '0 0 auto'] } }}>
            <Button
              icon={
                <Flex color="$caption">
                  <PlusIcon aria-hidden="true" size={20} />
                </Flex>
              }
              onClick={onAdd}
              variant="secondary"
            >
              {text.add}
            </Button>
          </Flex>
        </Flex>
        {!refused && error}
      </Fold>
    </Card>
  )
}
