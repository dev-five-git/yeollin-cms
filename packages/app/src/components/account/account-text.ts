import type { Locale } from '@/lib/locale'
import { duration, type Lock } from '@/lib/lock'
import type { Refusal } from '@/lib/two-step'

const ko = {
  info: {
    name: '이름',
    nameEmpty: '이름을 입력하세요.',
    namePlaceholder: '이름을 입력하세요',
    renamed: '이름을 바꿨습니다.',
    role: '역할',
    roles: { admin: '최고 관리자', user: '일반 관리자' } as Record<
      string,
      string
    >,
    save: '저장',
    saveFailed: '저장하지 못했습니다. 다시 시도해 주세요.',
    title: '내 정보',
    username: '아이디',
  },
  language: { label: '언어', title: '화면 언어' },
  password: {
    confirm: '새 비밀번호 확인',
    current: '현재 비밀번호',
    done: '비밀번호를 바꿨습니다.',
    errors: {
      confirm: '새 비밀번호와 다릅니다.',
      current: '현재 비밀번호를 입력하세요.',
      failed: '비밀번호를 바꾸지 못했습니다. 잠시 뒤 다시 시도하세요.',
      locked: ({ lockMinutes, maxAttempts }: Lock) =>
        `현재 비밀번호를 ${maxAttempts}번 틀렸습니다. ${duration(lockMinutes, 'ko')} 뒤에 다시 시도하세요.`,
      mismatch: '현재 비밀번호가 맞지 않습니다.',
      obvious:
        '쉽게 맞힐 수 있는 비밀번호입니다. 같은 글자나 이어지는 글자만 쓰지 마세요.',
      ofAccount: '아이디나 이메일과 똑같습니다. 다른 비밀번호를 입력하세요.',
      short: '10자 이상 입력하세요.',
      same: '지금과 다른 비밀번호를 입력하세요.',
    },
    help: '10자 이상',
    next: '새 비밀번호',
    note: '바꾸면 다른 기기에서는 모두 로그아웃됩니다.',
    submit: '비밀번호 변경',
    title: '비밀번호 변경',
  },
  title: '내 계정',
  twoStep: {
    add: '등록하기',
    addHelp:
      'Google OTP 같은 OTP 앱을 연결해 두면, 로그인할 때 비밀번호와 함께 앱에 뜬 6자리 번호를 입력합니다.',
    app: 'OTP 앱',
    cancel: '취소',
    code: {
      copied: '키를 복사했습니다.',
      copy: '키 복사',
      empty: '6자리 번호를 입력하세요.',
      heading: '2. 앱에 뜬 6자리 번호를 입력해 연결을 확인하세요',
      invalid: '번호가 맞지 않습니다. 앱에 뜬 새 번호를 입력하세요.',
      placeholder: '6자리 번호',
      submit: '등록',
    },
    connected: (date: string) => `${date}에 OTP 앱을 연결했습니다`,
    copyFailed: '복사하지 못했습니다. 직접 선택해 복사하세요.',
    disconnected: {
      badge: '앱 연결 끊김',
      description:
        '서버의 비밀 키가 바뀌어 지금 연결한 앱은 쓸 수 없습니다. 다시 연결하지 않으면 로그인할 때마다 복구 코드를 하나씩 씁니다.',
      /** The middle stands out if only a few are left. */
      left: (count: number) => ['남은 복구 코드는 ', `${count}개`, '입니다.'],
      noneLeft:
        '서버의 비밀 키가 바뀌어 지금 연결한 앱은 쓸 수 없습니다. 남은 복구 코드가 없으니, 지금 다시 연결하지 않으면 다음에는 로그인할 수 없습니다.',
      open: '앱 다시 연결',
      question: '앱을 다시 연결하기 전에 본인인지 확인합니다.',
      required:
        '서버의 비밀 키가 바뀌어 지금 연결한 앱은 쓸 수 없습니다. 다시 연결해야 다른 화면으로 갈 수 있습니다.',
      title: 'OTP 앱을 다시 연결하세요',
      titleOfQuestion: 'OTP 앱을 다시 연결할까요?',
    },
    done: '2단계 인증을 등록했습니다.',
    failed: '저장하지 못했습니다. 잠시 뒤 다시 시도하세요.',
    loadFailed: 'QR 코드를 불러오지 못했습니다',
    locked: ({ lockMinutes, maxAttempts }: Lock) =>
      `비밀번호를 ${maxAttempts}번 틀렸습니다. ${duration(lockMinutes, 'ko')} 뒤에 다시 시도하세요.`,
    manage: '관리',
    manageHelp: (date: string) =>
      `${date}에 OTP 앱을 연결했습니다. 다시 연결하거나 해제하려면 [관리]를 누르세요.`,
    mismatch: '비밀번호가 맞지 않습니다.',
    off: '사용 안 함',
    on: '사용 중',
    pageTitle: '2단계 인증 등록',
    password: '현재 비밀번호',
    passwordEmpty: '현재 비밀번호를 입력하세요.',
    qr: {
      description:
        'Google OTP, Microsoft Authenticator 같은 앱을 쓰면 됩니다. QR 코드를 찍을 수 없으면 아래 키를 앱에 직접 입력하세요.',
      heading: '1. OTP 앱으로 QR 코드를 찍어 연결하세요',
      label: 'OTP 앱 연결용 QR 코드',
    },
    recovery: {
      copied: '복구 코드를 복사했습니다.',
      copy: '복사',
      description:
        '휴대폰을 잃어버렸을 때 코드 하나로 한 번 로그인할 수 있습니다. 안전한 곳에 보관하세요.',
      download: '내려받기',
      file: '복구-코드.txt',
      finish: '완료',
      leaving: {
        description:
          '나가면 다시 볼 수 없습니다. 놓치면 OTP 앱을 다시 등록해 새 코드를 받아야 합니다.',
        leave: '나가기',
        stay: '계속 보기',
        title: '복구 코드를 보관했나요?',
      },
      once: '복구 코드는 지금 한 번만 보여 드립니다',
      title: '복구 코드',
    },
    remove: {
      confirm: '해제',
      description:
        '앞으로 비밀번호만으로 로그인합니다. 받아 둔 복구 코드도 쓸 수 없게 됩니다.',
      done: '2단계 인증을 해제했습니다.',
      title: '2단계 인증을 해제할까요?',
    },
    replace: {
      confirm: '계속',
      description:
        '새 앱을 연결하기 전에 본인인지 확인합니다. 등록을 마칠 때까지는 지금 앱을 그대로 씁니다.',
      open: '다시 등록',
      title: 'OTP 앱을 다시 등록할까요?',
    },
    required: {
      description: '등록을 마쳐야 다른 화면으로 갈 수 있습니다.',
      kept: '최고 관리자가 2단계 인증을 필수로 정해 해제할 수 없습니다.',
      leave: '로그아웃',
      title: '2단계 인증이 필수입니다',
    },
    retry: '다시 시도',
    status: '상태',
    title: '2단계 인증',
  },
}

