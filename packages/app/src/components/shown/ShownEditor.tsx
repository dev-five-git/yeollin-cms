'use client'

import { useQuery } from '@tanstack/react-query'
import { type ReactNode, useState } from 'react'

import { Alert } from '@/components/common/Alert'
import { Badge } from '@/components/common/Badge'
import { Button } from '@/components/common/Button'
import type { Difference } from '@/components/content/ConflictCompare'
import {
  type Editing,
  EntryEditor,
  type EntryKind,
  type Errors,
  type FieldsProps,
  type SharedProps,
} from '@/components/entry/EntryEditor'
import { ContentRequestError } from '@/lib/content'
import { todayAt } from '@/lib/days'
import { siteQuery } from '@/lib/site'
import { showToast } from '@/lib/toast'

import { SaveAndShow } from './SaveAndShow'
import { ShowingCard } from './ShowingCard'
import { canShowAgain, type Days, SHOWING_TONES, type ShownItem } from './shown'
import type { ShownText } from './shown-text'
import { ShownNotice } from './ShownNotice'
import { StopShowing } from './StopShowing'

/** A kind of thing that a site shows for some days. */
export interface ShownKind<
  Item extends ShownItem,
  Written extends object,
  Shared extends Days,
> extends Omit<
  EntryKind<Item, Written, Shared>,
  | 'atOnce'
  | 'begin'
  | 'failure'
  | 'isShown'
  | 'placeOf'
  | 'settles'
  | 'text'
  | 'wrong'
> {
  /** What a new one has to begin with, besides its days. */
  begin: Omit<Shared, keyof Days>
  /** Everything that two people can have different, but the days. */
  differences: EntryKind<Item, Written, Shared>['differences']
  text: ShownText
  /** Something that people have to know about what is saved. */
  warning?: (
    saved: Written,
    item: Item,
  ) => { description: string; title: string } | undefined
  wrongShared?: (shared: Shared) => Errors
}

/** Writes one of them in every language. Figma: CT-10 (10:31273), CT-12 (10:32432). */
export function ShownEditor<
  Item extends ShownItem,
  Written extends object,
  Shared extends Days,
