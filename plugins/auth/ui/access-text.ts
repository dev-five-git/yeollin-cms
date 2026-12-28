import type { Locale } from '@/lib/locale'

import { FAILURES, MOST_ADDRESSES } from './security-api'

const { least, most } = FAILURES

const TEXT = {
  en: {
    addresses: {
      actions: 'Actions',
      add: 'Add',
      delete: (range: string) => `Delete ${range}`,
      errors: {
        empty: 'Add at least one address, or turn this off.',
        format: 'This is not an IP address or a range. Example: 203.0.113.0/24',
        many: `At most ${MOST_ADDRESSES} addresses can be allowed.`,
        taken: 'This address is in the list already.',
      },
      help: 'If this is on, the admin can only be used from the addresses in the list. Devices elsewhere are blocked at once, even if they are signed in. The public API of the site stays open.',
      limit: 'Limit the admin to allowed addresses',
      note: 'Note',
      off: 'Off',
      on: 'On',
      placeholder: 'IP address or range (such as 203.0.113.0/24)',
      range: 'IP address or range',
      title: 'Allowed IP addresses',
      yours: 'Your IP address now',
    },
    check: (count: number) => `Check what you entered (${count})`,
    failed: 'Could not load the settings',
    failures: {
      error: `Enter a number from ${least} to ${most}.`,
      help: `Signing in is locked for a while after this many wrong passwords or codes. ${least} to ${most}`,
      label: 'Lock after failures',
      unit: 'failed attempts',
    },
    idle: {
      help: 'People are signed out after this time without use. They are told one minute before.',
      label: 'Automatic sign-out',
    },
    lock: 'Length of the lock',
    lockOut: {
      cancel: 'Cancel',
      save: 'Save anyway',
      text: (address: string) =>
        `If you save without ${address}, this computer is blocked at once. Only an administrator at an allowed address or a command on the server can undo it.`,
      title: 'Your IP address is not in the list',
    },
    otp: {
      label: 'Two-step verification',
      nobodyLeft: 'Everyone has set it up.',
      off: 'Each administrator decides',
      on: 'Required for everyone',
      waiting: (people: number) =>
        `If this is on, people who have not set it up yet (${people}) do so the next time they sign in.`,
    },
    retry: 'Try again',
    save: 'Save',
    saveFailed: 'Could not save. Try again.',
    title: 'Access security',
  },
  ko: {
    addresses: {
      actions: '관리',
      add: '추가',
      delete: (range: string) => `${range} 삭제`,
      errors: {
        empty: '허용할 IP를 하나 이상 추가하거나 사용을 끄세요.',
        format: 'IP나 대역의 형식이 맞지 않습니다. 예: 203.0.113.0/24',
        many: `IP는 ${MOST_ADDRESSES}개까지 추가할 수 있습니다.`,
        taken: '이미 목록에 있는 IP입니다.',
      },
      help: '켜면 목록에 있는 IP에서만 관리자 화면을 쓸 수 있고, 목록 밖에서 이미 로그인한 기기도 바로 막힙니다. 사이트의 공개 API는 막지 않습니다.',
      limit: '허용 IP 사용',
      note: '메모',
      off: '사용 안 함',
      on: '사용',
      placeholder: 'IP 또는 대역 (예: 203.0.113.0/24)',
      range: 'IP 또는 대역',
      title: '허용 IP',
      yours: '지금 접속한 IP',
    },
    check: (count: number) => `입력 내용을 확인하세요 (${count}개)`,
    failed: '설정을 불러오지 못했습니다',
    failures: {
      error: `${least}~${most}회 사이로 입력하세요.`,
      help: `비밀번호나 인증 번호를 이 횟수만큼 틀리면 로그인을 잠시 막습니다. ${least}~${most}회`,
      label: '로그인 실패 잠금',
      unit: '회 실패하면',
    },
    idle: {
      help: '쓰지 않는 시간이 지나면 로그아웃합니다. 1분 전에 안내합니다.',
      label: '자동 로그아웃',
    },
    lock: '잠금 시간',
    lockOut: {
      cancel: '취소',
      save: '그래도 저장',
      // The particle follows how the last digit is read.
      text: (address: string) =>
        `${address}${/[013678]$/.test(address) ? '이' : '가'} 빠진 채로 저장하면 이 컴퓨터는 바로 막힙니다. 허용된 IP에서 접속한 관리자나 서버 명령으로만 풀 수 있습니다.`,
      title: '지금 접속한 IP가 허용 목록에 없습니다',
    },
    otp: {
      label: '2단계 인증 필수',
      nobodyLeft: '모든 관리자가 등록했습니다.',
      off: '관리자가 각자 선택',
      on: '모든 관리자에게 필수',
      waiting: (people: number) =>
        `켜면 아직 등록하지 않은 관리자(${people}명)는 다음 로그인 때 등록해야 합니다.`,
    },
    retry: '다시 시도',
    save: '저장',
    saveFailed: '저장하지 못했습니다. 다시 시도해 주세요.',
    title: '접속 보안',
  },
}

export type AccessText = (typeof TEXT)['ko']

export const accessText = (locale: Locale): AccessText => TEXT[locale]
