import { useQuery } from '@tanstack/react-query'

import { type Form, type FormPeriod, outlookQuery } from './api'

/** The months that count, with those of the site. */
export const monthsOf = (
  { months, ofSite }: FormPeriod,
  siteMonths: number | null,
) => (ofSite ? siteMonths : months)

/**
 * What another period does to the responses that are there. Only if they begin or stop
 * going by themselves, as those with a day keep it otherwise.
 */
export function usePeriodOutlook(
  form: Form | undefined,
  before: FormPeriod,
  after: FormPeriod,
) {
  const siteMonths = form?.siteMonths ?? null
  const months = monthsOf(after, siteMonths)
  const isTurned =
    Boolean(form?.submissionCount) &&
    (monthsOf(before, siteMonths) === null) !== (months === null)
  const query = outlookQuery(form?.id ?? '', after)
  const { data, isPending } = useQuery({ ...query, enabled: isTurned })
  return {
    /** Nobody should save before the numbers are on screen, as it cannot be undone. */
    isCounting: isTurned && isPending,
    /** Nothing if there is nothing to tell. */
    outlook:
      isTurned && data ? { ...data, begins: months !== null } : undefined,
    query: isTurned ? query : undefined,
  }
}
