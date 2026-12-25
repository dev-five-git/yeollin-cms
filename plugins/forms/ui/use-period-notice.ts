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
const monthsOf = ({ months, ofSite }: FormPeriod, siteMonths: number | null) =>
  ofSite ? siteMonths : months

export interface PeriodNotice {
  description: string
  title: string
}

/** What to know about the responses that are there. Nothing if nothing happens to them. */
function noticeOf(
  { overdue, planned }: Outlook,
  begins: boolean,
  { first, off }: FormText['period'],
): PeriodNotice | undefined {
  if (!begins) {
    if (planned === 0) return
    return { description: off.text, title: off.title(planned) }
  }
  return overdue > 0
    ? {
        description: `${first.text} ${first.stays}`,
        title: first.title(overdue),
      }
    : { description: first.stays, title: first.none }
}

/**
 * What another period does to the responses that are there. Only if they begin or stop
 * going by themselves, as those with a day keep it otherwise.
 */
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

  const noticeWith = (outlook: Outlook | undefined) => {
    if (!form?.submissionCount || !isChanged || !outlook) return
    const begins = monthsOf(after, outlook.siteMonths) !== null
    const wentBefore = monthsOf(before, outlook.siteMonths) !== null
    return begins === wentBefore ? undefined : noticeOf(outlook, begins, words)
  }
  const notice = noticeWith(data)

  return {
    /**
     * Whether people have seen it, by what the server says now. Nobody can take back what
     * goes then, so they have to before they save.
     */
    isSeen: async () => {
      if (!isChanged) return true
      const latest = await client.fetchQuery(query)
      const next = noticeWith(latest)
      return (
        !next ||
        (JSON.stringify(next) === JSON.stringify(notice) &&
          monthsOf(after, latest.siteMonths) === monthsOf(after, siteMonths))
      )
    },
    notice,
    /** Nothing at all while it is not known yet. */
    siteMonths: form ? siteMonths : ofNew.data,
  }
}
