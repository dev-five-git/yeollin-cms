import { keepPreviousData, queryOptions } from '@tanstack/react-query'

import type { ContentEdit } from '@/lib/content-edit'
import type { ExportReason } from '@/lib/export-reason'
import { type RequestNumber, throwIfMade } from '@/lib/make-once'
import { saveFile } from '@/lib/save-file'

export type FieldKind =
  | 'checkbox'
  | 'consent'
  | 'date'
  | 'email'
  | 'file'
  | 'multiselect'
  | 'number'
  | 'phone'
  | 'select'
  | 'text'
  | 'textarea'

export interface FormField {
  /** What people agree to in full. Only in `consent` fields. */
  details: string | null
  id: string
  kind: FieldKind
  label: string
  maxFiles: number | null
  options: string[]
  placeholder: string | null
  required: boolean
}

/** For how long responses stay. */
export interface FormPeriod {
  /** Nothing means until someone erases them. Does not count with `ofSite`. */
  months: number | null
  /** As long as the site says, whatever that is. */
  ofSite: boolean
}

/** What another period does to the responses that are there. */
export interface Outlook {
  /** Go the next night. */
  overdue: number
  /** Keep the day that they have. */
  planned: number
  /** As in a form, and what counts now. */
  siteMonths: number | null
}

export interface Form {
  createdAt: string
  createdBy: string
  description: string
  /** Last edit of every part that someone changed. */
  edits: Record<string, ContentEdit>
  enabled: boolean
  fields: FormField[]
  id: string
  maxSubmissionsPerHour: number
  name: string
  /** Addresses that get a mail for every response. */
  notify: string[]
  period: FormPeriod
  /** Months of the site. Nothing means that responses stay. */
  siteMonths: number | null
  submissionCount: number
  successMessage: string
  successMessageTranslations: Record<string, string>
  updatedAt: string
}

export type AnswerValue = boolean | number | string | string[] | null

export interface Answer {
  kind: FieldKind
  /** Nothing if the field was left empty or not part of the form yet. */
  value: AnswerValue
}

export interface Column {
  id: string
  kind: FieldKind
  label: string
}

export interface SubmissionRow {
  answers: Answer[]
  createdAt: string
  formId: string
  formName: string
  id: string
  number: number
}

export interface SubmissionPage {
  /** The first fields of the form. Empty for responses of every form. */
  columns: Column[]
  page: number
  pageSize: number
  submissions: SubmissionRow[]
  total: number
}

export interface SubmissionFile {
  fieldId: string
  id: string
  name: string
  sizeBytes: number
}

export interface Submission {
  createdAt: string
  /** As they were when the response was sent. */
  fields: FormField[]
  files: SubmissionFile[]
  formId: string
  formName: string
  id: string
  number: number
  values: Record<string, AnswerValue>
}

/** Which responses are asked for. */
export interface SubmissionConditions {
  /** Every form if empty. */
  formId: string
  period: { days: number } | { from: string; to: string }
  search: string
}

export class FormRequestError extends Error {
  constructor(
    readonly status: number,
    readonly body: Record<string, unknown>,
  ) {
    super(`forms answered ${status}`)
  }

  get code() {
    return this.body.code
  }

  /** The form is not there, or not anymore. */
  get missing() {
    return this.status === 404 || this.status === 410
  }
}

async function answer(path: string, init?: RequestInit) {
  const response = await fetch(`/api/forms${path}`, init)
  if (response.ok) return response
  const body = (await response.json().catch(() => null)) as Record<
    string,
    unknown
  > | null
  throwIfMade(body ?? {})
  throw new FormRequestError(response.status, body ?? {})
}

const request = async <T>(path: string, init?: RequestInit): Promise<T> =>
  (await answer(path, init)).json()

const formsKey = ['forms']
/** Every page of the inbox, whatever its conditions. */
export const submissionListKey = [...formsKey, 'submissions']

export const formsQuery = queryOptions({
  queryFn: async () => (await request<{ forms: Form[] }>('')).forms,
  queryKey: [...formsKey, 'list'],
})

