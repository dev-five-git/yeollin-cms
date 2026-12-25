import type { DemoRequest } from '@/lib/plugin-parts'

import type { ImportProblem, ImportRow, MemberImport } from './api'
import type { DemoMember } from './demo-people'

interface Import {
  answer: MemberImport
  begun: number
  /** Those whose row is right. */
  people: ImportRow[]
}

/** How many rows the demo checks in a second, so that someone can watch it. */
const SPEED = 900

const EMAIL = /^[^\s@]+@[^\s@]+\.[^\s@]+$/

/** Answers for `/api/members/imports`. */
export function demoImports(
  members: () => DemoMember[],
  register: (rows: ImportRow[]) => void,
  answers: {
    json: (value: unknown) => Response
    refuse: (code: string, status?: number) => Response
  },
) {
  const all = new Map<string, Import>()
  let last = 0

  const check = (rows: ImportRow[]) => {
    const problems: ImportProblem[] = []
    const taken = (field: 'email' | 'username', value: string) =>
      members().some((one) => one[field]?.toLowerCase() === value)
    const people = rows.filter((row) => {
      const before = problems.length
      const note = (
        field: ImportProblem['field'],
        problem: ImportProblem['problem'],
        same: number[] = [],
      ) =>
        problems.push({
          field,
          line: row.line,
          problem,
          repeats: same.length || null,
          sameAs: same[0] ?? null,
        })
      for (const field of ['username', 'email'] as const) {
        const value = row[field]?.toLowerCase()
        const same = rows
          .filter(
            (one) =>
              one !== row && value && one[field]?.toLowerCase() === value,
          )
          .map(({ line }) => line)
        if (!value) note(field, 'missing')
        else if (
          field === 'email'
            ? !EMAIL.test(value)
            : !/^[a-z0-9_-]{4,32}$/.test(value)
        ) {
          note(field, 'format')
        } else if (taken(field, value)) note(field, 'taken')
        else if (same.length > 0) note(field, 'repeated', same)
      }
      if (!row.name) note('name', 'missing')
      const digits = row.phone?.replace(/[\s.()+-]/g, '')
      if (digits && !/^\d{8,15}$/.test(digits)) note('phone', 'format')
      return problems.length === before
    })
    return { people, problems }
  }

  const start = (rows: ImportRow[], id = `import-${++last}`) => {
    const { people, problems } = check(rows)
    all.set(id, {
      answer: {
        checked: 0,
        id,
        people: people.length,
        problems,
        // This is how someone looks who left while being restricted.
        returning: people
          .filter(({ email }) => email?.startsWith('returning'))
          .map(({ line }) => line),
        status: 'checking',
        total: rows.length,
      },
      begun: Date.now(),
      people,
    })
    return id
  }
  const read = (id: string) => {
    const own = all.get(id)
    if (!own) return answers.refuse('IMPORT_OVER', 404)
    const { answer, begun } = own
    if (answer.status === 'checking') {
      answer.checked = Math.min(
        answer.total,
        Math.floor(((Date.now() - begun) / 1000) * SPEED),
      )
      if (answer.checked === answer.total) answer.status = 'checked'
    }
    return answers.json(
      answer.status === 'checking'
        ? { ...answer, people: 0, problems: [], returning: [] }
        : answer,
    )
  }

  return ({ body, method }: DemoRequest, [id, action]: string[]) => {
    if (!id) {
      return method === 'POST'
        ? read(start(body.rows as ImportRow[]))
        : answers.json({
            hasResetUrl: true,
            mostRows: 5000,
            usernames: 'chosen',
          })
    }
    if (method === 'DELETE') {
      all.delete(id)
      return answers.json({ forgotten: true })
    }
    const own = all.get(id)
    if (action === 'register' && own) {
      register(own.people)
      Object.assign(own.answer, {
        people: own.people.length,
        problems: [],
        returning: [],
        status: 'registered',
      })
    }
    return read(id)
  }
}
