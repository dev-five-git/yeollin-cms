/** Forms and their responses in the demo, which answers in the browser. */

type Row = Record<string, unknown>

const DAY = 86_400_000

const field = (id: string, label: string, kind: string, more: Row = {}) => ({
  details: null,
  id,
  kind,
  label,
  maxFiles: null,
  options: [],
  placeholder: null,
  required: false,
  ...more,
})

const EVENT_FIELDS = [
  field('name', '이름', 'text', { required: true }),
  field('email', '이메일', 'email', { required: true }),
  field('phone', '휴대폰 번호', 'phone'),
  field('days', '참가 일자', 'multiselect', {
    options: ['11월 8일(토)', '11월 9일(일)'],
    required: true,
  }),
  field('message', '하고 싶은 말', 'textarea'),
  field('list', '첨부 파일', 'file', { maxFiles: 1 }),
  field('privacy', '개인정보 수집·이용에 동의합니다.', 'consent', {
    details:
      '수집 목적: 행사 참가 접수와 안내\n수집 항목: 이름, 이메일, 휴대폰 번호, 첨부 파일\n보유 기간: 행사가 끝난 뒤 3개월\n거부할 권리와 불이익: 동의하지 않을 수 있습니다. 다만 참가 신청은 할 수 없습니다.',
    required: true,
  }),
  field('news', '행사 소식을 이메일로 받는 데 동의합니다.', 'consent', {
    details:
      '수집 목적: 행사 소식 안내\n수집 항목: 이메일\n보유 기간: 수신을 거부할 때까지\n거부할 권리와 불이익: 동의하지 않아도 참가 신청을 할 수 있습니다.',
  }),
]

const LETTER_FIELDS = [field('email', '이메일', 'email', { required: true })]

const SURVEY_FIELDS = [
  field('score', '홈페이지가 도움이 되었나요?', 'select', {
    options: ['매우 그렇다', '그렇다', '보통이다', '그렇지 않다'],
    required: true,
  }),
  field('visits', '한 달에 몇 번 방문하나요?', 'number'),
  field('opinion', '바라는 점', 'textarea', {
    placeholder: '예: 행사 일정을 달력으로 보고 싶어요',
  }),
  // From before there was a kind for consent.
  field('terms', '개인정보 수집에 동의합니다.', 'checkbox', { required: true }),
]

const PEOPLE = [
  ['김하늘', 'sky'],
  ['이도윤', 'doyun'],
  ['박서준', 'seojun'],
  ['최지우', 'jiwoo'],
  ['정하린', 'harin'],
  ['강민재', 'minjae'],
  ['윤서아', 'seoa'],
]

const form = (
  id: string,
  name: string,
  description: string,
  fields: Row[],
) => ({
  createdAt: new Date(Date.now() - 60 * DAY).toISOString(),
  createdBy: 'admin',
  description,
  edits: {},
  enabled: true,
  fields,
  id,
  maxSubmissionsPerHour: 100,
  name,
  notify:
    id === 'event-form' ? ['culture@example.com', 'info@example.com'] : [],
  // As its consent says.
  period:
    id === 'event-form'
      ? { months: 3, ofSite: false }
      : { months: null, ofSite: true },
  successMessage: '신청이 접수되었습니다. 감사합니다.',
  successMessageTranslations: {},
  updatedAt: new Date(Date.now() - 9 * DAY).toISOString(),
})

export const demoForms = () => [
  form(
    'event-form',
    '행사 참가 신청',
    '11월 시민 문화 축제 참가 신청서입니다.',
    EVENT_FIELDS,
  ),
  form('letter-form', '뉴스레터 신청', '매달 한 번 보냅니다.', LETTER_FIELDS),
  {
    ...form(
      'survey-form',
      '홈페이지 만족도 조사',
      '2026 하반기',
      SURVEY_FIELDS,
    ),
    enabled: false,
  },
]

