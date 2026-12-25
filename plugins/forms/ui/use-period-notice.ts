import { useQuery, useQueryClient } from '@tanstack/react-query'

import { type Form, type FormPeriod, type Outlook, outlookQuery } from './api'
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
  const siteMonths = form?.siteMonths ?? null
  const begins = monthsOf(after, siteMonths) !== null
  const isTurned =
    Boolean(form?.submissionCount) &&
    (monthsOf(before, siteMonths) !== null) !== begins
  const query = outlookQuery(form?.id ?? '', after)
  const { data } = useQuery({ ...query, enabled: isTurned })
  const notice = isTurned && data ? noticeOf(data, begins, words) : undefined
  return {
    /**
     * Whether people have seen it, with the numbers of now. Nobody can take back what goes
     * then, so they have to before they save.
     */
    isSeen: async () => {
      if (!isTurned) return true
      const latest = noticeOf(await client.fetchQuery(query), begins, words)
      return JSON.stringify(latest) === JSON.stringify(notice)
    },
    notice,
  }
}