>({
  afterDays,
  beforeDays,
  kind,
  ...props
}: {
  /** In the card with the days, below them. */
  afterDays?: (props: SharedProps<Shared>) => ReactNode
  /** The same above them. */
  beforeDays?: (props: SharedProps<Shared>) => ReactNode
  fields: (props: FieldsProps<Written>) => ReactNode
  /** Null for a new one. */
  id: string | null
  kind: ShownKind<Item, Written, Shared>
  /** To begin with, if it is one of the others. */
  language: string | null
  listAddress: string
  onClose: () => void
  /** What a translation begins with while the item is new itself. */
  translate: (written: Written) => Written
}) {
  const { request, text } = kind
  const timeZone = useQuery(siteQuery).data?.timeZone ?? 'Asia/Seoul'
  const today = todayAt(timeZone)
  const [asking, setAsking] = useState<'show' | 'stop' | null>(null)

  const period = ({ endsOn, startsOn }: Days) =>
    `${startsOn || today} ~ ${endsOn || text.period.stays}`
  const entry: EntryKind<Item, Written, Shared> = {
    ...kind,
    atOnce: ({ showing, stopped }) => ({ showing, stopped }) as Partial<Item>,
    begin: { ...kind.begin, endsOn: '', startsOn: today } as Shared,
    differences: (mine, latest): Difference[] => [
      ...kind.differences(mine, latest),
      {
        label: text.period.label,
        latest: period(latest.shared),
        mine: period(mine.shared),
        part: 'options',
      },
    ],
    failure: (code) =>
      code === 'END_TOO_EARLY'
        ? { errors: { endsOn: text.period.error } }
        : undefined,
    isShown: ({ showing }) => showing === 'shown',
    // The first day is in the same field, and it is not what is wrong.
    placeOf: { endsOn: 'lastDay' },
    settles: (next) => ('startsOn' in next ? ['endsOn'] : []),
    wrong: (written, shared) => ({
      ...kind.wrongIn(written, true),
      ...(shared.endsOn &&
        shared.endsOn < (shared.startsOn || today) && {
          endsOn: text.period.error,
        }),
      ...kind.wrongShared?.(shared),
    }),
  }

  const shownAgain = ({ showing }: Item) =>
    text.shownAgain[showing === 'planned' ? 'planned' : 'now']
  /**
   * The site gets what was saved last, and that may not be what is on the screen. So
   * whoever has changed something saves it with the same press.
   */
  const showAgain = ({
    apply,
    check,
    dirty,
    refuse,
    values: { endsOn },
  }: Editing<Item, Shared>) => {
    if (!dirty) {
      void apply(['/show', 'POST'], shownAgain, text.showAgainFailed)
    } else if (endsOn && endsOn < today) refuse({ endsOn: text.period.past })
    else if (check()) setAsking('show')
  }
  /** Shows again what has just been saved. True if the site has it. */
  const showSaved =
    ({ explain, readNotice, show }: Editing<Item, Shared>) =>
    async (saved: Item) => {
      try {
        const { showing } = await request<Item>(`/${saved.id}/show`, 'POST')
        showToast(
          text.saveAndShow.done[showing === 'planned' ? 'planned' : 'now'],
        )
        return true
      } catch (cause) {
        if (cause instanceof ContentRequestError && cause.status === 409) {
          // Its last day has ended in the meantime.
          show(await request<Item>(`/${saved.id}`))
          readNotice()
        } else if (!(await explain(cause))) {
          showToast(text.showAgainFailed, 'error')
        }
        return false
      }
    }

  return (
    <EntryEditor
      {...props}
      above={(saved, written) => {
        const warning = kind.warning?.(written, saved)
        return (
          <>
            <ShownNotice
              id={kind.id}
              item={saved}
              text={text}
              timeZone={timeZone}
              today={today}
            />
            {warning && <Alert {...warning} tone="warning" />}
          </>
        )
      }}
      badge={({ showing }) => (
        <Badge tone={SHOWING_TONES[showing]}>{text.showing[showing]}</Badge>
      )}
      buttons={(editing) => {
        const { busy } = editing
        if (editing.item?.showing === 'shown') {
          return (
            <Button
              disabled={busy}
              onClick={() => setAsking('stop')}
              variant="secondary"
            >
              {text.stop}
            </Button>
          )
        }
        return (
          editing.item &&
          canShowAgain(editing.item, today) && (
            <Button
              disabled={busy}
              onClick={() => showAgain(editing)}
              variant="secondary"
            >
              {text.showAgain}
            </Button>
          )
        )
      }}
      dialogs={(editing) => (
        <>
          {asking === 'stop' && (
            <StopShowing
              busy={editing.busy}
              onClose={() => setAsking(null)}
              onConfirm={() =>
                void editing
                  .apply(['/stop', 'POST'], () => text.stopped, text.stopFailed)
                  .then(() => setAsking(null))
              }
              text={text}
            />
          )}
          {asking === 'show' && (
            <SaveAndShow
              onClose={() => setAsking(null)}
              onConfirm={() => {
                setAsking(null)
                editing.save(showSaved(editing))
              }}
              planned={editing.values.startsOn > today}
              text={text}
            />
          )}
        </>
      )}
      kind={entry}
      shared={(shared, item) => {
        const { endsOn, startsOn } = shared.values
        return (
          <ShowingCard
            after={afterDays?.(shared)}
            appears={
              item?.showing !== 'shown' &&
              !item?.stopped &&
              startsOn <= today &&
              (!endsOn || endsOn >= today)
            }
            before={beforeDays?.(shared)}
            error={shared.errors.endsOn}
            id={kind.id}
            onChange={
              shared.onChange as ((next: Partial<Days>) => void) | undefined
            }
            owner={shared.owner}
            text={text}
            values={shared.values}
          />
        )
      }}
    />
  )
}
