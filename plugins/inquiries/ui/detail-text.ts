import type { EditWords } from '@/components/content/edit-text'
import type { Locale } from '@/lib/locale'
import { toward } from '@/lib/particles'

import type { Failure, InquiryReply } from './api'

/** Because of the site itself, so an administrator has to do something about it. */
const OUR_OWN: ReadonlySet<Failure | null> = new Set<Failure>([
  'login',
  'noPassword',
  'noSettings',
  'sender',
  'unknownHost',
  'unreachable',
])

export const isOurOwn = (reason: Failure | null) => OUR_OWN.has(reason)

/** sky@example.com으로, sky@example.kr로 */
const towardAddress = (address: string) =>
  /(com|net)$/i.test(address) ? `${address}으로` : toward(address)

const TEXT = {
  en: {
    alreadyIn: {
      text: 'What you changed since then was not sent. It is still below. Leave only what is new, and press [Send another answer].',
      title: 'Your first answer is in already',
    },
    answered: {
      text: (time: string) =>
        `${time} · What you were writing is still here. It goes out as another answer.`,
      title: (name: string) => `${name} has sent an answer first`,
    },
    answer: 'Answer',
    back: 'Back to inquiries',
    cancel: 'Cancel',
    cause: (reason: Failure | null): string => {
      if (isOurOwn(reason))
        return 'The mail server of the site did not take it.'
      switch (reason) {
        case 'mailboxFull':
          return 'The mailbox of the recipient is full.'
        case 'noAnswer':
          return 'The receiving mail server does not answer.'
        case 'refused':
          return 'The receiving mail server did not take it.'
        case 'restored':
          return 'It stopped when a backup was restored.'
        case 'unknownAddress':
          return 'There is no such address.'
        default:
          return 'The reason is unknown.'
      }
    },
    consent: { given: 'Agreed', label: 'Privacy consent' },
    delete: {
      done: 'Deleted the inquiry.',
      failed: 'Could not delete the inquiry. Try again.',
      label: 'Delete',
      sending: 'Answers that have not gone out yet are not sent.',
      text: 'This deletes the inquiry with its files, answers, the history of their mails, and notes. It does not go to the trash, and cannot be undone.',
      title: 'Delete this inquiry?',
    },
    download: (name: string) => `Download ${name}`,
    downloadFailed: 'Could not download the file. Try again.',
    draftBy: (name: string, time: string) => `Saved by ${name} · ${time}`,
    empty: 'Write an answer.',
    example: 'Write an answer',
    failed: 'Could not load the inquiry',
    /** What people can do about a mail that could not be sent. */
    failureHelp: (reason: Failure | null, canSetUp: boolean): string => {
      if (isOurOwn(reason)) {
        return canSetUp
          ? 'Check Plugins > Mails [Settings], and send it again.'
          : 'Ask a super administrator to check the mail settings.'
      }
      switch (reason) {
        case 'refused':
          return "Change the text and send it again. If that does not help, answer in another way, and change the state to 'Done'."
        case 'restored':
          return 'It may have gone out before, so find out first whether it has arrived.'
        case 'unknownAddress':
          return "If you have answered in another way, change the state to 'Done'."
        default:
          return 'The answer is saved, so send it again later.'
      }
    },
    failureTitle: 'The mail with the answer could not be sent',
    goesTo: (address: string) => `Goes to ${address}`,
    gone: 'This inquiry was deleted, so the answer cannot be saved or sent. Copy what you need of it.',
    handling: {
      assigneeFailed: 'Could not change the assignee. Try again.',
      assigneeSaved: 'Changed the assignee.',
      gone: 'This inquiry was deleted, so it cannot be changed.',
      stateFailed: 'Could not change the state. Try again.',
      stateSaved: 'Changed the state.',
      title: 'Handling',
    },
    inquiry: 'Inquiry',
    joined: {
      text: 'The mail with the previous answer could not be sent, so your new text now follows it. Look it over, and press [Send again].',
      title: 'Joined with the previous answer',
    },
    mail: {
      kept: 'You can save the answer until then.',
      needsPassword: {
        ask: 'Ask a super administrator to enter the mail password again.',
        text: 'Enter the password again in Plugins > Mails [Settings].',
        title: 'Answers cannot be sent now',
      },
      notSetUp: {
        ask: 'Ask a super administrator to set up mails.',
        text: 'Connect a mail server in Plugins > Mails [Settings].',
        title: 'Answers cannot be sent yet',
      },
    },
    member: {
      label: 'Member',
      nameless: 'Member without a name',
      none: 'No member',
      open: 'Open member',
    },
    menuOf: (title: string) => `More for ${title}`,
    missing: {
      back: 'To the inquiries',
      text: 'It may have been deleted or erased already.',
      title: 'Inquiry not found',
    },
    more: 'Another answer',
    person: 'From',
    received: (number: number, time: string) => `#${number} · Received ${time}`,
    replies: {
      failed: 'Not sent',
      sending: 'Sending',
      sent: 'Sent',
    } satisfies Record<InquiryReply['state'], string>,
    restored: {
      text: 'It may have been sent before the backup was restored. If you send it again, the recipient may get the same mail twice.',
      title: 'Send this mail again?',
    },
    retry: 'Try again',
    save: 'Save',
    saved: 'Saved the answer.',
    savedEmpty: 'Deleted the saved answer.',
    saveFailed: 'Could not save the answer. Try again.',
    send: 'Send the answer',
    sendAgain: 'Send again',
    sendFailed: 'Could not send the answer. Try again.',
    sendMore: 'Send another answer',
    sent: 'The answer is in. Its mail is on the way.',
    sentAgain: 'The mail is being sent again.',
    tooLong: 'An answer has at most 10,000 letters.',
  },
  ko: {
    alreadyIn: {
      text: '고친 글은 보내지 않고 아래에 남겨 두었습니다. 더 알릴 내용만 남긴 뒤 [추가 답변 보내기]를 누르세요.',
      title: '먼저 쓴 답변이 이미 등록되었습니다',
    },
    answered: {
      text: (time: string) =>
        `${time} · 쓰던 답변은 그대로 두었습니다. 보내면 추가 답변으로 나갑니다.`,
      title: (name: string) => `${name} 님이 먼저 답변을 보냈습니다`,
    },
    answer: '답변',
    back: '1:1 문의 목록으로',
    cancel: '취소',
    cause: (reason: Failure | null): string => {
      if (isOurOwn(reason)) return '사이트의 메일 서버로 보내지 못했습니다.'
      switch (reason) {
        case 'mailboxFull':
          return '받는 사람의 메일함이 가득 찼습니다.'
        case 'noAnswer':
          return '받는 메일 서버가 응답하지 않습니다.'
        case 'refused':
          return '받는 메일 서버가 이 메일을 받지 않았습니다.'
        case 'restored':
          return '백업을 복원하면서 멈췄습니다.'
        case 'unknownAddress':
          return '없는 주소입니다.'
        default:
          return '까닭을 알 수 없습니다.'
      }
    },
    consent: { given: '동의함', label: '개인정보 동의' },
    delete: {
      done: '문의를 삭제했습니다.',
      failed: '문의를 삭제하지 못했습니다. 다시 시도해 주세요.',
      label: '삭제',
      sending: '아직 나가지 않은 답변은 보내지 않습니다.',
      text: '문의 내용과 첨부 파일, 답변과 답변 메일의 이력, 메모를 모두 지웁니다. 휴지통을 거치지 않아 되돌릴 수 없습니다.',
      title: '문의를 삭제할까요?',
    },
    download: (name: string) => `${name} 내려받기`,
    downloadFailed: '파일을 내려받지 못했습니다. 다시 시도해 주세요.',
    draftBy: (name: string, time: string) => `${name} · ${time}에 저장`,
    empty: '답변을 입력하세요.',
    example: '답변을 쓰세요',
    failed: '문의를 불러오지 못했습니다',
    /** What people can do about a mail that could not be sent. */
    failureHelp: (reason: Failure | null, canSetUp: boolean): string => {
      if (isOurOwn(reason)) {
        return canSetUp
          ? '플러그인 > 메일 [설정]을 확인한 뒤 다시 보내세요.'
          : '최고 관리자에게 메일 설정 확인을 부탁하세요.'
      }
      switch (reason) {
        case 'refused':
          return "글을 고쳐 다시 보내고, 그래도 안 되면 다른 방법으로 답변한 뒤 상태를 '완료'로 바꾸세요."
        case 'restored':
          return '이미 나갔을 수 있으니, 받았는지 먼저 확인하세요.'
        case 'unknownAddress':
          return "다른 방법으로 답변했으면 상태를 '완료'로 바꾸세요."
        default:
          return '답변은 저장되어 있으니 나중에 다시 보내세요.'
      }
    },
    failureTitle: '답변 메일을 보내지 못했습니다',
    goesTo: (address: string) => `${towardAddress(address)} 보냅니다`,
    gone: '문의가 삭제되어 답변을 저장하거나 보낼 수 없습니다. 필요한 부분은 복사해 두세요.',
    handling: {
      assigneeFailed: '담당자를 바꾸지 못했습니다. 다시 시도해 주세요.',
      assigneeSaved: '담당자를 바꿨습니다.',
      gone: '문의가 삭제되어 바꿀 수 없습니다.',
      stateFailed: '상태를 바꾸지 못했습니다. 다시 시도해 주세요.',
      stateSaved: '상태를 바꿨습니다.',
      title: '처리',
    },
    inquiry: '문의',
    joined: {
      text: '앞 답변의 메일을 보내지 못해, 새로 쓴 글을 그 뒤에 붙였습니다. 다듬은 뒤 [다시 보내기]를 누르세요.',
      title: '앞 답변과 이어 붙였습니다',
    },
    mail: {
      kept: '쓴 답변은 저장해 둘 수 있습니다.',
      needsPassword: {
        ask: '최고 관리자에게 메일 비밀번호를 다시 넣어 달라고 부탁하세요.',
        text: '플러그인 > 메일 [설정]에서 비밀번호를 다시 넣으세요.',
        title: '지금 답변을 보낼 수 없습니다',
      },
      notSetUp: {
        ask: '최고 관리자에게 메일 설정을 부탁하세요.',
        text: '플러그인 > 메일 [설정]에서 메일 서버를 연결하세요.',
        title: '아직 답변을 보낼 수 없습니다',
      },
    },
    member: {
      label: '회원',
      nameless: '이름 없는 회원',
      none: '회원 아님',
      open: '회원 보기',
    },
    menuOf: (title: string) => `${title} 더 보기`,
    missing: {
      back: '문의 목록으로',
      text: '이미 지웠거나 파기한 문의일 수 있습니다.',
      title: '문의를 찾을 수 없습니다',
    },
    more: '추가 답변',
    person: '문의한 사람',
    received: (number: number, time: string) => `#${number} · ${time} 접수`,
    replies: { failed: '보내지 못함', sending: '보내는 중', sent: '보냄' },
    restored: {
      text: '복원하기 전에 이미 나간 메일일 수 있습니다. 다시 보내면 받는 사람이 같은 메일을 두 번 받을 수 있습니다.',
      title: '이 메일을 다시 보낼까요?',
    },
    retry: '다시 시도',
    save: '저장',
    saved: '답변을 저장했습니다.',
    savedEmpty: '저장한 답변을 지웠습니다.',
    saveFailed: '답변을 저장하지 못했습니다. 다시 시도해 주세요.',
    send: '답변 보내기',
    sendAgain: '다시 보내기',
    sendFailed: '답변을 보내지 못했습니다. 다시 시도해 주세요.',
    sendMore: '추가 답변 보내기',
    sent: '답변을 등록했습니다. 메일을 보내는 중입니다.',
    sentAgain: '메일을 다시 보내고 있습니다.',
    tooLong: '답변은 10,000자까지 쓸 수 있습니다.',
  },
}

