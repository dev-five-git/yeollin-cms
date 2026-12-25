import { useQuery, useQueryClient } from '@tanstack/react-query'
import { useState } from 'react'

import {
  type Form,
  type FormPeriod,
  type Outlook,
  outlookQuery,
  sitePeriodQuery,
} from './api'
import type { FormText } from './form-text'

/** The months that count, with those of the site. */
const monthsOf = <Site>({ months, ofSite }: FormPeriod, siteMonths: Site) =>
  ofSite ? siteMonths : months

export interface PeriodNotice {
  description: string
  title: string
  tone: 'info' | 'warning'
}

/** What to know about the responses that are there. Nothing if nothing happens to them. */
function turnOf(
  { overdue, planned }: Outlook,
  begins: boolean,
  { first, off }: FormText['period'],
): PeriodNotice | undefined {
  if (!begins) {
    if (planned === 0) return
    return {
      description: off.text,
      title: off.title(planned),
      tone: 'warning',
    }
  }
  return overdue > 0
    ? {
        description: `${first.text} ${first.stays}`,
        title: first.title(overdue),
        tone: 'warning',
      }
    : { description: first.stays, title: first.none, tone: 'warning' }
}

/** What to know about the period of a form. Figma: 10:14949. */
export function usePeriodNotice(
  form: Form | undefined,
  before: FormPeriod,
  after: FormPeriod,
  words: FormText['period'],
) {
  const client = useQueryClient()
  const isChanged =
    form !== undefined &&
    (before.ofSite !== after.ofSite || before.months !== after.months)
  const query = outlookQuery(form?.id ?? '', after)
  const { data } = useQuery({ ...query, enabled: isChanged })
  const ofNew = useQuery({ ...sitePeriodQuery, enabled: !form })
  // Others can choose another one for the site while the form is open.
  const [siteMonths, setSiteMonths] = useState(form?.siteMonths ?? null)
  if (isChanged && data && data.siteMonths !== siteMonths) {
    setSiteMonths(data.siteMonths)
  }

  /** If responses begin or stop going by themselves. The others keep the day that they have. */
  const turnWith = (outlook: Outlook | undefined) => {
    if (!form?.submissionCount || !isChanged || !outlook) return
    const begins = monthsOf(after, outlook.siteMonths) !== null
    const wentBefore = monthsOf(before, outlook.siteMonths) !== null
    return begins === wentBefore ? undefined : turnOf(outlook, begins, words)
  }
  const turn = turnWith(data)

  /** Nothing at all while it is not known yet. */
  const known = form ? siteMonths : ofNew.data
  const months = monthsOf(after, known)
  /** What does not have to be seen before it is saved. */
  const hint = (): PeriodNotice | undefined => {
    if (months === null) {
      const { text: description, title } = words.endless
      return { description, title, tone: 'warning' }
    }
    if (!isChanged || !data?.planned || months === monthsOf(before, known)) {
      return
    }
    const { text: description, title } = words.planned
    return { description, title: title(data.planned), tone: 'info' }
  }

  return {
    /**
     * Whether people have seen what happens to the responses that are there, by what the
     * server says now. Nobody can take back what goes then, so they have to before they save.
     */
    isSeen: async () => {
      if (!isChanged) return true
      const latest = await client.fetchQuery(query)
      const next = turnWith(latest)
      return (
        // The field said something else about the responses that come in from now on.
        monthsOf(after, latest.siteMonths) === monthsOf(after, siteMonths) &&
        (!next || JSON.stringify(next) === JSON.stringify(turn))
      )
    },
    notice: turn ?? hint(),
    siteMonths: known,
  }
}
