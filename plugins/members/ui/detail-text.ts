import type { Locale } from '@/lib/locale'
import { asSubject, listedInEnglish } from '@/lib/particles'

import type { MemberConsent, MemberRestriction } from './api'

const TEXT = {
  en: {
    ageChecked: (day: string) => `Confirmed on ${day}`,
    change: 'Change',
    columns: {
      age: '14 or older',
      left: 'Left',
      leftReason: 'Reason for leaving',
      logins: 'Signs in with',
    },
    connected: (service: string, day: string) =>
      `${service} · connected on ${day}`,
    consents: {
      columns: {
        decision: 'Consent',
        document: 'Item',
        time: 'Time',
        version: 'Version',
      },
      decisions: {
        agreed: 'Agreed',
        refused: 'Refused',
        withdrawn: 'Withdrawn',
      } satisfies Record<MemberConsent['decision'], string>,
      empty: 'There is no record of consent.',
      missing: (documents: string[]) =>
        `Has not agreed to ${listedInEnglish(documents)} yet`,
      missingText:
        'Your site asks for the consent when the person signs in the next time.',
      missingTextAgain:
        'Your site asks for the consent again when the person signs in the next time.',
      title: 'Consents',
    },
    failed: 'Could not load the member',
    info: 'Membership',
    leave: {
      again:
        'Someone who joins again with the same email or account of another service becomes a new member, without a link to the old records.',
      barred: (day: string) => `Cannot join again until ${day}`,
      barredText:
        'Until then, nobody can join with the same email or account of another service. If the person may join again, lift the restriction first.',
      confirm: 'End the membership',
      confirming: 'Ending the membership',
      done: 'Ended the membership.',
      doneErased: 'Ended the membership and deleted the data of the member.',
      eraseNow: 'The data of the member is deleted at once.',
      failed: 'Could not end the membership. Try again.',
      final: 'This cannot be undone',
      keptUntil: (day: string) =>
        `The data of the member is kept through ${day} and then deleted.`,
      label: 'End membership',
      reason: 'Reason',
      reasonExample: 'Write why you end the membership',
      reasonHelp: 'It is required, and the activity log keeps it.',
      reasonMissing: 'Enter a reason.',
      reasonNote: 'Leave out names, phone numbers, and emails.',
      stillConnected: (services: string[]) =>
        services.length === 1
          ? `${services[0]} did not end the connection.\nThe member can do it in the settings of the ${services[0]} account.`
          : `${listedInEnglish(services)} did not end the connection.\nThe member can do it in the settings of each account.`,
      title: (name: string) => `End the membership of ${name}?`,
      username: 'Nobody can use the username again.',
    },
    left: {
      by: (day: string, name?: string) =>
        name
          ? `${day} · by the administrator ${name}`
          : `${day} · by the member`,
      kept: (months: number) =>
        months % 12
          ? `kept for ${months} ${months === 1 ? 'month' : 'months'}`
          : `kept for ${months / 12} ${months === 12 ? 'year' : 'years'}`,
      on: (day: string) => `Left on ${day}`,
      title: (day: string) => `The personal data is deleted on ${day}`,
    },
    lift: {
      confirm: 'Lift',
      done: 'Lifted the restriction.',
      failed: 'Could not lift the restriction. Try again.',
      label: 'Lift the restriction',
      text: 'The member can sign in again from now on. The restriction stays in the history.',
      title: 'Lift the restriction?',
    },
    menuOf: (name: string) => `More for ${name}`,
    missing: {
      back: 'To the members',
      text: 'The data of the member may have been deleted.',
      title: 'Member not found',
    },
    nameless: 'this member',
    notes: {
      add: 'Add a note',
      addFailed: 'Could not add the note. Try again.',
      delete: 'Delete',
      deleted: 'Deleted the note.',
      deleteFailed: 'Could not delete the note. Try again.',
      deleteText: 'This cannot be undone.',
      deleteTitle: 'Delete this note?',
      edit: 'Edit',
      edited: 'edited',
      empty: 'There are no notes.',
      example: 'Write a note',
      label: 'Note',
      missing: 'Enter a note.',
      save: 'Save',
      saveFailed: 'Could not save the note. Try again.',
      title: 'Notes',
    },
    registered: (day: string) => `${day} · registered from a file`,
    restrictions: {
      columns: {
        by: 'By',
        period: 'Period',
        reason: 'Reason',
        status: 'Status',
      },
      empty: 'There are no restrictions.',
      endless: 'without an end',
      lifted: (name: string) => `lifted by ${name}`,
      now: (day: string) => `Cannot sign in until ${day}`,
      nowEndless: 'Cannot sign in until someone lifts the restriction',
      nowText: (reason: string) =>
        `Reason: ${reason}. It ends by itself after that day.`,
      nowTextEndless: (reason: string) => `Reason: ${reason}`,
      statuses: {
        current: 'Restricted',
        lifted: 'Lifted',
        over: 'Over',
      } satisfies Record<MemberRestriction['status'], string>,
      title: 'Restrictions',
    },
    retry: 'Try again',
    viewed: 'The activity log keeps that you opened this page.',
  },
  ko: {
    ageChecked: (day: string) => `${day} 확인`,
    change: '변경',
    columns: {
      age: '만 14세 이상',
      left: '탈퇴',
      leftReason: '탈퇴 사유',
      logins: '가입 방식',
    },
    connected: (service: string, day: string) => `${service} · ${day} 연결`,
    consents: {
      columns: {
        decision: '동의',
        document: '항목',
        time: '일시',
        version: '약관 버전',
      },
      decisions: { agreed: '동의', refused: '거부', withdrawn: '철회' },
      empty: '동의 기록이 없습니다.',
      missing: (documents: string[]) =>
        `${documents.join(', ')}에 아직 동의하지 않았습니다`,
      missingText: '다음에 로그인할 때 고객사 사이트에서 동의를 받습니다.',
      missingTextAgain:
        '다음에 로그인할 때 고객사 사이트에서 다시 동의를 받습니다.',
      title: '동의 내역',
    },
    failed: '회원을 불러오지 못했습니다',
    info: '가입 정보',
    leave: {
      again:
        '같은 이메일이나 간편 가입 계정으로 다시 가입하면 새 회원이 되고 예전 기록과 이어지지 않습니다.',
      barred: (day: string) => `${day}까지 다시 가입할 수 없습니다`,
      barredText:
        '그때까지 같은 이메일이나 간편 가입 계정으로 가입하지 못합니다. 다시 가입해도 되는 회원이면 이용 제한을 먼저 해제하세요.',
      confirm: '탈퇴 처리',
      confirming: '탈퇴 처리하는 중',
      done: '탈퇴 처리했습니다.',
      doneErased: '탈퇴 처리하고 회원 정보를 파기했습니다.',
      eraseNow: '회원 정보를 바로 파기합니다.',
      failed: '탈퇴 처리하지 못했습니다. 다시 시도해 주세요.',
      final: '되돌릴 수 없습니다',
      keptUntil: (day: string) =>
        `회원 정보는 ${day}까지 보관한 뒤 파기합니다.`,
      label: '탈퇴 처리',
      reason: '사유',
      reasonExample: '탈퇴 처리하는 이유를 적어 주세요',
      reasonHelp: '꼭 입력해야 합니다. 활동 기록에 남습니다.',
      reasonMissing: '사유를 입력하세요.',
      reasonNote: '이름이나 연락처는 적지 마세요.',
      stillConnected: (services: string[]) =>
        services.length === 1
          ? `${services[0]} 연결은 끊지 못했습니다.\n회원이 ${services[0]} 계정 설정에서 직접 끊을 수 있습니다.`
          : `${services.join(', ')} 연결은 끊지 못했습니다.\n회원이 각 업체의 계정 설정에서 직접 끊을 수 있습니다.`,
      title: (name: string) => `${name} 회원을 탈퇴 처리할까요?`,
      username:
        '직접 만든 아이디는 다른 사람이 쓰지 못하게 다시 쓰지 않습니다.',
    },
    left: {
      by: (day: string, name?: string) =>
        name ? `${day} · 관리자 ${asSubject(name)} 처리` : `${day} · 회원 본인`,
      kept: (months: number) =>
        months % 12 ? `보관 기간 ${months}개월` : `보관 기간 ${months / 12}년`,
      on: (day: string) => `탈퇴일 ${day}`,
      title: (day: string) => `${day}에 개인정보를 자동 파기합니다`,
    },
    lift: {
      confirm: '해제',
      done: '이용 제한을 해제했습니다.',
      failed: '이용 제한을 해제하지 못했습니다. 다시 시도해 주세요.',
      label: '이용 제한 해제',
      text: '지금부터 다시 로그인할 수 있습니다. 해제한 기록은 이용 제한 내역에 남습니다.',
      title: '이용 제한을 해제할까요?',
    },
    menuOf: (name: string) => `${name} 더 보기`,
    missing: {
      back: '회원 목록으로',
      text: '이미 파기한 회원일 수 있습니다.',
      title: '회원을 찾을 수 없습니다',
    },
    nameless: '이름 없는',
    notes: {
      add: '메모 남기기',
      addFailed: '메모를 남기지 못했습니다. 다시 시도해 주세요.',
      delete: '삭제',
      deleted: '메모를 삭제했습니다.',
      deleteFailed: '메모를 삭제하지 못했습니다. 다시 시도해 주세요.',
      deleteText: '삭제하면 되돌릴 수 없습니다.',
      deleteTitle: '메모를 삭제할까요?',
      edit: '수정',
      edited: '수정함',
      empty: '메모가 없습니다.',
      example: '메모를 남기세요',
      label: '메모',
      missing: '메모를 입력하세요.',
      save: '저장',
      saveFailed: '메모를 저장하지 못했습니다. 다시 시도해 주세요.',
      title: '처리 메모',
    },
    registered: (day: string) => `${day} · 일괄 등록`,
    restrictions: {
      columns: {
        by: '처리한 사람',
        period: '기간',
        reason: '사유',
        status: '상태',
      },
      empty: '이용 제한 기록이 없습니다.',
      endless: '무기한',
      lifted: (name: string) => `해제 ${name}`,
      now: (day: string) => `${day}까지 로그인할 수 없습니다`,
      nowEndless: '해제할 때까지 로그인할 수 없습니다',
      nowText: (reason: string) =>
        `사유: ${reason}. 기간이 지나면 자동으로 풀립니다.`,
      nowTextEndless: (reason: string) => `사유: ${reason}`,
      statuses: { current: '제한 중', lifted: '해제', over: '기간 끝남' },
      title: '이용 제한 내역',
    },
    retry: '다시 시도',
    viewed: '이 화면을 연 기록은 활동 기록에 남습니다.',
  },
}

export type DetailText = (typeof TEXT)['ko']

export const detailText = (locale: Locale): DetailText => TEXT[locale]