export type DetailText = (typeof TEXT)['ko']
export const detailText = (locale: Locale): DetailText => TEXT[locale]

/** What the dialogs about a draft say that someone else has saved first. */
const DRAFT = {
  en: {
    changed: (who: string, time: string) =>
      `${who} saved an answer at ${time}.`,
    save: {
      kept: (who: string) =>
        `What you wrote is still here. "Save anyway" replaces the answer that ${who} saved with yours.`,
      save: 'Save anyway',
    },
    saved: 'the answer',
    send: {
      kept: (who: string) =>
        `"Send anyway" sends what you wrote by mail, and deletes the answer that ${who} saved.`,
      save: 'Send anyway',
    },
    title: 'Someone else saved an answer first',
  },
  ko: {
    changed: (who: string, time: string) =>
      `${who} 관리자가 ${time}에 답변을 저장했습니다.`,
    save: {
      kept: (who: string) =>
        `내가 쓴 내용은 그대로 있습니다. [그래도 저장]을 누르면 ${who} 관리자가 저장한 답변이 내 내용으로 바뀝니다.`,
      save: '그래도 저장',
    },
    saved: '답변과',
    send: {
      kept: (who: string) =>
        `[그래도 보내기]를 누르면 내가 쓴 내용을 메일로 보내고, ${who} 관리자가 저장한 답변은 지워집니다.`,
      save: '그래도 보내기',
    },
    title: '다른 관리자가 먼저 저장했습니다',
  },
}

export const draftWords = (
  base: EditWords,
  what: 'save' | 'send',
  locale: Locale,
): EditWords => {
  const { changed, title } = DRAFT[locale]
  return { ...base, ...DRAFT[locale][what], changed, title }
}

/** Fits "… differs from {this} that … saved". */
export const savedAnswer = (locale: Locale) => DRAFT[locale].saved
