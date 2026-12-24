'use client'

import { Tooltip } from '@devup-ui/components'
import { Box, Flex, Text, VStack } from '@devup-ui/react'
import { ArrowCounterClockwiseIcon } from '@phosphor-icons/react/dist/ssr/ArrowCounterClockwise'
import { DotsThreeVerticalIcon } from '@phosphor-icons/react/dist/ssr/DotsThreeVertical'
import { PlusIcon } from '@phosphor-icons/react/dist/ssr/Plus'
import { ShieldCheckIcon } from '@phosphor-icons/react/dist/ssr/ShieldCheck'
import { TrashIcon } from '@phosphor-icons/react/dist/ssr/Trash'
import { UsersIcon } from '@phosphor-icons/react/dist/ssr/Users'
import { WifiSlashIcon } from '@phosphor-icons/react/dist/ssr/WifiSlash'
import { useQuery } from '@tanstack/react-query'
import { useState } from 'react'

import { ActionMenu } from '@/components/common/ActionMenu'
import { Badge } from '@/components/common/Badge'
import { Button } from '@/components/common/Button'
import { IconButton } from '@/components/common/IconButton'
import { SelectField } from '@/components/common/SelectField'
import { Skeleton } from '@/components/common/Skeleton'
import { PageBody } from '@/components/layout/PageBody'
import { listText } from '@/components/list/list-text'
import { ListMessage } from '@/components/list/ListMessage'
import { timeAt } from '@/lib/days'
import { useLocale } from '@/lib/locale'
import { useCurrentUser } from '@/lib/session'
import { siteQuery } from '@/lib/site'
import { showToast } from '@/lib/toast'

import {
  type Administrator,
  AdministratorError,
  administratorsQuery,
  changeRole,
  deleteAdministrator,
  resetPassword,
  resetTwoStep,
  type Role,
  type TemporaryPassword,
} from './administrators-api'
import { administratorsText } from './administrators-text'
import { type Change, ConfirmChange } from './ConfirmChange'
import { CreateAccount } from './CreateAccount'
import { TemporaryPasswordNote } from './TemporaryPasswordNote'

const cell = {
  borderBottom: 'solid 1px $borderLight',
  px: '16px',
  py: '8px',
  textAlign: 'left',
} as const

const nameOf = ({ name, username }: Administrator) => name ?? username

