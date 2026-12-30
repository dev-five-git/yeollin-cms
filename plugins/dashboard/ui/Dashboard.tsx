'use client'

import { Center, Flex, Grid, Text, VStack } from '@devup-ui/react'
import { GearSixIcon } from '@phosphor-icons/react/dist/ssr/GearSix'
import { PuzzlePieceIcon } from '@phosphor-icons/react/dist/ssr/PuzzlePiece'
import { useQuery } from '@tanstack/react-query'
import { useRouter } from 'next/navigation'

import { Button } from '@/components/common/Button'
import { PageAction, PageBody } from '@/components/layout/PageBody'
import { useLocale } from '@/lib/locale'
import { isAdminOnly, type Menu } from '@/lib/menu'
import { useCurrentUser } from '@/lib/session'

import {
  DashboardError,
  dashboardQuery,
  isOutside,
  type ShownShortcut,
} from './api'
import { ChartWidget } from './ChartWidget'
import { dashboardText } from './dashboard-text'
import { NumberWidget } from './NumberWidget'
import { ShortcutsWidget } from './ShortcutsWidget'
import { WidgetFailure } from './WidgetFailure'

const SETTINGS = '/dashboard/settings'

const leadsToAdminPage = (menu: Menu, { address }: ShownShortcut) =>
  !isOutside(address) &&
  isAdminOnly(
    menu,
    // Without the query and a closing slash, as the menu has it.
    new URL(address, 'https://admin').pathname.replace(/(?<=.)\/+$/, ''),
  )

/** Figma: DB-01 (10:6801). */
export function Dashboard({ menu }: { menu: Menu }) {
  const locale = useLocale()
  const text = dashboardText(locale)
  const router = useRouter()
  const isAdmin = useCurrentUser()?.role === 'admin'
  const { data, error, refetch } = useQuery(dashboardQuery)
  // An application may be built without the dashboard plugin.
  const absent = error instanceof DashboardError && error.status === 404
  // Do not offer standard administrators a page that would refuse them.
  const shortcuts = data?.shortcuts.filter(
    (shortcut) => isAdmin || !leadsToAdminPage(menu, shortcut),
  )
  const widgets = data?.widgets.filter(
    (widget) => widget.kind !== 'shortcuts' || shortcuts?.length,
  )
  const empty = absent || (widgets && !widgets.length)

  return (
    <PageBody
      action={
        isAdmin &&
        !empty && (
          <PageAction
            icon={<GearSixIcon aria-hidden="true" size={20} />}
            label={text.settings}
            onClick={() => router.push(SETTINGS)}
          />
        )
      }
      title={text.title}
    >
      {error && !data && !absent && (
        <VStack
          bg="$containerBackground"
          border="solid 1px $borderLight"
          borderRadius="12px"
          gap="16px"
          p={['16px', '24px']}
        >
          <WidgetFailure
            onRetry={() => void refetch()}
            text={text}
            title={text.title}
          />
        </VStack>
      )}
      {empty && (
        <VStack
          alignItems="center"
          bg="$containerBackground"
          border="solid 1px $borderLight"
          borderRadius="12px"
          gap="16px"
          px="24px"
          py="64px"
          textAlign="center"
        >
          <Center
            aria-hidden="true"
            bg="$gray100"
            borderRadius="24px"
            boxSize="48px"
            color="$caption"
          >
            <PuzzlePieceIcon size={24} />
          </Center>
          <Text color="$title" typography="bodyLg600" wordBreak="keep-all">
            {text.none}
          </Text>
          {isAdmin && !absent && (
            <Button
              icon={
                <Flex color="$caption">
                  <GearSixIcon aria-hidden="true" size={20} />
                </Flex>
              }
              onClick={() => router.push(SETTINGS)}
              variant="secondary"
            >
              {text.settings}
            </Button>
          )}
        </VStack>
      )}
      {widgets && shortcuts && !empty && (
        <Grid
          columnGap={['8px', '20px']}
          gridTemplateColumns={[
            'repeat(2, minmax(0, 1fr))',
            null,
            'repeat(4, minmax(0, 1fr))',
          ]}
          rowGap={['8px', '24px']}
        >
          {widgets.map((widget) => {
            if (widget.kind === 'shortcuts') {
              return (
                <ShortcutsWidget
                  key={widget.id}
                  editable={isAdmin}
                  locale={locale}
                  shortcuts={shortcuts}
                  text={text}
                />
              )
            }
            const Widget = widget.kind === 'chart' ? ChartWidget : NumberWidget
            return (
              <Widget
                key={widget.id}
                locale={locale}
                text={text}
                widget={widget}
              />
            )
          })}
        </Grid>
      )}
    </PageBody>
  )
}