/** Newest first. The latest are from today, so every period has some. */
export function demoSubmissions(): Record<string, Row[]> {
  const sent = (hours: number) =>
    new Date(Date.now() - hours * 3_600_000).toISOString()
  const events = Array.from({ length: 46 }, (_, index) => {
    const [name, address] = PEOPLE[index % PEOPLE.length]
    const id = `event-${index}`
    const withFile = index % 5 === 0
    return {
      createdAt: sent(0.2 + index * 19),
      fields: EVENT_FIELDS,
      files: withFile
        ? [
            {
              fieldId: 'list',
              id: `${id}-file`,
              name: '참가자 명단.xlsx',
              sizeBytes: 24_576,
            },
          ]
        : [],
      formId: 'event-form',
      formName: '행사 참가 신청',
      id,
      number: 1024 - index,
      values: {
        days: index % 3 ? ['11월 8일(토)'] : ['11월 8일(토)', '11월 9일(일)'],
        email: `${address}@example.com`,
        ...(withFile && { list: ['참가자 명단.xlsx'] }),
        ...(index % 2 === 0 && {
          message:
            '가족 4명이 함께 참가하려고 합니다. 유모차를 가져가도 되는지 궁금합니다.',
        }),
        name,
        news: index % 4 !== 1,
        ...(index % 3 !== 2 && { phone: '010-1234-5678' }),
        privacy: true,
      },
    }
  })
  const letters = Array.from({ length: 12 }, (_, index) => ({
    createdAt: sent(0.6 + index * 70),
    fields: LETTER_FIELDS,
    files: [],
    formId: 'letter-form',
    formName: '뉴스레터 신청',
    id: `letter-${index}`,
    number: 312 - index,
    values: { email: `${PEOPLE[(index + 1) % 7][1]}@example.com` },
  }))
  return { 'event-form': events, 'letter-form': letters }
}

type Answer = { body: unknown; status?: number } | null

const cellsOf = (columns: Row[], { fields, values }: Row) =>
  columns.map(({ id, kind }) => ({
    kind: (fields as Row[]).find((own) => own.id === id)?.kind ?? kind,
    value: (values as Row)[String(id)] ?? null,
  }))

const columnsOf = (fields: unknown) =>
  (fields as Row[]).map(({ id, kind, label }) => ({ id, kind, label }))

const firstOf = (fields: unknown) =>
  columnsOf(fields)
    .filter(({ kind }) => kind !== 'file')
    .slice(0, 2)

/** Responses that fit the conditions, newest first. */
function find(submissions: Record<string, Row[]>, asked: Row) {
  const search = String(asked.search ?? '').toLowerCase()
  const day = (value: unknown) =>
    new Date(String(value)).toLocaleDateString('sv-SE')
  const from = asked.days
    ? day(new Date(Date.now() - (Number(asked.days) - 1) * DAY))
    : String(asked.from ?? '')
  const to = String(asked.to ?? '9')
  return Object.entries(submissions)
    .flatMap(([id, rows]) => (!asked.formId || asked.formId === id ? rows : []))
    .filter(({ createdAt, values }) => {
      const sent = day(createdAt)
      return (
        sent >= from &&
        sent <= to &&
        Object.values(values as Row)
          .flat()
          .some((value) => String(value).toLowerCase().includes(search))
      )
    })
    .sort((a, b) => String(b.createdAt).localeCompare(String(a.createdAt)))
}

export function answerSubmissions(
  state: { forms: Row[]; submissions: Record<string, Row[]> },
  path: string,
  method: string,
  url: URL,
  body: () => Row,
): Answer {
  const fieldsOf = (id: unknown) =>
    state.forms.find((entry) => entry.id === id)?.fields ?? []

  if (path === '/api/forms/submissions' && method === 'GET') {
    const asked = Object.fromEntries(url.searchParams)
    const found = find(state.submissions, asked)
    const [page, pageSize] = [Number(asked.page), Number(asked.pageSize)]
    const columns = asked.formId ? firstOf(fieldsOf(asked.formId)) : []
    return {
      body: {
        columns,
        page,
        pageSize,
        submissions: found
          .slice((page - 1) * pageSize, page * pageSize)
          .map((row) => ({
            answers: asked.formId
              ? cellsOf(columns, row)
              : cellsOf(firstOf(row.fields), row).filter(
                  ({ value }) => value !== null,
                ),
            createdAt: row.createdAt,
            formId: row.formId,
            formName: row.formName,
            id: row.id,
            number: row.number,
          })),
        total: found.length,
      },
    }
  }

  if (path === '/api/forms/submissions/export' && method === 'POST') {
    const asked = body()
    const columns = columnsOf(fieldsOf(asked.formId))
    return {
      body: {
        columns,
        formName: state.forms.find(({ id }) => id === asked.formId)?.name,
        submissions: find(state.submissions, asked).map((row) => ({
          answers: cellsOf(columns, row),
          createdAt: row.createdAt,
          number: row.number,
        })),
      },
    }
  }

  const [, id] = path.match(/^\/api\/forms\/submissions\/([^/]+)$/) ?? []
  if (!id) return null
  const [formId, rows] =
    Object.entries(state.submissions).find(([, own]) =>
      own.some((row) => row.id === id),
    ) ?? []
  if (!formId || !rows) return { body: { error: 'Not found.' }, status: 404 }
  if (method === 'DELETE') {
    state.submissions[formId] = rows.filter((row) => row.id !== id)
    return { body: { deletedId: id, success: true } }
  }
  return { body: rows.find((row) => row.id === id) }
}
