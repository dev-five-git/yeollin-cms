'use client'

import { Box, Center, Flex, Text, VStack } from '@devup-ui/react'
import { PlusIcon } from '@phosphor-icons/react/dist/ssr/Plus'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { useState } from 'react'

import { Alert } from '@/components/common/Alert'
import { Badge } from '@/components/common/Badge'
import { BottomBar } from '@/components/common/BottomBar'
import { Button } from '@/components/common/Button'
import { Card } from '@/components/common/Card'
import { LeaveGuard } from '@/components/common/LeaveGuard'
import { Skeleton } from '@/components/common/Skeleton'
import { usePlugins } from '@/components/layout/build-context'
import { PageBody } from '@/components/layout/PageBody'
import { savedNotice } from '@/components/settings/saved-notice'
import { type Locale, useLocale } from '@/lib/locale'
import { titleOf } from '@/lib/plugins'
import { showToast } from '@/lib/toast'

import {
  type ArrangedShortcut,
  type ArrangedWidget,
  type Arrangement,
  arrangementQuery,
  dashboardQuery,
  isOutside,
  saveArrangement,
  type Shortcut,
} from './api'
import { ArrangeList } from './ArrangeList'
import { type DashboardText, dashboardText } from './dashboard-text'
import { ShortcutForm } from './ShortcutForm'
import { WidgetFailure } from './WidgetFailure'

const MAX_SHORTCUTS = 50

interface Draft extends Arrangement {
  /** What was changed, whatever others save in the meantime. */
  opened: Arrangement
}

const moved = <T,>(list: T[], from: number, to: number) => {
  const next = [...list]
  next.splice(to, 0, ...next.splice(from, 1))
  return next
}

/** The server keeps it, so that two people can change different shortcuts. */
const newId = () => Math.random().toString(36).slice(2, 10)

const shownAt = <T extends { shown: boolean }>(
  list: T[],
  index: number,
  shown: boolean,
) => list.map((item, at) => (at === index ? { ...item, shown } : item))

/** Which widgets and shortcuts show, and in which order. Figma: DB-02 (133:34310). */
export function DashboardSettings() {
  const locale = useLocale()
  const text = dashboardText(locale)
  const setup = text.setup
  const client = useQueryClient()
  const { data, isError, refetch } = useQuery(arrangementQuery)
  // Nothing until someone changes something.
  const [draft, setDraft] = useState<Draft | null>(null)
  const [saving, setSaving] = useState(false)
  const [form, setForm] = useState<{ row?: Shortcut } | null>(null)
  const plugins = usePlugins()
  const pluginOf = ({ plugin }: ArrangedWidget) => {
    const known = plugins.find(({ name }) => name === plugin)
    return known ? titleOf(known, locale) : plugin
  }
  const current = draft ?? (data && { ...data, opened: data })

  const save = async () => {
    if (!current || saving) return
    setSaving(true)
    try {
      const others = await saveArrangement(current.opened, current)
      // Every query of the dashboard starts with this key.
      await client.invalidateQueries({ queryKey: dashboardQuery.queryKey })
      setDraft(null)
      showToast(savedNotice(locale, others))
    } catch {
      showToast(setup.failed, 'error')
    }
    setSaving(false)
  }

  const change = (next: Partial<Draft>) => {
    if (current) setDraft({ ...current, ...next })
  }

  const saveButton = (
    <Button
      aria-busy={saving}
      disabled={!current || saving}
      onClick={() => void save()}
    >
      {setup.save}
    </Button>
  )

  return (
    <PageBody
      action={<Box display={['none', 'block']}>{saveButton}</Box>}
      back={{ href: '/', label: text.back }}
      narrow
      title={text.settings}
    >
      {draft && <LeaveGuard />}
      {isError && !current ? (
        <Card title={setup.widgets}>
          <WidgetFailure
            onRetry={() => void refetch()}
            text={text}
            title={text.settings}
          />
        </Card>
      ) : (
        <VStack gap="16px">
          <Card description={setup.widgetsHelp} title={setup.widgets}>
            {current ? (
              <>
                <NewWidgets
                  pluginOf={pluginOf}
                  text={text}
                  titleOf={(widget) => widget.title[locale]}
                  widgets={current.widgets}
                />
                <ArrangeList
                  columns={[
                    { label: setup.plugin, width: 140 },
                    { label: setup.kind, width: 120 },
                  ]}
                  nameLabel={setup.widget}
                  onMove={(from, to) =>
                    change({ widgets: moved(current.widgets, from, to) })
                  }
                  onShow={(index, shown) =>
                    change({ widgets: shownAt(current.widgets, index, shown) })
                  }
                  rows={current.widgets.map((widget) => {
                    const plugin = pluginOf(widget)
                    const kind = text.kinds[widget.kind]
                    return {
                      cells: [
                        <Text key="plugin" color="$text" typography="body">
                          {plugin}
                        </Text>,
                        <Flex key="kind">
                          <Badge>{kind}</Badge>
                        </Flex>,
                      ],
                      key: widget.id,
                      name: widget.title[locale],
                      new: widget.new,
                      shown: widget.shown,
                      summary: `${setup.plugin} ${plugin}`,
                      tag: kind,
                    }
                  })}
                  text={setup}
                  title={setup.widgets}
                />
              </>
            ) : (
              <Skeleton height="272px" width="100%" />
            )}
          </Card>
          <Card
            aside={
              <Button
                disabled={!current}
                icon={<PlusIcon aria-hidden="true" size={16} />}
                id="add-shortcut"
                onClick={() =>
                  current &&
                  current.shortcuts.filter(({ offered }) => !offered).length >=
                    MAX_SHORTCUTS
                    ? showToast(setup.tooMany, 'error')
                    : setForm({})
                }
                size="sm"
                variant="secondary"
              >
                {setup.addTitle}
              </Button>
            }
            description={[
              setup.shortcutsHelp,
              ...(current?.shortcutHelp ?? []).map((help) => help[locale]),
            ].join(' ')}
            title={text.shortcuts}
          >
            {current && (
              <Shortcuts
                change={change}
                draft={current}
                locale={locale}
                onEdit={(row) => setForm({ row })}
                text={text}
              />
            )}
          </Card>
        </VStack>
      )}
      <BottomBar>{saveButton}</BottomBar>
      {form && current && (
        <ShortcutForm
          initial={form.row}
          onClose={() => setForm(null)}
          onDone={(shortcut) => {
            const { row } = form
            change({
              shortcuts: row
                ? current.shortcuts.map((other) =>
                    other.id === row.id ? { ...other, ...shortcut } : other,
                  )
                : [
                    ...current.shortcuts,
                    {
                      ...shortcut,
                      id: newId(),
                      new: false,
                      offered: null,
                      placed: false,
                    },
                  ],
            })
          }}
          text={setup}
        />
      )}
    </PageBody>
  )
}

