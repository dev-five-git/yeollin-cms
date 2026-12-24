import type { Locale } from '@/lib/locale'

const TEXT = {
  en: {
    again: {
      note: 'Look at the new content and approve it again.',
      reason: 'It has changed since the request. Look at it again.',
      title: 'It has changed since the request',
    },
    all: 'All',
    approve: 'Approve',
    approveMany: 'Approve all',
    asked: (person: string, time: string) =>
      `${person} · requested an approval at ${time}`,
    atOnce: 'At once, when approved',
    attached: (name: string) => `Download ${name}`,
    backToList: 'Back to the requests',
    before: 'Look at these before you approve',
    cancel: 'Cancel',
    cancelled: 'The request was cancelled.',
    altOf: (alt: string) => `Alternative text: ${alt}`,
    changedFields: (fields: string) => `Changed: ${fields}.`,
    changedNow: 'Changes at once, when approved',
    compare: 'See what has changed',
    decided: {
      approve: (count: number) => `Approved ${count}.`,
      reject: (count: number) => `Rejected ${count}.`,
    },
    editPlannedTitle: 'This request changes a scheduled post',
    editTitle: 'This request changes a published post',
    empty: {
      rejected: 'Nothing is rejected',
      requested: 'Nothing waits for an approval',
    },
    failed: 'Could not load it. Try again.',
    failedTo: {
      approve: 'Could not approve. Try again.',
      reject: 'Could not reject. Try again.',
    },
    handled: {
      approved: (person: string, time: string) =>
        `${person} approved it before you, so it no longer waits. (${time})`,
      reason: 'Another administrator was faster.',
      rejected: (person: string, time: string) =>
        `${person} rejected it before you, so it no longer waits. (${time})`,
      title: 'Someone has already decided',
    },
    info: 'Request',
    kinds: { edit: 'Change', new: 'New post' },
    late: {
      bulk: (count: number) =>
        `The planned time of ${count} is over, so an approval publishes ${count === 1 ? 'it' : 'them'} at once.`,
      mark: 'planned time is over',
      note: 'An approval publishes it at once.',
      title: 'Its planned time is over',
    },
    list: {
      rejected: (count: number) => `${count} rejected`,
      requested: (count: number) =>
        `${count} ${count === 1 ? 'request' : 'requests'}`,
    },
    many: (count: number) =>
      `Only the latest ${count} are here. The others follow once these are decided.`,
    manyNote:
      'New posts go online as planned, and changes replace what is there at once.',
    manyPlanned: 'Scheduled posts appear at their time.',
    me: (person: string) => `${person} (me)`,
    more: (count: number) => `and ${count} more`,
    over: {
      bulk: (count: number) =>
        `The last day of ${count} is over, so the site does not show ${count === 1 ? 'it' : 'them'} even when approved.`,
      mark: 'last day is over',
      note: 'The site does not show it even when approved. Reject it to have the day changed.',
      title: 'Its time on the site is over',
    },
    own: 'Another administrator approves or rejects what I have requested.',
    noAlt: 'No alternative text',
    ownReason: 'It is my own request.',
    partly: {
      approve: (done: number, left: number) =>
        `${done ? `Approved ${done}. ` : ''}Could not approve ${left}.`,
      reject: (done: number, left: number) =>
        `${done ? `Rejected ${done}. ` : ''}Could not reject ${left}.`,
    },
    question: {
      approve: (count: number) =>
        count === 1 ? 'Approve it?' : `Approve ${count} posts?`,
      reject: (count: number) =>
        count === 1 ? 'Reject it?' : `Reject ${count} posts?`,
    },
    reason: 'Reason',
    reasonFor: (count: number) => `Reason · the same for all ${count}`,
    reasonHelp:
      'Once the writer has changed it and asks again, it is back among the requests.',
    reasonMissing: 'Enter a reason.',
    reject: 'Reject',
    rejectedBy: (person: string, time: string) =>
      `rejected by ${person} at ${time}`,
    rejectInfo: 'Rejection',
    rejectMany: 'Reject all',
    rows: {
      board: 'Board',
      category: 'Category',
      kind: 'Kind',
      languages: 'Languages',
      method: 'Publishing',
      period: 'Period',
      person: 'By',
      pinned: 'Pin',
      rejected: 'Rejected',
      time: 'Requested',
    },
    select: (title: string) => `Select ${title}`,
    selectAll: 'Select all',
    sooner: {
      bulk: (count: number) =>
        `${count} of them no longer ${count === 1 ? 'waits' : 'wait'} for the planned time, so an approval publishes ${count === 1 ? 'it' : 'them'} at once.`,
      mark: 'no longer scheduled',
      note: (time: string) => `It does not wait until ${time} any more.`,
      title: 'An approval publishes it at once',
    },
    state: 'State',
    states: { rejected: 'Rejected', requested: 'Waiting' },
    sure: {
      approve: (count: number) => `Approve ${count}`,
      reject: (count: number) => `Reject ${count}`,
    },
    stillPlanned: (time: string) =>
      `Without an approval, what was approved before still appears at ${time}.`,
    stillShown: 'Until an approval, the site shows what was there before.',
    title: 'Approvals',
    unfinished:
      'The title, the body, or the alternative text is missing. Reject it to have it written.',
    until: (day: string) => `Until ${day}`,
    waitingEdit: 'Change to a published post',
    waitingPlanned: 'Change to a scheduled post',
  },
  ko: {
    again: {
      note: '새 내용을 확인하고 다시 승인하세요.',
      reason: '요청한 뒤에 내용이 바뀌었습니다. 다시 확인하세요.',
      title: '요청한 뒤에 내용이 바뀌었습니다',
    },
    all: '전체',
    approve: '승인',
    approveMany: '일괄 승인',
    asked: (person: string, time: string) => `${person} · ${time} 검토 요청`,
    atOnce: '승인하면 바로 게시',
    attached: (name: string) => `${name} 내려받기`,
    backToList: '요청 목록으로',
    before: '승인하기 전에 확인하세요',
    cancel: '취소',
    cancelled: '요청이 취소되었습니다.',
    altOf: (alt: string) => `대체 텍스트: ${alt}`,
    changedFields: (fields: string) => `바뀐 칸: ${fields}.`,
    changedNow: '승인하면 바로 바뀜',
    compare: '바뀐 곳 보기',
    decided: {
      approve: (count: number) => `${count}건을 승인했습니다.`,
      reject: (count: number) => `${count}건을 반려했습니다.`,
    },
    editPlannedTitle: '예약된 글을 고친 요청입니다',
    editTitle: '게시된 글을 고친 요청입니다',
    empty: {
      rejected: '반려한 글이 없습니다',
      requested: '검토 요청이 없습니다',
    },
    failed: '내용을 불러오지 못했습니다. 다시 시도하세요.',
    failedTo: {
      approve: '승인하지 못했습니다. 다시 시도하세요.',
      reject: '반려하지 못했습니다. 다시 시도하세요.',
    },
    handled: {
      approved: (person: string, time: string) =>
        `${person} 님이 먼저 승인해서 승인 대기 목록에서 빠졌습니다. (${time})`,
      reason: '다른 관리자가 먼저 처리했습니다.',
      rejected: (person: string, time: string) =>
        `${person} 님이 먼저 반려해서 승인 대기 목록에서 빠졌습니다. (${time})`,
      title: '이미 처리된 글입니다',
    },
    info: '요청 정보',
    kinds: { edit: '수정', new: '새 글' },
    late: {
      bulk: (count: number) =>
        `이 중 ${count}건은 예약 시각이 지나 승인하면 바로 게시됩니다.`,
      mark: '예약 시각 지남',
      note: '승인하면 바로 게시됩니다.',
      title: '예약 시각이 지났습니다',
    },
    list: {
      rejected: (count: number) => `반려 ${count}건`,
      requested: (count: number) => `검토 요청 ${count}건`,
    },
    many: (count: number) =>
      `최근 ${count}건만 보입니다. 처리하면 다음 글이 나옵니다.`,
    manyNote:
      '승인하면 새 글은 게시 방식대로 올라가고, 고친 글은 바로 바뀝니다.',
    manyPlanned: '예약 게시 글은 예약 시각에 올라갑니다.',
    me: (person: string) => `${person} (나)`,
    more: (count: number) => `외 ${count}건`,
    over: {
      bulk: (count: number) =>
        `이 중 ${count}건은 끝나는 날이 지나 승인해도 사이트에 보이지 않습니다.`,
      mark: '끝나는 날 지남',
      note: '승인해도 사이트에 보이지 않습니다. 끝나는 날을 고치려면 반려하세요.',
      title: '게시 기간이 끝났습니다',
    },
    own: '내가 검토 요청한 글은 다른 관리자가 승인하거나 반려합니다.',
    noAlt: '대체 텍스트 없음',
    ownReason: '내가 검토 요청한 글입니다.',
    partly: {
      approve: (done: number, left: number) =>
        `${done ? `${done}건을 승인했습니다. ` : ''}${left}건은 승인하지 못했습니다.`,
      reject: (done: number, left: number) =>
        `${done ? `${done}건을 반려했습니다. ` : ''}${left}건은 반려하지 못했습니다.`,
    },
    question: {
      approve: (count: number) =>
        count === 1 ? '승인할까요?' : `${count}건을 승인할까요?`,
      reject: (count: number) =>
        count === 1 ? '반려할까요?' : `${count}건을 반려할까요?`,
    },
    reason: '반려 사유',
    reasonFor: (count: number) =>
      `반려 사유 · 고른 ${count}건에 같은 사유로 보냅니다`,
    reasonHelp: '작성자가 고쳐서 다시 검토 요청하면 승인 대기로 돌아옵니다.',
    reasonMissing: '반려 사유를 입력하세요.',
    reject: '반려',
    rejectedBy: (person: string, time: string) => `${person} 반려 ${time}`,
    rejectInfo: '반려 정보',
    rejectMany: '일괄 반려',
    rows: {
      board: '게시판',
      category: '분류',
      kind: '종류',
      languages: '언어',
      method: '게시 방식',
      period: '게시 기간',
      person: '요청자',
      pinned: '상단 고정',
      rejected: '반려',
      time: '요청일',
    },
    select: (title: string) => `${title} 선택`,
    selectAll: '전체 선택',
    sooner: {
      bulk: (count: number) =>
        `이 중 ${count}건은 예약을 바로 게시로 바꿔 승인하면 바로 게시됩니다.`,
      mark: '바로 게시로 바꿈',
      note: (time: string) => `예약된 ${time}까지 기다리지 않습니다.`,
      title: '승인하면 바로 게시됩니다',
    },
    state: '상태',
    states: { rejected: '반려', requested: '승인 대기' },
    sure: {
      approve: (count: number) => `${count}건 승인`,
      reject: (count: number) => `${count}건 반려`,
    },
    stillPlanned: (time: string) =>
      `승인하지 않으면 승인된 내용이 ${time}에 그대로 올라갑니다.`,
    stillShown: '승인하기 전까지 사이트에는 예전 내용이 보입니다.',
    title: '승인 관리',
    unfinished:
      '제목이나 본문, 대체 텍스트가 비어 있습니다. 반려해서 채우게 하세요.',
    until: (day: string) => `${day}까지`,
    waitingEdit: '게시된 글 수정',
    waitingPlanned: '예약된 글 수정',
  },
}

export type ApprovalsText = (typeof TEXT)['ko']

export const approvalsText = (locale: Locale): ApprovalsText => TEXT[locale]
