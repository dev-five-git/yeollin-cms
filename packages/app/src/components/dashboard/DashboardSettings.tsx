'use client'

import { Center, Flex, Text, VStack } from '@devup-ui/react'
import { PlusIcon } from '@phosphor-icons/react/dist/ssr/Plus'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { useState } from 'react'

import { Alert } from '@/components/common/Alert'
import { Badge } from '@/components/common/Badge'
import { Button } from '@/components/common/Button'
import { Card } from '@/components/common/Card'
import { LeaveGuard } from '@/components/common/LeaveGuard'
import { Skeleton } from '@/components/common/Skeleton'
import { PageBody } from '@/components/layout/PageBody'
import {
  type ArrangedWidget,
  type Arrangement,
  arrangementQuery,
  dashboardQuery,
  isOutside,
  saveArrangement,
  type Shortcut,
} from '@/lib/dashboard'
import { useLocale } from '@/lib/locale'
import { showToast } from '@/lib/toast'

import { ArrangeList } from './ArrangeList'
import { type DashboardText, dashboardText } from './dashboard-text'
import { ShortcutForm } from './ShortcutForm'
import { WidgetFailure } from './WidgetFailure'

const MAX_SHORTCUTS = 50

/** A shortcut has no id on the server, so the list on screen gives it one. */
type Row = Shortcut & { key: string }

interface Draft {
  shortcuts: Row[]
  widgets: ArrangedWidget[]
}

const draftOf = ({ shortcuts, widgets }: Arrangement): Draft => ({
  shortcuts: shortcuts.map((shortcut, index) => ({
    ...shortcut,
    key: `saved-${index}`,
  })),
  widgets,
})

const moved = <T,>(list: T[], from: number, to: number) => {
  const next = [...list]
  next.splice(to, 0, ...next.splice(from, 1))
  return next
}

const shownAt = <T extends { shown: boolean }>(
  list: T[],
  index: number,
  shown: boolean,
) => list.map((item, at) => (at === index ? { ...item, shown } : item))

let added = 0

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
  const [form, setForm] = useState<{ row?: Row } | null>(null)
  const current = draft ?? (data && draftOf(data))

  const save = async () => {
    if (!current || saving) return
    setSaving(true)
    try {
      await saveArrangement({
        shortcuts: current.shortcuts.map(({ address, name, shown }) => ({
          address,
          name,
          shown,
        })),
        widgets: current.widgets,
      })
      // Every query of the dashboard starts with this key.
      await client.invalidateQueries({ queryKey: dashboardQuery.queryKey })
      setDraft(null)
      showToast(setup.saved)
    } catch {
      showToast(setup.failed, 'error')
    }
    setSaving(false)
  }

  const change = (next: Partial<Draft>) => {
    if (current) setDraft({ ...current, ...next })
  }

  return (
    <PageBody
      action={
        <Button
          aria-busy={saving}
          disabled={!current || saving}
          onClick={() => void save()}
        >
          {setup.save}
        </Button>
      }
      back={{ href: '/', label: text.back }}
      narrow
      title={text.settings}
    >
      {draft && <LeaveGuard />}
      {isError && !current ? (
        <Card title={setup.widget}>
          <WidgetFailure
            onRetry={() => void refetch()}
            text={text}
            title={text.settings}
          />
        </Card>
      ) : (
        <VStack gap="16px">
          <Card description={setup.widgetsHelp} title={setup.widget}>
            {current ? (
              <>
                <NewWidgets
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
                    const plugin = text.plugins[widget.plugin] ?? widget.plugin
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
                  title={setup.widget}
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
                  current && current.shortcuts.length >= MAX_SHORTCUTS
                    ? showToast(setup.tooMany, 'error')
                    : setForm({})
                }
                size="sm"
                variant="secondary"
              >
                {setup.addTitle}
              </Button>
            }
            description={setup.shortcutsHelp}
            title={text.shortcuts}
          >
            {current && (
              <Shortcuts
                change={change}
                draft={current}
                onEdit={(row) => setForm({ row })}
                text={text}
              />
            )}
          </Card>
        </VStack>
      )}
      {form && current && (
        <ShortcutForm
          initial={form.row}
          onClose={() => setForm(null)}
          onDone={(shortcut) => {
            const { row } = form
            change({
              shortcuts: row
                ? current.shortcuts.map((other) =>
                    other.key === row.key
                      ? { ...shortcut, key: row.key }
                      : other,
                  )
                : [
                    ...current.shortcuts,
                    { ...shortcut, key: `added-${(added += 1)}` },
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
  text,
  titleOf,
  widgets,
}: {
  text: DashboardText
  titleOf: (widget: ArrangedWidget) => string
  widgets: ArrangedWidget[]
}) {
  const fresh = widgets.filter((widget) => widget.new)
  if (!fresh.length) return null
  const plugins = [...new Set(fresh.map((widget) => widget.plugin))]
  return (
    <Alert
      description={text.setup.newWidgets(
        fresh.filter((widget) => widget.shown).map(titleOf),
        fresh.filter((widget) => !widget.shown).map(titleOf),
      )}
      title={text.setup.newTitle(
        plugins.map((plugin) => text.plugins[plugin] ?? plugin),
        fresh.length,
      )}
      tone="info"
    />
  )
}

function Shortcuts({
  change,
  draft: { shortcuts, widgets },
  onEdit,
  text,
}: {
  change: (next: Partial<Draft>) => void
  draft: Draft
  onEdit: (row: Row) => void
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
      <ArrangeList
        columns={[
          { label: setup.address, width: 200 },
          { label: setup.opens, width: 112 },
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
          return {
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
            key: shortcut.key,
            name: shortcut.name,
            onEdit: () => onEdit(shortcut),
            onRemove: () => {
              change({
                shortcuts: shortcuts.filter(({ key }) => key !== shortcut.key),
              })
              // The button that was pressed is gone.
              document.getElementById('add-shortcut')?.focus()
            },
            shown: shortcut.shown,
            summary: `${shortcut.address} · ${setup.opens} ${opens}`,
          }
        })}
        text={setup}
        title={text.shortcuts}
      />
    </>
  )
}