/** Who may use the admin. Figma: SE-01 (10:39685). */
export function Administrators() {
  const locale = useLocale()
  const text = administratorsText(locale)
  const words = listText(locale)
  const me = useCurrentUser()
  const timeZone = useQuery(siteQuery).data?.timeZone ?? 'Asia/Seoul'
  const { data, dataUpdatedAt, error, refetch } = useQuery(administratorsQuery)
  const [creating, setCreating] = useState(false)
  const [change, setChange] = useState<Change | null>(null)
  const [busy, setBusy] = useState(false)
  const [told, setTold] = useState<TemporaryPassword | null>(null)

  const isMe = ({ username }: Administrator) => username === me?.username
  const accounts = data?.toSorted((a, b) => Number(isMe(b)) - Number(isMe(a)))
  const alone = data?.filter(({ role }) => role === 'admin').length === 1

  const apply = async () => {
    if (!change || busy) return
    const { account, kind } = change
    setBusy(true)
    try {
      if (kind === 'password') {
        setTold(await resetPassword(account.id))
      } else {
        if (kind === 'role') await changeRole(account.id, change.role)
        else if (kind === 'otp') await resetTwoStep(account.id)
        else await remove(account.id)
        showToast(text[kind].done)
      }
      setChange(null)
    } catch (cause) {
      showToast(
        cause instanceof AdministratorError &&
          cause.code === 'LAST_ADMINISTRATOR'
          ? text.lastAdministrator
          : text[kind].failed,
        'error',
      )
    }
    setBusy(false)
    void refetch()
  }

  const addButton = (
    <Button
      icon={<PlusIcon aria-hidden="true" size={20} />}
      onClick={() => setCreating(true)}
    >
      {text.add}
    </Button>
  )

  const lastSignIn = (account: Administrator) => {
    const { lastSignInAt, temporaryPasswordUntil } = account
    if (lastSignInAt) return timeAt(lastSignInAt, timeZone)
    // Nobody can have signed in without replacing the temporary password. The
    // others did so before the server kept the time.
    return temporaryPasswordUntil ? text.never : text.unknown
  }
  const temporary = ({ temporaryPasswordUntil: until }: Administrator) => {
    if (!until) return null
    const expired = Date.parse(until) < dataUpdatedAt
    const date = new Intl.DateTimeFormat(locale, {
      day: 'numeric',
      month: 'long',
      timeZone,
    })
    return (
      <Text
        as="span"
        color={expired ? '$error' : '$caption'}
        typography="caption"
        wordBreak="keep-all"
      >
        {expired
          ? text.temporary.expired
          : text.temporary.until(date.format(new Date(until)))}
      </Text>
    )
  }
  const nameLabel = (account: Administrator) => (
    <Text color="$title" overflowWrap="anywhere" typography="body600">
      {isMe(account) ? text.me(nameOf(account)) : nameOf(account)}
    </Text>
  )
  const twoStep = (
    { otpEnabled }: Administrator,
    said = (state: string) => state,
  ) => (
    <Badge tone={otpEnabled ? 'success' : 'neutral'}>
      {said(otpEnabled ? text.twoStep.on : text.twoStep.off)}
    </Badge>
  )
  const english = locale === 'en'
  const roleSelect = (account: Administrator) => {
    const own = isMe(account)
    const select = (
      // The names of the roles are longer in English.
      <Box w={english ? '204px' : '140px'}>
        <SelectField
          disabled={own}
          hideLabel
          id={`role-${account.id}`}
          label={text.role.of(nameOf(account))}
          onChange={(role) =>
            setChange({ account, kind: 'role', role: role as Role })
          }
          options={(['admin', 'user'] as const).map((role) => ({
            label: text.roles[role],
            value: role,
          }))}
          value={account.role}
        />
      </Box>
    )
    if (!own) return select
    return (
      <Tooltip content={alone ? text.lastAdministrator : text.ownRole}>
        {select}
      </Tooltip>
    )
  }
  const resetButton = (account: Administrator) => (
    <Button
      aria-label={text.password.of(nameOf(account))}
      onClick={() => setChange({ account, kind: 'password' })}
      size="sm"
      variant="secondary"
    >
      {text.password.open}
    </Button>
  )
  const menu = (account: Administrator, place: 'card' | 'row') => {
    const label = text.menuOf(nameOf(account))
    const actions = [
      {
        disabled: !account.otpEnabled,
        icon: <ShieldCheckIcon size={16} />,
        label: text.otp.open,
        onSelect: () => setChange({ account, kind: 'otp' }),
      },
      {
        danger: true,
        icon: <TrashIcon size={16} />,
        label: text.delete.confirm,
        onSelect: () => setChange({ account, kind: 'delete' }),
        separated: true,
      },
    ]
    return (
      <ActionMenu
        actions={actions}
        id={`administrator-${place}-${account.id}`}
        label={label}
        large={false}
        mobileActions={[
          {
            icon: <UsersIcon size={16} />,
            label: text.role.open,
            onSelect: () =>
              setChange({
                account,
                kind: 'role',
                role: account.role === 'admin' ? 'user' : 'admin',
              }),
          },
          ...actions,
        ]}
        width={220}
      >
        {(trigger) => (
          <IconButton {...trigger} aria-label={label}>
            <DotsThreeVerticalIcon aria-hidden="true" size={20} />
          </IconButton>
        )}
      </ActionMenu>
    )
  }

  const total = (typography: 'body' | 'caption') => (
    <Text color="$caption" typography={typography}>
      {text.total(accounts?.length ?? 0)}
    </Text>
  )
  // The second width is for screens with room for the design's.
  const heads = [
    { title: text.columns.person, widths: ['auto', 'auto'] },
    {
      title: text.columns.role,
      widths: english ? ['236px', '236px'] : ['172px', '180px'],
    },
    { title: text.columns.twoStep, widths: ['120px', '140px'] },
    { title: text.columns.lastSignIn, widths: ['168px', '180px'] },
  ]

  return (
    <PageBody action={addButton} title={text.title}>
      <VStack gap={['12px', '24px']}>
        {accounts && (
          <Flex display={['flex', 'none']} justifyContent="flex-end">
            {total('caption')}
          </Flex>
        )}
        {error && !data ? (
          <Box
            bg="$containerBackground"
            border="solid 1px $borderLight"
            borderRadius="12px"
          >
            <ListMessage
              failed
              icon={<WifiSlashIcon size={24} />}
              title={words.failed}
            >
              <Button
                icon={
                  <ArrowCounterClockwiseIcon aria-hidden="true" size={20} />
                }
                onClick={() => void refetch()}
                variant="secondary"
              >
                {words.retry}
              </Button>
            </ListMessage>
          </Box>
        ) : (
          <Box
            aria-busy={!accounts}
            aria-label={accounts ? undefined : words.loading}
          >
            <Box
              bg="$containerBackground"
              border="solid 1px $borderLight"
              borderRadius="12px"
              display={['none', 'block']}
              overflowX="auto"
            >
              <Box
                aria-label={text.title}
                as="table"
                borderCollapse="collapse"
                minW={english ? '900px' : '820px'}
                selectors={{ '& tbody tr:last-child td': { borderBottom: 0 } }}
                tableLayout="fixed"
                w="100%"
              >
                <thead>
                  <Box as="tr" bg="$gray100" h="48px">
                    {heads.map((head) => (
                      <Box
                        key={head.title}
                        {...cell}
                        as="th"
                        borderColor="$border"
                        color="$text"
                        scope="col"
                        styleVars={{
                          narrow: head.widths[0],
                          wide: head.widths[1],
                        }}
                        typography="body700"
                        w={['var(--narrow)', null, null, 'var(--wide)']}
                      >
                        {head.title}
                      </Box>
                    ))}
                    <Box
                      {...cell}
                      aria-label={text.actions}
                      as="th"
                      borderColor="$border"
                      scope="col"
                      w={['200px', null, null, '240px']}
                    />
                  </Box>
                </thead>
                <tbody>
                  {!accounts &&
                    [0, 1, 2].map((row) => (
                      <Box key={row} as="tr" h="57px">
                        <Box {...cell} as="td" colSpan={5}>
                          <Skeleton height="12px" width="320px" />
                        </Box>
                      </Box>
                    ))}
                  {accounts?.map((account) => (
                    <Box key={account.id} as="tr" h="57px">
                      <Box {...cell} as="td">
                        <VStack>
                          {nameLabel(account)}
                          {account.name && (
                            <Text
                              color="$caption"
                              overflowWrap="anywhere"
                              typography="caption"
                            >
                              {account.username}
                            </Text>
                          )}
                        </VStack>
                      </Box>
                      <Box {...cell} as="td">
                        {roleSelect(account)}
                      </Box>
                      <Box {...cell} as="td">
                        <Flex>{twoStep(account)}</Flex>
                      </Box>
                      <Box {...cell} as="td">
                        <VStack>
                          <Text color="$text" typography="body">
                            {lastSignIn(account)}
                          </Text>
                          {temporary(account)}
                        </VStack>
                      </Box>
                      <Box {...cell} as="td">
                        {!isMe(account) && (
                          <Flex
                            alignItems="center"
                            gap="4px"
                            justifyContent="flex-end"
                          >
                            {resetButton(account)}
                            {menu(account, 'row')}
                          </Flex>
                        )}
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
              {!accounts &&
                [0, 1, 2].map((row) => (
                  <Box key={row} as="li" h="182px">
                    <Skeleton height="100%" width="100%" />
                  </Box>
                ))}
              {accounts?.map((account) => (
                <Flex
                  key={account.id}
                  as="li"
                  bg="$containerBackground"
                  border="solid 1px $borderLight"
                  borderRadius="12px"
                  gap="12px"
                  p="16px"
                >
                  <VStack flex="1" gap="6px" minW="0">
                    {nameLabel(account)}
                    <VStack>
                      <Text
                        color="$caption"
                        overflowWrap="anywhere"
                        typography="caption"
                      >
                        {account.name && `${account.username} · `}
                        {text.roles[account.role]}
                      </Text>
                      <Text color="$caption" typography="caption">
                        {account.lastSignInAt || !account.temporaryPasswordUntil
                          ? text.lastSignIn(lastSignIn(account))
                          : lastSignIn(account)}
                        {account.temporaryPasswordUntil && ' · '}
                        {temporary(account)}
                      </Text>
                    </VStack>
                    <Flex>{twoStep(account, text.twoStep.said)}</Flex>
                    {!isMe(account) && (
                      <Flex pt="4px">{resetButton(account)}</Flex>
                    )}
                  </VStack>
                  {!isMe(account) && menu(account, 'card')}
                </Flex>
              ))}
            </VStack>
          </Box>
        )}
        {accounts && <Flex display={['none', 'flex']}>{total('body')}</Flex>}
      </VStack>
      {creating && (
        <CreateAccount
          onClose={() => setCreating(false)}
          onCreated={(created) => {
            setCreating(false)
            setTold(created)
            void refetch()
          }}
          text={text}
        />
      )}
      {change && (
        <ConfirmChange
          busy={busy}
          change={change}
          onClose={() => setChange(null)}
          onConfirm={() => void apply()}
          otpRequired={me?.otpRequired ?? false}
          text={text}
        />
      )}
      {told && (
        <TemporaryPasswordNote
          onClose={() => setTold(null)}
          text={text}
          told={told}
        />
      )}
    </PageBody>
  )
}

/** Someone else may have been faster. */
async function remove(id: number) {
  try {
    await deleteAdministrator(id)
  } catch (cause) {
    if (!(cause instanceof AdministratorError && cause.status === 404)) {
      throw cause
    }
  }
}
