import type { Locale } from '@/lib/locale'

import type { MailStatus, NotAgain, Reason } from './api'

const TEXT = {
  en: {
    actions: 'Actions',
    again: {
      confirm: 'Send again',
      label: 'Send again',
      needsPassword: 'Enter the password again before you send it.',
      notSetUp: 'Set up the mail server before you send it again.',
      sending: 'The mail is being sent again.',
      failed: 'Could not send it again. Try again shortly.',
      text: 'It may have been sent before the backup was restored. If you send it again, the recipient may get the same mail twice.',
      title: 'Send this mail again?',
    },
    attempts: (count: number) => `${count} attempts`,
    cancel: 'Cancel',
    clear: 'Clear conditions',
    columns: {
      recipient: 'Recipient',
      result: 'Result',
      template: 'Template',
      time: 'Sent at',
    },
    days: {
      7: 'Last 7 days',
      30: 'Last 30 days',
      90: 'Last 90 days',
    } as Record<number, string>,
    empty: 'No mails were sent yet',
    everyResult: 'All results',
    needsPassword: {
      text: 'Enter the password again in [Mail settings], then resend the failed mails.',
      title: 'No mails can be sent now',
    },
    nobody: {
      text: 'Check that it is the whole address. Mails are not in the history anymore after 90 days.',
      title: 'No mails were sent to this address',
    },
    notAgain: {
      expired: 'The link has expired, so it cannot be sent again',
      tooLate: 'It cannot be sent again after 7 days',
    } satisfies Record<NotAgain, string>,
    notSetUp: {
      text: 'Connect a mail server in [Mail settings], and send the mails below again.',
      title: 'Mails cannot be sent yet',
    },
    oldTemplate: 'No longer in use',
    period: 'Period',
    reasons: {
      failed: 'Could not be sent',
      login: 'Mail server refused the sign-in',
      mailboxFull: 'Mailbox is full',
      noAnswer: 'No answer from the receiving server',
      noPassword: 'Mail password has to be entered again',
      noSettings: 'No mail settings',
      refused: 'Receiving server refused it',
      restored: 'Stopped, a backup was restored',
      sender: 'Mail server refused the sender',
      unknownAddress: 'No such address',
      unknownHost: 'Could not connect to the mail server',
      unreachable: 'Could not connect to the mail server',
    } satisfies Record<Reason, string>,
    result: 'Result',
    results: {
      failed: 'Failed',
      replaced: 'Sent again',
      sending: 'Sending',
      sent: 'Sent',
    } satisfies Record<MailStatus, string>,
    search: 'Search by the whole address',
    total: (count: number) => `${count.toLocaleString()} in all`,
    trying: (attempt: number) => `Trying again · attempt ${attempt}`,
  },
  ko: {
    actions: '할 일',
    again: {
      confirm: '다시 보내기',
      label: '다시 보내기',
      needsPassword: '비밀번호를 다시 넣은 뒤 보내세요.',
      notSetUp: '메일 설정을 한 뒤 다시 보내세요.',
      sending: '메일을 다시 보내고 있습니다.',
      failed: '다시 보내지 못했습니다. 잠시 뒤에 다시 시도하세요.',
      text: '복원하기 전에 이미 나간 메일일 수 있습니다. 다시 보내면 받는 사람이 같은 메일을 두 번 받을 수 있습니다.',
      title: '이 메일을 다시 보낼까요?',
    },
    attempts: (count: number) => `${count}번 시도`,
    cancel: '취소',
    clear: '조건 지우기',
    columns: {
      recipient: '받는 사람',
      result: '결과',
      template: '템플릿',
      time: '보낸 일시',
    },
    days: { 7: '최근 7일', 30: '최근 30일', 90: '최근 90일' } as Record<
      number,
      string
    >,
    empty: '아직 보낸 메일이 없습니다',
    everyResult: '결과 전체',
    needsPassword: {
      text: '[메일 설정]에서 비밀번호를 다시 넣은 뒤 실패한 메일을 다시 보내세요.',
      title: '지금 메일을 보낼 수 없습니다',
    },
    nobody: {
      text: '주소 전체를 정확히 썼는지 확인하세요. 90일이 지난 메일은 이력에 남아 있지 않습니다.',
      title: '이 주소로 보낸 메일이 없습니다',
    },
    notAgain: {
      expired: '링크가 만료되어 다시 보낼 수 없습니다',
      tooLate: '7일이 지나 다시 보낼 수 없습니다',
    },
    notSetUp: {
      text: '[메일 설정]에서 메일 서버를 연결한 뒤 아래 메일을 다시 보내세요.',
      title: '아직 메일을 보낼 수 없습니다',
    },
    oldTemplate: '지금은 쓰지 않는 템플릿',
    period: '기간',
    reasons: {
      failed: '보내지 못함',
      login: '메일 서버 로그인 실패',
      mailboxFull: '메일함이 가득 참',
      noAnswer: '받는 서버 응답 없음',
      noPassword: '메일 비밀번호를 다시 넣어야 함',
      noSettings: '메일 설정이 없음',
      refused: '받는 서버가 거절함',
      restored: '백업을 복원해서 멈춤',
      sender: '보내는 주소를 메일 서버가 거절함',
      unknownAddress: '없는 주소',
      unknownHost: '메일 서버에 연결하지 못함',
      unreachable: '메일 서버에 연결하지 못함',
    },
    result: '결과',
    results: {
      failed: '실패',
      replaced: '다시 보냄',
      sending: '보내는 중',
      sent: '보냄',
    },
    search: '받는 주소 전체로 검색',
    total: (count: number) => `총 ${count.toLocaleString()}건`,
    trying: (attempt: number) => `다시 시도하는 중 · ${attempt}번째`,
  },
}

export type HistoryText = (typeof TEXT)['ko']

export const historyText = (locale: Locale): HistoryText => TEXT[locale]
