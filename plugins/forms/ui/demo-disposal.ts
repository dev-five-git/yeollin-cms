import { daysBefore, eraseDay, timeAt, todayAt } from '@/lib/days'
import type { DemoDisposalKind } from '@/lib/demo'

import type { FormPeriod } from './api'

type Row = Record<string, unknown>

const ZONE = 'Asia/Seoul'

/** The day of the next night, at three. */
const nextNight = () => {
  const today = todayAt(ZONE)
  const hour = Number(timeAt(new Date().toISOString(), ZONE).slice(11, 13))
  return hour < 3 ? today : daysBefore(today, -1)
}

/** Responses that go once their period is over, as the server counts it. */
export function demoDisposal(state: {
  forms: Row[]
  submissions: Record<string, Row[]>
}) {
  const dayOf = ({ createdAt }: Row, months: number) => {
    const day = eraseDay(timeAt(String(createdAt), ZONE).slice(0, 10), months)
    // What is over by now waits for the next night.
    return day < nextNight() ? nextNight() : day
  }
  const periodOf = (id: unknown) =>
    state.forms.find((form) => form.id === id)?.period as FormPeriod | undefined
  const rowsOf = (id: unknown) => state.submissions[String(id)] ?? []
  const ofSite = () =>
    state.forms.flatMap(({ id }) => (periodOf(id)?.ofSite ? rowsOf(id) : []))
  const foresee = (rows: Row[], months: number | null) => ({
    overdue: rows.filter(
      (row) => months && !row.eraseOn && dayOf(row, months) === nextNight(),
    ).length,
    planned: rows.filter(({ eraseOn }) => eraseOn).length,
  })
  const schedule = (rows: Row[], months: number | null) => {
    for (const row of rows) {
      if (months && !row.eraseOn) row.eraseOn = dayOf(row, months)
    }
  }

  const kind: DemoDisposalKind = {
    after: { en: 'after the response', ko: '제출 후' },
    atOnce: null,
    endless: {
      en: 'Only responses that come in after you save stay until someone deletes them.',
      ko: '저장한 뒤 들어오는 응답만 자동으로 파기하지 않습니다.',
    },
    erase: (id, until) => {
      const [form, day] = id.split('@')
      const rows = state.submissions[form] ?? []
      const left = rows.filter(
        ({ eraseOn, number }) =>
          eraseOn !== day || Number(number) > (until ?? 0),
      )
      state.submissions[form] = left
      return rows.length - left.length
    },
    exceptions: {
      count: (months) =>
        state.forms.filter(({ id }) => {
          const period = periodOf(id)
          return period && !period.ofSite && period.months !== months
        }).length,
      counted: {
        en: 'forms with their own period: {count}',
        ko: '다르게 정한 폼 {count}개',
      },
      note: {
        en: 'Each form can have another one',
        ko: '폼마다 다르게 정할 수 있습니다',
      },
    },
    foresee: (months) => foresee(ofSite(), months),
    from: { en: 'From the day they come in', ko: '제출한 날부터' },
    list: () =>
      Object.entries(state.submissions).flatMap(([form, rows]) => {
        const name = state.forms.find(({ id }) => id === form)?.name
        const days = [...new Set(rows.map(({ eraseOn }) => eraseOn))]
        return days
          .filter((day) => typeof day === 'string')
          .map((day) => {
            const own = rows.filter(({ eraseOn }) => eraseOn === day)
            const items = own.length
            const counted = items === 1 ? 'response' : 'responses'
            return {
              id: `${form}@${day}`,
              items,
              name: {
                en: `${name}: ${items} ${counted}`,
                ko: `${name} 응답 ${items}건`,
              },
              on: day,
              until: Math.max(...own.map(({ number }) => Number(number))),
              warning: {
                en: `This deletes ${items} ${counted} to ${name} with the files before the day (${day}). The history does not keep what was answered.`,
                ko: `${name}의 응답 ${items}건과 첨부 파일을 예정일(${day})보다 먼저 파기합니다. 파기 내역에는 응답 내용을 남기지 않습니다.`,
              },
            }
          })
      }),
    months: null,
    name: 'forms',
    schedule: () => schedule(ofSite(), kind.months),
    title: { en: 'Form responses', ko: '폼 응답' },
  }
  /** The months that count for a form. */
  const monthsOf = ({ months, ofSite }: FormPeriod) =>
    ofSite ? kind.months : months
  for (const { id } of state.forms) {
    const period = periodOf(id)
    if (period) schedule(rowsOf(id), monthsOf(period))
  }
  return {
    /** What another period would do to the responses of a form. */
    foresee: (id: string, period: FormPeriod) =>
      foresee(rowsOf(id), monthsOf(period)),
    kind,
    /** Once a form has another period. */
    schedule: (id: string, period: FormPeriod) =>
      schedule(rowsOf(id), monthsOf(period)),
  }
}