const en: typeof ko = {
  info: {
    name: 'Name',
    nameEmpty: 'Enter a name.',
    namePlaceholder: 'Enter your name',
    renamed: 'Your name has been changed.',
    role: 'Role',
    roles: { admin: 'Administrator', user: 'Standard administrator' },
    save: 'Save',
    saveFailed: 'Could not save. Try again.',
    title: 'My details',
    username: 'Username',
  },
  language: { label: 'Language', title: 'Interface language' },
  password: {
    confirm: 'Confirm new password',
    current: 'Current password',
    done: 'Your password has been changed.',
    errors: {
      confirm: 'This does not match the new password.',
      current: 'Enter your current password.',
      failed: 'Could not change the password. Try again in a moment.',
      locked: ({ lockMinutes, maxAttempts }) =>
        `Wrong current password ${maxAttempts} times. Try again in ${duration(lockMinutes, 'en')}.`,
      mismatch: 'The current password is incorrect.',
      obvious:
        'This password is easy to guess. Do not use only repeated characters or characters in a row.',
      ofAccount:
        'This is the same as your username or email. Enter another password.',
      short: 'Enter at least 10 characters.',
      same: 'Choose a password that differs from the current one.',
    },
    help: 'At least 10 characters',
    next: 'New password',
    note: 'Every other device will be signed out.',
    submit: 'Change password',
    title: 'Change password',
  },
  title: 'My account',
  twoStep: {
    add: 'Set up',
    addHelp:
      'Connect an authenticator app to enter its 6-digit code along with your password when you sign in.',
    app: 'Authenticator app',
    cancel: 'Cancel',
    code: {
      copied: 'The key has been copied.',
      copy: 'Copy key',
      empty: 'Enter the 6-digit code.',
      heading: '2. Enter the 6-digit code from the app to confirm',
      invalid: 'The code is wrong. Enter the new code from the app.',
      placeholder: '6-digit code',
      submit: 'Connect',
    },
    connected: (date) => `App connected on ${date}`,
    copyFailed: 'Could not copy. Select the text and copy it yourself.',
    disconnected: {
      badge: 'App disconnected',
      description:
        'The server has another signing key now, so the connected app does not work. Until you connect it again, each sign-in takes a recovery code.',
      left: (count) => ['Recovery codes left: ', String(count), ''],
      noneLeft:
        'The server has another signing key now, so the connected app does not work. You have no recovery codes left, so you cannot sign in next time unless you connect it again now.',
      open: 'Connect the app again',
      question: 'Confirm it is you before connecting the app again.',
      required:
        'The server has another signing key now, so the connected app does not work. Connect it again to go on to other pages.',
      title: 'Connect your authenticator app again',
      titleOfQuestion: 'Connect the authenticator app again?',
    },
    done: 'Two-step verification is on.',
    failed: 'Could not save. Try again in a moment.',
    loadFailed: 'Could not load the QR code',
    locked: ({ lockMinutes, maxAttempts }) =>
      `Wrong password ${maxAttempts} times. Try again in ${duration(lockMinutes, 'en')}.`,
    manage: 'Manage',
    manageHelp: (date) =>
      `App connected on ${date}. Select Manage to replace or remove it.`,
    mismatch: 'The password is incorrect.',
    off: 'Off',
    on: 'On',
    pageTitle: 'Set up two-step verification',
    password: 'Current password',
    passwordEmpty: 'Enter your current password.',
    qr: {
      description:
        'Use an app such as Google Authenticator or Microsoft Authenticator. If you cannot scan the code, type the key below into the app.',
      heading: '1. Scan the QR code with your authenticator app',
      label: 'QR code for your authenticator app',
    },
    recovery: {
      copied: 'The recovery codes have been copied.',
      copy: 'Copy',
      description:
        'If you lose your phone, each code signs you in once. Keep them somewhere safe.',
      download: 'Download',
      file: 'recovery-codes.txt',
      finish: 'Done',
      leaving: {
        description:
          'You cannot see them again if you leave. Without them, you have to connect a new app to get new codes.',
        leave: 'Leave',
        stay: 'Stay here',
        title: 'Have you saved the recovery codes?',
      },
      once: 'These recovery codes are shown only once',
      title: 'Recovery codes',
    },
    remove: {
      confirm: 'Turn off',
      description:
        'You will sign in with your password alone. Your recovery codes stop working too.',
      done: 'Two-step verification is off.',
      title: 'Turn off two-step verification?',
    },
    replace: {
      confirm: 'Continue',
      description:
        'Confirm it is you before connecting a new app. The current app keeps working until you finish.',
      open: 'Connect a new app',
      title: 'Connect a new authenticator app?',
    },
    required: {
      description: 'Set it up to go on to other pages.',
      kept: 'An administrator requires two-step verification, so it cannot be turned off.',
      leave: 'Sign out',
      title: 'Two-step verification is required',
    },
    retry: 'Try again',
    status: 'Status',
    title: 'Two-step verification',
  },
}

export type TwoStepText = typeof ko.twoStep

/** Why a change was refused. A wrong code is told where the code is typed. */
export const refusalText = (refusal: Refusal, text: TwoStepText) =>
  typeof refusal === 'object'
    ? text.locked(refusal)
    : text[refusal === 'code' ? 'failed' : refusal]

export const accountText = (locale: Locale) => (locale === 'en' ? en : ko)
