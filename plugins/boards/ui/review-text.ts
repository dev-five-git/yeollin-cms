import type { Locale } from '@/lib/locale'

const TEXT = {
  en: {
    apart: {
      edited: 'Being changed',
      rejected: 'Changes rejected',
      requested: 'Changes in review',
    },
    applying: {
      confirm: 'Save',
      note: 'Visitors get the changes in place of what they see now, with translations and attachments.',
      noteFirst: (time: string) =>
        `What goes online at ${time} becomes what was changed, with translations and attachments.`,
      title: 'Show all of the changes as well?',
    },
    approval: {
      ask: 'Request approval',
      askAgain: 'Request again',
      asked: 'Requested the approval.',
      cancel: 'Cancel request',
      cancelFailed: 'Could not cancel the request. Try again.',
      cancelled: 'Cancelled the request.',
    },
    cancel: 'Cancel',
    changedBy: (person: string, time: string) =>
      `Changed by ${person} at ${time}`,
    changedRow: 'Changes',
    compare: {
      after: 'Changed',
      approved: 'Compare with the approved one',
      before: 'On the site now',
      beforeApproved: 'Approved',
      close: 'Close',
      complete: (language: string) => `${language} translation complete`,
      done: 'Yes',
      empty: 'Empty',
      failed: 'Could not load the changes. Try again.',
      formatOnly:
        'The words are the same. The format, a link, or an image has changed.',
      note: 'Shows only what differs from the site now. An approval changes all of it at once.',
      noteApproved:
        'Shows only what differs from the approved one. An approval changes all of it at once.',
      noteFree:
        'Shows only what differs from the site now. Saving changes all of it at once.',
      open: 'Compare with the site',
      otherFile: 'These are other files with the same names.',
      same: 'Nothing differs.',
      title: 'What has changed',
      undone: 'No',
      until: (day: string) => `Until ${day}`,
    },
    drop: {
      confirm: 'Discard',
      done: 'Discarded the changes.',
      failed: 'Could not discard the changes. Try again.',
      note: 'It goes back to what the site shows now. Attachments that came with the changes are deleted as well, and this cannot be undone.',
      noteApproved:
        'It goes back to what was approved. Attachments that came with the changes are deleted as well, and this cannot be undone.',
      open: 'Discard changes',
      title: 'Discard the changes?',
    },
    effects: {
      cancelPlan: (time: string) =>
        `It will not appear at ${time}. What was approved is gone, and only the changes stay as a draft. Publishing it needs another approval.`,
      cancelPlanOnly: (time: string) =>
        `It will not appear at ${time}. What is written stays as a draft. Publishing it needs another approval.`,
      deleteMany: (count: number) =>
        `${count} of them come back only with their changes, as drafts.`,
      deleteOne: 'Restoring it brings back only the changes, as a draft.',
      keep: 'To keep what is on the site, press [Discard changes] first.',
      keepApproved: 'To keep what was approved, press [Discard changes] first.',
      keepRequested:
        'To keep what is on the site, press [Cancel request] and [Discard changes] first.',
      keepRequestedApproved:
        'To keep what was approved, press [Cancel request] and [Discard changes] first.',
      hidden:
        'It is not on the site any more. What was public is gone, and only the changes stay for you to go on.',
      unpublish:
        'The site stops showing it at once. What is public now is gone, and only the changes stay for you to go on.',
      unpublishMany: (count: number) =>
        `${count} of them keep only their changes. What is public now is gone.`,
    },
    list: {
      asked: (count: number) => `Requested the approval of ${count}.`,
      failed: (count: number) =>
        `Could not request the approval of ${count}. Try again.`,
      refused: (count: number, language: string) =>
        `Could not request the approval of ${count}. Check the ${language} title and body.`,
    },
    needsApproval: 'Posts of this board need an approval',
    notices: {
      applying: 'Saving shows all of the changes on the site at once',
      applyingPlanned: 'Saving puts all of the changes into the scheduled post',
      applyingNote: (person: string, time: string) =>
        `${person} made the last change at ${time}. If you do not want them, press [Discard changes].`,
      applyingNoteGone: (time: string) =>
        `A deleted account made the last change at ${time}. If you do not want them, press [Discard changes].`,
      edited: 'The site still shows what was there before',
      editedHidden: 'Nobody has approved the changes yet',
      editedNote:
        'The changes appear once you press [Request approval] and somebody approves them.',
      ended:
        'Move the last day, or turn off "Set a last day", and request an approval. It shows again once that is approved.',
      planned: (time: string) => `What was approved appears at ${time}`,
      plannedNote:
        'The changes take its place once you press [Request approval] and somebody approves them. If the time comes before, what was approved appears.',
      reason: (reason: string) => `Reason: ${reason}`,
      rejected: (person: string, time: string) =>
        `Rejected · ${person} · ${time}`,
      rejectedChanges: (person: string, time: string) =>
        `The changes were rejected · ${person} · ${time}`,
      requested: (time: string) =>
        `Waiting for an approval · requested at ${time}`,
      requestedChanges: (time: string) =>
        `The changes wait for an approval · requested at ${time}`,
      requestedNote:
        'Nobody can change it until then. [Cancel request] makes it a draft again, so you can go on.',
      requestedChangesNote:
        'To go on with the changes, press [Cancel request]. They stay.',
      stillPlanned: (time: string) =>
        `What was approved still appears at ${time}.`,
      stillShown: 'The site still shows what was there before.',
    },
    reasons: {
      APPROVAL_DISABLED:
        'Posts of this board need no approval any more. Reload the page and publish it.',
      APPROVAL_REQUIRED:
        'Posts of this board need an approval now. Reload the page and request it.',
      IN_REVIEW:
        'Someone has requested an approval, so it cannot be changed now. What you wrote is still on the screen.',
      NO_CHANGES: 'Nothing differs from what is on the site.',
      REVIEW_GONE: 'Someone has already decided about this request.',
    },
    saveChanges: 'Save changes',
  },
  ko: {
    apart: {
      edited: '고치는 중',
      rejected: '수정 반려',
      requested: '수정 검토 요청',
    },
    applying: {
      confirm: '저장',
      note: '지금 사이트에 보이는 내용이 고치던 내용으로 바뀝니다. 번역과 첨부 파일도 함께 바뀝니다.',
      noteFirst: (time: string) =>
        `${time}에 올라갈 내용이 고치던 내용으로 바뀝니다. 번역과 첨부 파일도 함께 바뀝니다.`,
      title: '고치던 내용도 함께 반영할까요?',
    },
    approval: {
      ask: '검토 요청',
      askAgain: '다시 검토 요청',
      asked: '검토를 요청했습니다.',
      cancel: '요청 취소',
      cancelFailed: '요청을 취소하지 못했습니다. 다시 시도하세요.',
      cancelled: '검토 요청을 취소했습니다.',
    },
    cancel: '취소',
    changedBy: (person: string, time: string) => `${person} · ${time}에 고침`,
    changedRow: '고친 내용',
    compare: {
      after: '고친 내용',
      approved: '승인된 내용과 비교',
      before: '지금 공개된 내용',
      beforeApproved: '승인된 내용',
      close: '닫기',
      complete: (language: string) => `${language} 번역 완료`,
      done: '체크함',
      empty: '비어 있음',
      failed: '바뀐 곳을 불러오지 못했습니다. 다시 시도하세요.',
      formatOnly: '글자는 같고 서식이나 링크, 이미지가 바뀌었습니다.',
      note: '지금 공개된 내용과 다른 칸만 보여 줍니다. 승인하면 고친 내용으로 한꺼번에 바뀝니다.',
      noteApproved:
        '승인된 내용과 다른 칸만 보여 줍니다. 승인하면 고친 내용으로 한꺼번에 바뀝니다.',
      noteFree:
        '지금 공개된 내용과 다른 칸만 보여 줍니다. 저장하면 고친 내용으로 한꺼번에 바뀝니다.',
      open: '공개된 내용과 비교',
      otherFile: '이름이 같은 다른 파일입니다.',
      same: '다른 칸이 없습니다.',
      title: '바뀐 곳 보기',
      undone: '체크 안 함',
      until: (day: string) => `${day}까지`,
    },
    drop: {
      confirm: '버리기',
      done: '고친 내용을 버렸습니다.',
      failed: '고친 내용을 버리지 못했습니다. 다시 시도하세요.',
      note: '지금 사이트에 보이는 내용으로 돌아갑니다. 고치면서 새로 올린 첨부 파일도 지워지고, 되돌릴 수 없습니다.',
      noteApproved:
        '승인된 내용으로 돌아갑니다. 고치면서 새로 올린 첨부 파일도 지워지고, 되돌릴 수 없습니다.',
      open: '고친 내용 버리기',
      title: '고친 내용을 버릴까요?',
    },
    effects: {
      cancelPlan: (time: string) =>
        `${time}에 올라가지 않습니다. 승인된 내용은 사라지고, 고치던 내용만 초안으로 남습니다. 다시 게시하려면 승인을 받아야 합니다.`,
      cancelPlanOnly: (time: string) =>
        `${time}에 올라가지 않습니다. 쓴 내용은 초안으로 남습니다. 다시 게시하려면 승인을 받아야 합니다.`,
      deleteMany: (count: number) =>
        `이 중 ${count}건은 복원하면 고치던 내용만 초안으로 돌아옵니다.`,
      deleteOne: '복원하면 고치던 내용만 초안으로 돌아옵니다.',
      keep: '공개된 내용을 남기려면 먼저 [고친 내용 버리기]를 누르세요.',
      keepApproved:
        '승인된 내용을 남기려면 먼저 [고친 내용 버리기]를 누르세요.',
      keepRequested:
        '공개된 내용을 남기려면 먼저 [요청 취소]와 [고친 내용 버리기]를 누르세요.',
      keepRequestedApproved:
        '승인된 내용을 남기려면 먼저 [요청 취소]와 [고친 내용 버리기]를 누르세요.',
      hidden:
        '이미 사이트에 보이지 않습니다. 공개됐던 내용은 사라지고, 고치던 내용만 남아 이어서 쓸 수 있습니다.',
      unpublish:
        '사이트에서 바로 보이지 않습니다. 지금 공개된 내용은 사라지고, 고치던 내용만 남아 이어서 쓸 수 있습니다.',
      unpublishMany: (count: number) =>
        `이 중 ${count}건은 고치던 내용만 남고, 지금 공개된 내용은 사라집니다.`,
    },
    list: {
      asked: (count: number) => `${count}건의 검토를 요청했습니다.`,
      failed: (count: number) =>
        `${count}건의 검토를 요청하지 못했습니다. 다시 시도하세요.`,
      refused: (count: number, language: string) =>
        `${count}건의 검토를 요청하지 못했습니다. ${language} 제목과 본문을 확인하세요.`,
    },
    needsApproval: '승인 절차를 쓰는 게시판입니다',
    notices: {
      applying: '저장하면 고치던 내용이 모두 사이트에 바로 반영됩니다',
      applyingPlanned: '저장하면 고치던 내용이 모두 예약된 글에 반영됩니다',
      applyingNote: (person: string, time: string) =>
        `${person} 관리자가 ${time}에 마지막으로 고쳤습니다. 원하지 않으면 [고친 내용 버리기]를 누르세요.`,
      applyingNoteGone: (time: string) =>
        `지운 관리자 계정이 ${time}에 마지막으로 고쳤습니다. 원하지 않으면 [고친 내용 버리기]를 누르세요.`,
      edited: '사이트에는 아직 예전 내용이 보입니다',
      editedHidden: '고친 내용을 아직 승인받지 않았습니다',
      editedNote: '고친 내용은 [검토 요청]을 보내고 승인된 뒤에 바뀝니다.',
      ended:
        '끝나는 날을 늘리거나 [끝나는 날 정하기]를 끄고 검토 요청을 보내세요. 승인되면 다시 보입니다.',
      planned: (time: string) => `승인된 내용이 ${time}에 올라갑니다`,
      plannedNote:
        '고친 내용은 [검토 요청]을 보내고 승인된 뒤에 바뀝니다. 그 전에 시각이 되면 승인된 내용이 그대로 올라갑니다.',
      reason: (reason: string) => `사유: ${reason}`,
      rejected: (person: string, time: string) =>
        `반려되었습니다 · ${person} · ${time}`,
      rejectedChanges: (person: string, time: string) =>
        `고친 내용이 반려되었습니다 · ${person} · ${time}`,
      requested: (time: string) => `검토를 기다리는 중입니다 · ${time} 요청`,
      requestedChanges: (time: string) =>
        `고친 내용의 검토를 기다리는 중입니다 · ${time} 요청`,
      requestedNote:
        '검토 요청 중에는 고칠 수 없습니다. [요청 취소]를 누르면 초안으로 돌아가 다시 고칠 수 있습니다.',
      requestedChangesNote:
        '더 고치려면 [요청 취소]를 누르세요. 고친 내용은 남습니다.',
      stillPlanned: (time: string) =>
        `승인된 내용은 ${time}에 그대로 올라갑니다.`,
      stillShown: '사이트에는 아직 예전 내용이 보입니다.',
    },
    reasons: {
      APPROVAL_DISABLED:
        '이 게시판은 이제 승인 절차를 쓰지 않습니다. 새로 고친 뒤 게시하세요.',
      APPROVAL_REQUIRED:
        '이 게시판은 이제 승인 절차를 씁니다. 새로 고친 뒤 검토를 요청하세요.',
      IN_REVIEW:
        '다른 관리자가 이 글의 검토를 요청해 지금은 고칠 수 없습니다. 내가 쓴 내용은 화면에 남아 있습니다.',
      NO_CHANGES: '지금 공개된 내용과 다른 점이 없습니다.',
      REVIEW_GONE: '다른 관리자가 먼저 처리한 요청입니다.',
    },
    saveChanges: '고친 내용 저장',
  },
}

/** Of the badges for changes that visitors do not see yet. */
export const CHANGE_TONES = {
  edited: 'neutral',
  rejected: 'error',
  requested: 'warning',
} as const

export type ReviewText = (typeof TEXT)['ko']

/** Words about approving posts, and changes that visitors do not see yet. */
export const reviewText = (locale: Locale): ReviewText => TEXT[locale]
