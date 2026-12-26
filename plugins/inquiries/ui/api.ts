import { keepPreviousData, queryOptions } from '@tanstack/react-query'

import { requestTo } from '@/components/entry/request'
import type { Note } from '@/components/notes/NotesCard'
import type { ExportReason } from '@/lib/export-reason'
import type { RichText } from '@/lib/rich-text'
import { saveFile } from '@/lib/save-file'
import { keptWhileEditing } from '@/lib/settings'

export const INQUIRIES_PATH = '/inquiries'

export const STATES = ['received', 'working', 'done'] as const
export type InquiryState = (typeof STATES)[number]

/** Names of administrators, by their usernames. Those without a name are left out. */
export type People = Record<string, string>

export interface InquiryRow {
  /** Username. Empty if the account is long gone. */
  assignee: string | null
  createdAt: string
  id: string
  /** Whether someone has to do something about the last answer. */
  mailFailed: boolean
  /** Without its middle. */
  name: string
  number: number
  state: InquiryState
  title: string
}

export interface InquiryConditions {
  /** Username. */
  assignee: string
  /** Both are empty for any day. */
  from: string
  /** Of whoever asked while signed in. */
  memberId: string
  search: string
  state: '' | InquiryState
  to: string
  /** Only those that nobody looks after. */
  unassigned: boolean
}

export const NO_CONDITIONS: InquiryConditions = {
  assignee: '',
  from: '',
  memberId: '',
  search: '',
  state: '',
  to: '',
  unassigned: false,
}

/** A member of the site, with the page about them. */
export interface InquiryMember {
  /** The username, or else the name without its middle. */
  name: null | string
  page: string
}

export interface InquiryPage {
  /** Whether there is any inquiry at all. */
  any: boolean
  /** Usernames of those who can look after an inquiry. */
  assignees: string[]
  inquiries: InquiryRow[]
  /** The one that the conditions ask for. Nothing if that one is gone. */
  member: InquiryMember | null
  page: number
  pageSize: number
  people: People
  total: number
}

export interface ExportedInquiries {
  /** The latest first. */
  inquiries: {
    /** Without formatting, the oldest first. */
    answers: string[]
    assignee: string | null
    body: string
    createdAt: string
    email: string
    /** Names only. */
    files: string[]
    name: string
    number: number
    state: InquiryState
    title: string
  }[]
  people: People
}

/** Why the mail could not be sent, as the history of mails has it. */
export type Failure =
  | 'failed'
  | 'login'
  | 'mailboxFull'
  | 'noAnswer'
  | 'noPassword'
  | 'noSettings'
  | 'refused'
  | 'restored'
  | 'sender'
  | 'unknownAddress'
  | 'unknownHost'
  | 'unreachable'

export interface InquiryReply {
  /** Username. Empty like the others if the account is long gone. */
  author: string
  /** HTML. */
  body: string
  createdAt: string
  failure: Failure | null
  id: string
  state: 'failed' | 'sending' | 'sent'
}

/** An answer that nobody has sent yet. All administrators write the same one. */
export interface InquiryDraft {
  /** HTML. */
  body: string
  /** The failed answer whose text it has. Nothing for another answer. */
  replyId: string | null
  savedAt: string
  /** Username. */
  savedBy: string
}

/** What answering changes. */
export interface AnswerState {
  /** Username. */
  assignee: string | null
  draft: InquiryDraft | null
  /** Tells the server which draft this screen has. */
  draftRevision: number
  /** Day on which it is erased. */
  eraseOn: string | null
  /** The oldest first. */
  replies: InquiryReply[]
  state: InquiryState
}

export interface AnswerResponse extends AnswerState {
  /** With any other than `done`, nothing has changed. */
  outcome: 'alreadySent' | 'answered' | 'done' | 'draftChanged' | 'lastFailed'
}

export interface StoredFile {
  id: string
  name: string
  sizeBytes: number
}

export interface InquiryDetail extends AnswerState {
  /** Usernames of those who can look after an inquiry. */
  assignees: string[]
  /** As the person wrote it, in as many lines. */
  body: string
  createdAt: string
  email: string
  files: StoredFile[]
  /** Whether people can be members of the site at all. */
  hasMembers: boolean
  id: string
  member: InquiryMember | null
  name: string
  notes: Note[]
  number: number
  people: People
  title: string
}

export type Handling = Pick<AnswerState, 'assignee' | 'eraseOn' | 'state'>

export const request = requestTo('/api/inquiries')

export const inquiriesKey = ['inquiries']
export const inquiryListKey = [...inquiriesKey, 'list']

/** Only what someone has chosen. */
const given = (conditions: InquiryConditions) =>
  Object.fromEntries(Object.entries(conditions).filter(([, value]) => value))

/** The conditions are in the body, so that nobody's name ends up in a log. */
export const inquiriesQuery = (
  conditions: InquiryConditions,
  page: number,
  pageSize: number,
) =>
  queryOptions({
    placeholderData: keepPreviousData,
    queryFn: () =>
      request<InquiryPage>('/search', 'POST', {
        conditions: given(conditions),
        page,
        pageSize,
      }),
    queryKey: [...inquiryListKey, conditions, page, pageSize],
    // Visitors write all the time.
    staleTime: 0,
  })

export const exportInquiries = (
  conditions: InquiryConditions,
  reason: ExportReason,
  reasonDetail: string,
) =>
  request<ExportedInquiries>('/export', 'POST', {
    conditions: given(conditions),
    reason,
    reasonDetail,
  })

export const inquiryAddress = (id: string) =>
  `${INQUIRIES_PATH}?${new URLSearchParams({ id })}`

/** The activity log keeps every look, so it only asks when someone opens the page. */
export const inquiryQuery = (id: string) =>
  queryOptions({
    ...keptWhileEditing,
    gcTime: 0,
    queryFn: () => request<InquiryDetail>(`/${encodeURIComponent(id)}`),
    queryKey: [...inquiriesKey, 'detail', id],
    retry: false,
    staleTime: Infinity,
  })

export const saveDraft = (
  inquiryId: string,
  body: RichText,
  draftRevision: number,
  /** The failed answer whose text it has. */
  replyId?: string,
) =>
  request<AnswerResponse>('/answers/draft', 'PUT', {
    body,
    draftRevision,
    inquiryId,
    replyId,
  })

/** The activity log keeps it. */
export async function downloadFile({ id, name }: StoredFile) {
  const response = await fetch(`/api/inquiries/files/${encodeURIComponent(id)}`)
  if (!response.ok) throw new Error(`files answered ${response.status}`)
  saveFile(await response.blob(), name)
}