/** The period of the site, for a form that is not there yet. */
export const sitePeriodQuery = queryOptions({
  queryFn: () => request<{ siteMonths: number | null }>(''),
  queryKey: [...formsKey, 'site-period'],
  select: ({ siteMonths }) => siteMonths,
})

export const outlookQuery = (id: string, { months, ofSite }: FormPeriod) =>
  queryOptions({
    queryFn: () =>
      request<Outlook>(
        `/${id}/outlook?ofSite=${ofSite}${months === null ? '' : `&months=${months}`}`,
      ),
    queryKey: [...formsKey, 'outlook', id, ofSite, months],
    // Someone may choose another period for the site at any time.
    staleTime: 0,
  })

export const loadForm = (id: string) => request<Form>(`/${id}`)

export const formQuery = (id: string) =>
  queryOptions({
    // Edits start from what the server has now.
    gcTime: 0,
    queryFn: () => loadForm(id),
    queryKey: [...formsKey, 'form', id],
    refetchOnReconnect: false,
    refetchOnWindowFocus: false,
    retry: (failures, cause) =>
      !(cause instanceof FormRequestError && cause.status < 500) &&
      failures < 2,
    staleTime: Infinity,
  })

export type FormChanges = Pick<
  Form,
  | 'description'
  | 'enabled'
  | 'fields'
  | 'maxSubmissionsPerHour'
  | 'name'
  | 'notify'
  | 'period'
  | 'successMessage'
  | 'successMessageTranslations'
>

const send = (
  path: string,
  method: 'POST' | 'PUT',
  body: unknown,
  number?: RequestNumber,
) =>
  request<Form>(path, {
    body: JSON.stringify(body),
    headers: { 'Content-Type': 'application/json', ...number },
    method,
  })

export const createForm = (form: FormChanges, number: RequestNumber) =>
  send('', 'POST', form, number)

/** `base` has the revisions of the parts as they were on the screen. */
export const updateForm = (
  id: string,
  changes: Partial<FormChanges>,
  base: Record<string, number>,
) => send(`/${id}`, 'PUT', { ...changes, base })

export const deleteForm = (id: string) =>
  request<unknown>(`/${id}`, { method: 'DELETE' })

export const submissionsQuery = (
  { formId, period, search }: SubmissionConditions,
  page: number,
  pageSize: number,
) =>
  queryOptions({
    placeholderData: keepPreviousData,
    queryFn: () => {
      const query = new URLSearchParams({
        page: String(page),
        pageSize: String(pageSize),
        ...(formId && { formId }),
        ...(search && { search }),
        ...('days' in period ? { days: String(period.days) } : period),
      })
      return request<SubmissionPage>(`/submissions?${query}`)
    },
    queryKey: [
      ...submissionListKey,
      { formId, page, pageSize, period, search },
    ],
    // New ones come in all the time.
    staleTime: 0,
  })

export const submissionQuery = (id: string) =>
  queryOptions({
    // Every time that someone opens a response goes on record, so it is asked
    // for again when it is opened again, and not at any other time.
    gcTime: 0,
    queryFn: () => request<Submission>(`/submissions/${id}`),
    queryKey: [...formsKey, 'submission', id],
    refetchOnReconnect: false,
    refetchOnWindowFocus: false,
    retry: (failures, cause) =>
      !(cause instanceof FormRequestError && cause.status === 404) &&
      failures < 2,
    staleTime: Infinity,
  })

export const deleteSubmission = (id: string) =>
  request<unknown>(`/submissions/${id}`, { method: 'DELETE' })

export interface SubmissionExport {
  columns: Column[]
  formName: string
  submissions: { answers: Answer[]; createdAt: string; number: number }[]
}

export const exportSubmissions = (
  { formId, period, search }: SubmissionConditions,
  reason: ExportReason,
  reasonDetail: string,
  signal: AbortSignal,
) =>
  request<SubmissionExport>('/submissions/export', {
    body: JSON.stringify({ formId, reason, reasonDetail, search, ...period }),
    headers: { 'Content-Type': 'application/json' },
    method: 'POST',
    signal,
  })

/** Files have no public address, so a link to them could not tell of a failure. */
export const downloadSubmissionFile = async ({ id, name }: SubmissionFile) =>
  saveFile(await (await answer(`/files/${id}`)).blob(), name)
