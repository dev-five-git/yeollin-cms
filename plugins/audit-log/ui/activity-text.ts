import type { Locale } from '@/lib/locale'

import type { AuditAction, RecordKind } from './api'

const records = (count: number) =>
  `${count.toLocaleString()} ${count === 1 ? 'record' : 'records'}`

const TEXT = {
  en: {
    amounts: {
      access: (count: number) =>
        `${count.toLocaleString()} ${count === 1 ? 'visit' : 'visits'}`,
      change: (count: number) =>
        `${count.toLocaleString()} ${count === 1 ? 'change' : 'changes'} of settings and accounts`,
      personal: (count: number) => `${records(count)} of personal data`,
    },
    action: 'Action',
    actions: {
      accountCreated: 'Account created',
      addressRefused: 'IP not allowed',
      approved: 'Approved',
      created: 'Created',
      deleted: 'Deleted',
      purged: 'Deleted for good',
      restored: 'Restored',
      downloaded: 'Downloaded',
      edited: 'Changed',
      editsDropped: 'Changes discarded',
      locked: 'Locked',
      otpDisabled: 'Two-step off',
      otpReset: 'Two-step reset',
      passwordReset: 'Password reset',
      published: 'Published',
      recovered: 'Recovery command',
      rejected: 'Rejected',
      renamed: 'Renamed',
      reviewCancelled: 'Request cancelled',
      reviewRequested: 'Approval requested',
      roleChanged: 'Role changed',
      secondStepFailed: 'Second step failed',
      sent: 'Sent',
      settingsChanged: 'Settings changed',
      signedIn: 'Success',
      signedOut: 'Signed out',
      signInFailed: 'Failed',
      unpublished: 'Unpublished',
      uploaded: 'Uploaded',
      viewed: 'Viewed',
    } satisfies Record<AuditAction, string>,
    address: 'IP address',
    allActions: 'All actions',
    allPeople: 'All administrators',
    allResults: 'All results',
    allTime: 'Whole time',
    browser: 'Browser',
    changes: 'Changes',
    close: 'Close',
    conditions: 'Conditions',
    detail: 'Record',
    download: 'Download Excel',
    downloaded: (count: number) =>
      `Downloaded the Excel file (${records(count)}).`,
    empty: 'No records in this period',
    exportNote:
      'The records tell who was where and when, so the activity log keeps the reason.',
    keptFor: (years: number) =>
      `Kept for ${years} ${years === 1 ? 'year' : 'years'}`,
    kinds: {
      access: 'Visits',
      change: 'Settings and accounts',
      personal: 'Personal data',
    } satisfies Record<RecordKind, string>,
    menu: 'More',
    name: 'Name',
    notKept: 'Not recorded',
    once: {
      addressRefused:
        'Repeated attempts from this address are recorded once in 5 minutes. There may have been more, also with other usernames.',
      locked:
        'Repeated attempts while locked are recorded once in 5 minutes. There may have been more.',
      unknown:
        'Repeated attempts from this address with unknown usernames are recorded once in 5 minutes. There may have been more.',
    },
    other: 'Other',
    numbers: (count: number) =>
      `${count.toLocaleString()} ${count === 1 ? 'response' : 'responses'}`,
    open: (time: string) => `Record of ${time}`,
    period: 'Period',
    person: 'Administrator',
    reason: 'Reason',
    result: 'Result',
    search: 'Search in the targets',
    searched: 'with a search',
    server: 'Server',
    target: 'Target',
    time: 'Time',
    title: 'Activity log',
    unknown: 'Unknown username',
    unknownBrowser: 'Unknown',
    username: 'Username',
    whatAndTarget: 'Action and target',
  },
  ko: {
    amounts: {
      access: (count: number) => `접속 기록 ${count.toLocaleString()}건`,
      change: (count: number) =>
        `설정·계정 변경 기록 ${count.toLocaleString()}건`,
      personal: (count: number) =>
        `개인정보 처리 기록 ${count.toLocaleString()}건`,
    },
    action: '행위',
    actions: {
      accountCreated: '계정 만들기',
      addressRefused: '허용 안 된 IP',
      approved: '승인',
      created: '만들기',
      deleted: '삭제',
      purged: '영구 삭제',
      restored: '복원',
      downloaded: '내려받기',
      edited: '수정',
      editsDropped: '고친 내용 버리기',
      locked: '잠김',
      otpDisabled: '2단계 인증 해제',
      otpReset: '2단계 인증 초기화',
      passwordReset: '비밀번호 초기화',
      published: '게시',
      recovered: '복구 명령',
      rejected: '반려',
      renamed: '이름 변경',
      reviewCancelled: '요청 취소',
      reviewRequested: '검토 요청',
      roleChanged: '역할 변경',
      secondStepFailed: '2단계 인증 실패',
      sent: '보내기',
      settingsChanged: '설정 변경',
      signedIn: '성공',
      signedOut: '로그아웃',
      signInFailed: '실패',
      unpublished: '게시 내림',
      uploaded: '올리기',
      viewed: '열람',
    } satisfies Record<AuditAction, string>,
    address: '접속 IP',
    allActions: '행위 전체',
    allPeople: '관리자 전체',
    allResults: '결과 전체',
    allTime: '전체 기간',
    browser: '브라우저',
    changes: '바뀐 내용',
    close: '닫기',
    conditions: '조건',
    detail: '기록 자세히',
    download: '엑셀 내려받기',
    downloaded: (count: number) =>
      `엑셀을 내려받았습니다(${count.toLocaleString()}건)`,
    empty: '이 기간에 남은 기록이 없습니다',
    exportNote:
      '누가 언제 어디서 접속했는지 들어 있어 사유를 활동 기록에 남깁니다.',
    keptFor: (years: number) => `${years}년 동안 보관`,
    kinds: {
      access: '접속 기록',
      change: '설정·계정 변경 기록',
      personal: '개인정보 처리 기록',
    } satisfies Record<RecordKind, string>,
    menu: '더 보기',
    name: '이름',
    notKept: '기록 없음',
    once: {
      addressRefused:
        '이 IP에서 계속 시도한 것은 5분마다 한 번만 남깁니다. 실제 시도는 더 많고, 다른 아이디도 썼을 수 있습니다.',
      locked:
        '잠긴 뒤에 계속 시도한 것은 5분마다 한 번만 남깁니다. 실제 시도는 더 많을 수 있습니다.',
      unknown:
        '이 IP에서 없는 아이디로 계속 시도한 것은 5분마다 한 번만 남깁니다. 실제 시도는 더 많을 수 있습니다.',
    },
    other: '기타',
    numbers: (count: number) => `내려받은 응답 ${count.toLocaleString()}건`,
    open: (time: string) => `${time} 기록`,
    period: '기간',
    person: '관리자',
    reason: '사유',
    result: '결과',
    search: '대상 검색',
    searched: '검색함',
    server: '서버',
    target: '대상',
    time: '일시',
    title: '활동 기록',
    unknown: '없는 아이디',
    unknownBrowser: '알 수 없음',
    username: '아이디',
    whatAndTarget: '행위와 대상',
  },
}

export type ActivityText = (typeof TEXT)['ko']

export const activityText = (locale: Locale): ActivityText => TEXT[locale]