/** Explains where the widgets of a plugin went that was installed since. */
function NewWidgets({
  pluginOf,
  text,
  titleOf,
  widgets,
}: {
  pluginOf: (widget: ArrangedWidget) => string
  text: DashboardText
  titleOf: (widget: ArrangedWidget) => string
  widgets: ArrangedWidget[]
}) {
  const fresh = widgets.filter((widget) => widget.new)
  if (!fresh.length) return null
  const plugins = [...new Set(fresh.map(pluginOf))]
  // Some widgets of a plugin only appear once there is something to show.
  const known = widgets.some(
    (widget) => widget.placed && plugins.includes(pluginOf(widget)),
  )
  return (
    <Alert
      description={text.setup.newWidgets(
        fresh.filter((widget) => widget.shown).map(titleOf),
        fresh.filter((widget) => !widget.shown).map(titleOf),
      )}
      title={text.setup.newTitle(plugins, fresh.length, known)}
      tone="info"
    />
  )
}

/** Explains the shortcuts that came with something new, such as a board. */
function NewShortcuts({
  locale,
  shortcuts,
  text,
}: {
  locale: Locale
  shortcuts: ArrangedShortcut[]
  text: DashboardText['setup']
}) {
  const offers = shortcuts.flatMap((shortcut) =>
    shortcut.new && shortcut.offered ? [shortcut.offered] : [],
  )
  if (!offers.length) return null
  const [{ kind, owner }] = offers
  return (
    <Alert
      description={text.newShortcutHelp(kind[locale])}
      title={
        offers.length === 1
          ? text.newShortcut(kind[locale], owner[locale])
          : text.newShortcuts(offers.length)
      }
      tone="info"
    />
  )
}

function Shortcuts({
  change,
  draft: { shortcuts, widgets },
  locale,
  onEdit,
  text,
}: {
  change: (next: Partial<Draft>) => void
  draft: Draft
  locale: Locale
  onEdit: (row: Shortcut) => void
  text: DashboardText
}) {
  const setup = text.setup
  if (!shortcuts.length) {
    return (
      <Center
        border="solid 1px $borderLight"
        borderRadius="12px"
        px="16px"
        py="32px"
      >
        <Text color="$caption" typography="body" wordBreak="keep-all">
          {setup.empty}
        </Text>
      </Center>
    )
  }

  const widgetOff = widgets.some(
    (widget) => widget.kind === 'shortcuts' && !widget.shown,
  )
  return (
    <>
      {widgetOff && shortcuts.some((shortcut) => shortcut.shown) && (
        <Alert description={setup.offHelp} title={setup.off} tone="info" />
      )}
      <NewShortcuts locale={locale} shortcuts={shortcuts} text={setup} />
      <ArrangeList
        columns={[
          { label: setup.address, width: 170 },
          // The English words are longer than those of the design.
          { label: setup.opens, width: locale === 'en' ? 124 : 84 },
        ]}
        nameLabel={setup.name}
        onMove={(from, to) => change({ shortcuts: moved(shortcuts, from, to) })}
        onShow={(index, shown) =>
          change({ shortcuts: shownAt(shortcuts, index, shown) })
        }
        rows={shortcuts.map((shortcut) => {
          const opens = isOutside(shortcut.address)
            ? setup.opensOutside
            : setup.opensHere
          const { offered } = shortcut
          const kept = offered ? setup.kept(offered.kind[locale]) : undefined
          return {
            badge: offered?.kind[locale],
            cells: [
              <Text
                key="address"
                color="$caption"
                display="block"
                overflow="hidden"
                textOverflow="ellipsis"
                title={shortcut.address}
                typography="caption"
                whiteSpace="nowrap"
              >
                {shortcut.address}
              </Text>,
              <Text
                key="opens"
                color="$text"
                typography="body"
                whiteSpace="nowrap"
              >
                {opens}
              </Text>,
            ],
            kept,
            key: shortcut.id,
            name: offered?.name[locale] ?? shortcut.name,
            new: shortcut.new,
            shown: shortcut.shown,
            summary: [
              shortcut.address,
              // In the middle of a sentence.
              `${setup.opens} ${opens[0].toLowerCase()}${opens.slice(1)}`,
              ...(kept ? [kept] : []),
            ].join(' · '),
            ...(!offered && {
              onEdit: () => onEdit(shortcut),
              onRemove: () => {
                change({
                  shortcuts: shortcuts.filter(({ id }) => id !== shortcut.id),
                })
                // The button that was pressed is gone.
                document.getElementById('add-shortcut')?.focus()
              },
            }),
          }
        })}
        text={setup}
        title={text.shortcuts}
      />
    </>
  )
}
