'use client'

import { Tooltip } from '@devup-ui/components'
import { Box, Button as Plain, Flex, Text, VStack } from '@devup-ui/react'
import { ArrowDownIcon } from '@phosphor-icons/react/dist/ssr/ArrowDown'
import { ArrowUpIcon } from '@phosphor-icons/react/dist/ssr/ArrowUp'
import { DotsThreeVerticalIcon } from '@phosphor-icons/react/dist/ssr/DotsThreeVertical'
import { PencilSimpleIcon } from '@phosphor-icons/react/dist/ssr/PencilSimple'
import { PlusIcon } from '@phosphor-icons/react/dist/ssr/Plus'
import { TrashIcon } from '@phosphor-icons/react/dist/ssr/Trash'
import { useState } from 'react'

import { ActionMenu } from '@/components/common/ActionMenu'
import { Button } from '@/components/common/Button'
import { Card } from '@/components/common/Card'
import { IconButton } from '@/components/common/IconButton'
import { OffButton } from '@/components/common/OffButton'
import { RadioButton } from '@/components/common/RadioButton'
import { OrderButtons } from '@/components/list/OrderButtons'
import { cell, head, oneLine } from '@/components/list/table'

import { KindEditor } from './KindEditor'
import { type KindDraft, type KindEdits, kindsAfter } from './kinds-draft'
import { type KindSetting, MOST_KINDS } from './settings-api'
import type { SettingsText } from './settings-text'

