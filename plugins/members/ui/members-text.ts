import type { Locale } from '@/lib/locale'

import type { LoginKind, MemberStatus, Service, Usernames } from './api'

const people = (count: number) =>
  `${count.toLocaleString()} ${count === 1 ? 'member' : 'members'}`

const TEXT = {
  en: {
    add: 'Import members',
    amount: people,
    back: 'Back to members',
    cancel: 'Cancel',
    changeKind: {
      changed: (count: number, skipped: number) =>
        `Changed the kind of ${people(count)}.${skipped ? ` ${skipped} had it already or have left.` : ''}`,
      confirm: 'Save',
      failed: 'Could not change the kind. Try again.',
      label: 'Kind of member',
      now: (name: string) =>
        `The kind is ${name} now. The activity log keeps the change.`,
      several:
        'It changes the kind of everyone you selected. The activity log keeps it for each of them.',
      title: 'Change the kind of member',
      titleOf: (count: number) => `Change the kind of ${people(count)}`,
    },
    columns: {
      email: 'Email',
      eraseOn: 'Deleted on',
      joined: 'Joined',
      kind: 'Kind',
      left: 'Left',
      login: 'Signs in with',
      name: 'Name',
      phone: 'Phone',
      signedIn: 'Last sign-in',
      status: 'Status',
      username: 'Username',
    },
    days: { empty: 'Joined any day', label: 'Joined' },
    download: 'Download Excel',
    downloaded: (count: number) =>
      `Downloaded the Excel file (${people(count)}).`,
    empty: 'No members yet',
    eraseOnShort: (day: string) => `deleted on ${day}`,
    everyKind: 'All kinds',
    everyLogin: 'All sign-in methods',
    everyone: 'All members',
    exportNote:
      'The file holds personal data, so the activity log keeps the reason.',
    kind: 'Kind of member',
    leftShort: (day: string) => `Left ${day}`,
    login: 'Way to sign in',
    loginShort: (name: string) => `signs in with ${name}`,
    logins: {
      apple: 'Apple',
      google: 'Google',
      kakao: 'Kakao',
      naver: 'Naver',
      password: 'Username',
    } satisfies Record<LoginKind, string>,
    menu: 'More',
    more: (count: number) => `+${count}`,
    nameless: 'No name',
    none: 'No members match the filters',
    onlyService: 'Other service',
    passwordOf: { chosen: 'Username', email: 'Email' } satisfies Record<
      Usernames,
      string
    >,
    restrict: {
      confirm: 'Restrict',
      done: 'Restricted the member.',
      doneMany: (count: number, skipped: number) =>
        `Restricted ${people(count)}.${skipped ? ` ${skipped} were restricted already.` : ''}`,
      endless: 'No end date',
      failed: 'Could not restrict. Try again.',
      label: 'Restrict',
      period: 'Period',
      periodHelp:
        'The restriction lasts until the end of that day, and ends by itself.',
      reason: 'Reason',
      reasonExample: 'Write the reason',
      reasonHelp:
        'Your site gets it when the person signs in, and may show it to them.',
      reasonMissing: 'Enter a reason.',
      skipped: (count: number, skipped: number) =>
        `You selected ${people(count)}. ${skipped} of them ${skipped === 1 ? 'is' : 'are'} restricted already and stay${skipped === 1 ? 's' : ''} as they are.`,
      title: 'Restrict this member?',
      titleOf: (count: number) => `Restrict ${people(count)}?`,
      tooEarly: 'Choose today or a later day.',
      until: 'Until',
      untilMissing: 'Choose the last day.',
    },
    search: 'Name, username, email, last 4 digits',
    services: {
      apple: 'Apple',
      google: 'Google',
      kakao: 'Kakao',
      naver: 'Naver',
    } satisfies Record<Service, string>,
    status: 'Status',
    statuses: {
      active: 'Active',
      left: 'Left',
      restricted: 'Restricted',
    } satisfies Record<MemberStatus, string>,
    title: 'Members',
    total: (count: number) => `${count.toLocaleString()} in all`,
  },
  ko: {
    add: '일괄 등록',
    amount: (count: number) => `회원 ${count.toLocaleString()}명`,
    back: '회원 목록으로',
    cancel: '취소',
    changeKind: {
      changed: (count: number, skipped: number) =>
        `${count}명의 회원 유형을 바꿨습니다.${skipped ? ` 이미 그 유형이거나 탈퇴한 ${skipped}명은 뺐습니다.` : ''}`,
      confirm: '저장',
      failed: '회원 유형을 바꾸지 못했습니다. 다시 시도해 주세요.',
      label: '회원 유형',
      now: (name: string) =>
        `지금 유형: ${name}. 바꾼 기록은 활동 기록에 남습니다.`,
      several:
        '고른 회원의 유형을 모두 바꿉니다. 바꾼 기록은 회원마다 활동 기록에 남습니다.',
      title: '회원 유형 바꾸기',
      titleOf: (count: number) => `${count}명의 회원 유형 바꾸기`,
    },
    columns: {
      email: '이메일',
      eraseOn: '파기 예정일',
      joined: '가입일',
      kind: '회원 유형',
      left: '탈퇴일',
      login: '가입 방식',
      name: '이름',
      phone: '휴대폰',
      signedIn: '마지막 로그인',
      status: '상태',
      username: '아이디',
    },
    days: { empty: '가입일 전체', label: '가입일' },
    download: '엑셀 내려받기',
    downloaded: (count: number) =>
      `엑셀을 내려받았습니다(${count.toLocaleString()}명)`,
    empty: '아직 회원이 없습니다',
    eraseOnShort: (day: string) => `파기 예정 ${day}`,
    everyKind: '회원 유형 전체',
    everyLogin: '가입 방식 전체',
    everyone: '회원 전체',
    exportNote: '개인정보가 들어 있어 사유를 활동 기록에 남깁니다.',
    kind: '회원 유형',
    leftShort: (day: string) => `탈퇴 ${day}`,
    login: '가입 방식',
    loginShort: (name: string) => `가입 방식 ${name}`,
    logins: {
      apple: 'Apple',
      google: 'Google',
      kakao: '카카오',
      naver: '네이버',
      password: '아이디',
    },
    menu: '더 보기',
    more: (count: number) => `외 ${count}`,
    nameless: '이름 없음',
    none: '조건에 맞는 회원이 없습니다',
    onlyService: '간편 가입',
    passwordOf: { chosen: '아이디', email: '이메일' },
    restrict: {
      confirm: '이용 제한',
      done: '이용을 제한했습니다.',
      doneMany: (count: number, skipped: number) =>
        `${count}명의 이용을 제한했습니다.${skipped ? ` 이미 제한된 ${skipped}명은 뺐습니다.` : ''}`,
      endless: '무기한',
      failed: '이용을 제한하지 못했습니다. 다시 시도해 주세요.',
      label: '이용 제한',
      period: '기간',
      periodHelp: '고른 날까지 제한하고, 지나면 자동으로 풀립니다.',
      reason: '사유',
      reasonExample: '사유를 적어 주세요',
      reasonHelp:
        '로그인할 때 고객사 사이트로 함께 전달되어 회원에게 보일 수 있습니다.',
      reasonMissing: '사유를 입력하세요.',
      skipped: (count: number, skipped: number) =>
        `${count}명을 골랐습니다. 이미 제한된 ${skipped}명은 빼고 처리합니다.`,
      title: '이용을 제한할까요?',
      titleOf: (count: number) => `${count}명의 이용을 제한할까요?`,
      tooEarly: '오늘이나 그 뒤의 날짜를 고르세요.',
      until: '날짜까지',
      untilMissing: '날짜를 고르세요.',
    },
    search: '이름·아이디·이메일·휴대폰 뒤 4자리',
    services: {
      apple: 'Apple',
      google: 'Google',
      kakao: '카카오',
      naver: '네이버',
    },
    status: '상태',
    statuses: { active: '정상', left: '탈퇴', restricted: '이용 제한' },
    title: '회원',
    total: (count: number) => `총 ${count.toLocaleString()}명`,
  },
}

export type MembersText = (typeof TEXT)['ko']

export const membersText = (locale: Locale): MembersText => TEXT[locale]