/** Kinds of members, which are only saved with the page. Figma: 54:29437 and 294:179778. */
export function KindsCard({
  edits,
  kinds,
  onChange,
  text,
}: {
  edits: KindEdits
  /** As they are saved. */
  kinds: KindSetting[]
  onChange: (edits: KindEdits) => void
  text: SettingsText
}) {
  const words = text.kinds
  const rows = kindsAfter(kinds, edits)
  const [editing, setEditing] = useState<'new' | KindDraft>()
  const [last, setLast] = useState(0)

  const move = (index: number, by: -1 | 1) => {
    const order = rows.map(({ id }) => id)
    const [id] = order.splice(index, 1)
    order.splice(index + by, 0, id)
    onChange({ ...edits, order })
  }
  const remove = ({ id, isNew }: KindDraft) => {
    const { [id]: _, ...names } = edits.names
    onChange({
      ...edits,
      added: edits.added.filter((one) => one.id !== id),
      deleted: isNew ? edits.deleted : [...edits.deleted, id],
      names,
    })
  }
  const save = (name: string, slug: string) => {
    if (editing === 'new') {
      setLast(last + 1)
      const id = `new-${last + 1}`
      onChange({
        ...edits,
        added: [...edits.added, { id, name, slug }],
        order: edits.order && [...edits.order, id],
      })
    } else if (editing?.isNew) {
      onChange({
        ...edits,
        added: edits.added.map((one) =>
          one.id === editing.id ? { ...one, name, slug } : one,
        ),
      })
    } else if (editing) {
      const { [editing.id]: _, ...names } = edits.names
      const same = kinds.find(({ id }) => id === editing.id)?.name === name
      onChange({
        ...edits,
        names: same ? names : { ...names, [editing.id]: name },
      })
    }
    setEditing(undefined)
  }
  /** Only the first reason that holds. */
  const keepReason = ({ inUse, isDefault, members }: KindDraft) =>
    members > 0
      ? words.keep.members(members)
      : isDefault
        ? words.keep.default
        : inUse
          ? words.keep.left
          : undefined

  const radio = ({ id, isDefault, name }: KindDraft, place: string) => (
    <RadioButton
      aria-label={words.defaultOf(name)}
      checked={isDefault}
      name={`default-kind-${place}`}
      onChange={() => onChange({ ...edits, chosen: id })}
      value={id}
    />
  )

  const plus = <PlusIcon aria-hidden="true" size={16} />
  return (
    <Card
      aside={
        rows.length < MOST_KINDS ? (
          <Button
            aria-haspopup="dialog"
            icon={plus}
            onClick={() => setEditing('new')}
            size="sm"
            variant="secondary"
          >
            {words.add}
          </Button>
        ) : (
          <OffButton atEnd icon={plus} reason={words.most}>
            {words.add}
          </OffButton>
        )
      }
      description={words.help}
      title={words.title}
    >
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
          minW="640px"
          selectors={{ '& tbody tr:last-child > *': { borderBottom: 0 } }}
          tableLayout="fixed"
          w="100%"
        >
          <thead>
            <Box as="tr" bg="$gray100" h="48px">
              <Box {...head} as="th" scope="col" w="110px">
                {words.columns.order}
              </Box>
              <Box {...head} as="th" scope="col">
                {words.columns.name}
              </Box>
              <Box {...head} as="th" scope="col" w="120px">
                {words.columns.isDefault}
              </Box>
              <Box {...head} as="th" scope="col" w="140px">
                {words.columns.count}
              </Box>
              <Box
                {...head}
                aria-label={words.actions}
                as="th"
                scope="col"
                w="140px"
              />
            </Box>
          </thead>
          <tbody>
            {rows.map((kind, index) => {
              const reason = keepReason(kind)
              return (
                <Box key={kind.id} as="tr" h="56px">
                  <Box {...cell} as="td">
                    <OrderButtons
                      count={rows.length}
                      index={index}
                      name={kind.name}
                      onMove={(by) => move(index, by)}
                      text={words}
                    />
                  </Box>
                  <Box {...cell} as="th" scope="row">
                    <Text
                      {...oneLine}
                      color="$title"
                      display="block"
                      typography="body600"
                    >
                      {kind.name}
                    </Text>
                  </Box>
                  <Box {...cell} as="td">
                    <Flex>{radio(kind, 'row')}</Flex>
                  </Box>
                  <Box {...cell} as="td" color="$text" typography="body">
                    {words.count(kind.members)}
                  </Box>
                  <Box {...cell} as="td">
                    <Flex gap="8px" justifyContent="flex-end">
                      <Button
                        aria-haspopup="dialog"
                        aria-label={`${kind.name} ${words.edit}`}
                        onClick={() => setEditing(kind)}
                        size="sm"
                        variant="secondary"
                      >
                        {words.edit}
                      </Button>
                      {reason ? (
                        <CannotDelete
                          label={`${kind.name} ${words.delete}`}
                          reason={reason}
                        >
                          {words.delete}
                        </CannotDelete>
                      ) : (
                        <Button
                          aria-label={`${kind.name} ${words.delete}`}
                          onClick={() => remove(kind)}
                          size="sm"
                          variant="dangerSecondary"
                        >
                          {words.delete}
                        </Button>
                      )}
                    </Flex>
                  </Box>
                </Box>
              )
            })}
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
        {rows.map((kind, index) => {
          const reason = keepReason(kind)
          const label = words.menuOf(kind.name)
          return (
            <Flex
              key={kind.id}
              as="li"
              border="solid 1px $borderLight"
              borderRadius="12px"
              gap="12px"
              p="16px"
            >
              <VStack flex="1" gap="6px" minW="0">
                <Text
                  color="$title"
                  overflowWrap="anywhere"
                  typography="body600"
                >
                  {kind.name}
                </Text>
                <Text color="$caption" typography="caption">
                  {words.count(kind.members)}
                </Text>
                <Flex
                  alignItems="center"
                  alignSelf="flex-start"
                  as="label"
                  cursor="pointer"
                  gap="8px"
                  // Fingers need more room than the 24px that show.
                  my="-10px"
                  py="10px"
                >
                  {radio(kind, 'card')}
                  <Text color="$text" typography="body">
                    {words.default}
                  </Text>
                </Flex>
              </VStack>
              <ActionMenu
                actions={[]}
                id={`kind-${kind.id}`}
                label={label}
                mobileActions={[
                  ...(index > 0
                    ? [
                        {
                          icon: <ArrowUpIcon size={20} />,
                          label: words.up,
                          onSelect: () => move(index, -1),
                        },
                      ]
                    : []),
                  ...(index < rows.length - 1
                    ? [
                        {
                          icon: <ArrowDownIcon size={20} />,
                          label: words.down,
                          onSelect: () => move(index, 1),
                        },
                      ]
                    : []),
                  {
                    icon: <PencilSimpleIcon size={20} />,
                    label: words.edit,
                    onSelect: () => setEditing(kind),
                    separated: rows.length > 1,
                  },
                  {
                    danger: true,
                    disabled: Boolean(reason),
                    icon: <TrashIcon size={20} />,
                    label: words.delete,
                    note: reason,
                    onSelect: () => remove(kind),
                  },
                ]}
              >
                {(trigger) => (
                  <IconButton {...trigger} aria-label={label}>
                    <DotsThreeVerticalIcon aria-hidden="true" size={20} />
                  </IconButton>
                )}
              </ActionMenu>
            </Flex>
          )
        })}
      </VStack>
      {editing && (
        <KindEditor
          kind={editing === 'new' ? undefined : editing}
          onClose={() => setEditing(undefined)}
          onSave={save}
          others={rows.filter(
            ({ id }) => editing === 'new' || id !== editing.id,
          )}
          text={text}
        />
      )}
    </Card>
  )
}

/** With the reason in a tooltip that also comes up for the keyboard. */
function CannotDelete({
  children,
  label,
  reason,
}: {
  children: string
  label: string
  reason: string
}) {
  return (
    <Tooltip content={reason}>
      <Plain
        _focusVisible={{
          boxShadow: '0 0 0 2px $containerBackground, 0 0 0 4px $primary',
          outline: 'none',
        }}
        alignItems="center"
        aria-disabled="true"
        aria-label={label}
        bg="$errorBg"
        border="solid 1px $borderLight"
        borderRadius="8px"
        color="$gray400"
        cursor="not-allowed"
        display="inline-flex"
        flexShrink={0}
        h="32px"
        px="8px"
        type="button"
        typography="caption600"
        whiteSpace="nowrap"
      >
        {children}
      </Plain>
    </Tooltip>
  )
}
