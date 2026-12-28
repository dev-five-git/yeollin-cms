import type { Locale } from '@/lib/locale'

import type { Role } from './administrators-api'

const TEXT = {
  en: {
    actions: 'Actions',
    add: 'New account',
    cancel: 'Cancel',
    columns: {
      lastSignIn: 'Last sign-in',
      person: 'Administrator',
      role: 'Role',
      twoStep: 'Two-step verification',
    },
    create: {
      errors: {
        invalid: 'Enter 4 to 32 lowercase letters or digits.',
        name: 'Enter a name.',
        retired: 'This username was used before and cannot be used again.',
        taken: 'This username is taken. Enter another one.',
        username: 'Enter a username.',
      },
      failed: 'Could not create the account. Try again.',
      name: 'Name',
      note: 'You see the temporary password once, after creating the account.',
      submit: 'Create',
      title: 'New administrator account',
      username: 'Username',
      usernameHelp: '4 to 32 lowercase letters or digits',
    },
    delete: {
      confirm: 'Delete',
      done: 'The account has been deleted.',
      failed: 'Could not delete the account. Try again.',
      note: 'This cannot be undone.',
      text: 'They are signed out at once and cannot sign in again. What they wrote and the activity log stay as they are.',
      title: 'Delete this account?',
    },
    lastAdministrator: 'There has to be at least one administrator.',
    lastSignIn: (time: string) => `Last sign-in ${time}`,
    me: (name: string) => `${name} (you)`,
    menuOf: (name: string) => `Actions for ${name}`,
    never: 'Not signed in yet',
    otp: {
      confirm: 'Reset',
      done: 'Two-step verification has been reset.',
      failed: 'Could not reset it. Try again.',
      open: 'Reset two-step verification',
      optional: (name: string) => ({
        description: `Until ${name} sets it up again, there is no second step. The activity log keeps this reset.`,
        title: 'The password alone is enough to sign in',
      }),
      required: (name: string) => ({
        description: `This site requires two-step verification, so ${name} has to connect an authenticator app at the next sign-in. The activity log keeps this reset.`,
        title: 'They set it up again at the next sign-in',
      }),
      text: (person: string) => `Reset two-step verification for ${person}?`,
      title: 'Reset two-step verification',
    },
    ownRole: 'Another administrator can change your role.',
    password: {
      confirm: 'Reset',
      failed: 'Could not reset the password. Try again.',
      of: (name: string) => `Reset the password of ${name}`,
      open: 'Reset password',
      text: 'They are signed out on every device. You see the new temporary password once, in the next window.',
      title: 'Reset the password?',
    },
    role: {
      confirm: 'Change',
      done: 'The role has been changed.',
      failed: 'Could not change the role. Try again.',
      of: (name: string) => `Role of ${name}`,
      open: 'Change role',
      text: {
        admin:
          'They can use every menu and manage the accounts of other administrators.',
        user: 'They can no longer use the menus Site, Admin & Security, System, and Plugins. This also applies to pages that are open now.',
      } as Record<Role, string>,
      title: {
        admin: 'Make them an administrator?',
        user: 'Make them a standard administrator?',
      } as Record<Role, string>,
    },
    roles: { admin: 'Administrator', user: 'Standard administrator' } as Record<
      Role,
      string
    >,
    temporary: {
      confirm: 'OK',
      copied: 'The temporary password has been copied.',
      copy: 'Copy',
      copyFailed: 'Could not copy. Select the text and copy it yourself.',
      expired: 'The temporary password has expired',
      leaving: {
        description:
          'You cannot see it again if you leave. Without it, you have to reset the password to get a new one.',
        leave: 'Leave',
        stay: 'Stay here',
        title: 'Have you copied the temporary password?',
      },
      password: 'Temporary password',
      title: 'Here is the temporary password',
      until: (date: string) => `Temporary password until ${date}`,
      warning: {
        description:
          'Give it to the person yourself. They replace it when they first sign in, and it stops working after 7 days.',
        title: 'You cannot see it again after closing this window',
      },
    },
    title: 'Administrators',
    total: (count: number) => `${count.toLocaleString()} total`,
    twoStep: {
      off: 'Off',
      on: 'On',
      said: (state: string) => `Two-step verification ${state}`,
    },
    unknown: 'No record',
  },
  ko: {
    actions: '관리',
    add: '계정 만들기',
    cancel: '취소',
    columns: {
      lastSignIn: '마지막 로그인',
      person: '관리자',
      role: '역할',
      twoStep: '2단계 인증',
    },
    create: {
      errors: {
        invalid: '영문 소문자·숫자로 4~32자를 넣어 주세요.',
        name: '이름을 입력하세요.',
        retired: '전에 쓰던 아이디라 다시 쓸 수 없습니다.',
        taken: '이미 쓰고 있는 아이디입니다. 다른 아이디를 입력하세요.',
        username: '아이디를 입력하세요.',
      },
      failed: '계정을 만들지 못했습니다. 다시 시도해 주세요.',
      name: '이름',
      note: '임시 비밀번호는 만든 뒤 한 번 보여 줍니다.',
      submit: '만들기',
      title: '관리자 계정 만들기',
      username: '아이디',
      usernameHelp: '영문 소문자·숫자 4~32자',
    },
    delete: {
      confirm: '삭제',
      done: '계정을 삭제했습니다.',
      failed: '계정을 삭제하지 못했습니다. 다시 시도해 주세요.',
      note: '삭제하면 되돌릴 수 없습니다.',
      text: '바로 로그아웃되고 다시 로그인할 수 없습니다. 이 관리자가 쓴 글과 활동 기록은 그대로 남습니다.',
      title: '관리자 계정을 삭제할까요?',
    },
    lastAdministrator: '최고 관리자는 한 명 이상 있어야 합니다.',
    lastSignIn: (time: string) => `마지막 로그인 ${time}`,
    me: (name: string) => `${name} (나)`,
    menuOf: (name: string) => `${name} 관리`,
    never: '아직 로그인하지 않음',
    otp: {
      confirm: '초기화',
      done: '2단계 인증을 초기화했습니다.',
      failed: '2단계 인증을 초기화하지 못했습니다. 다시 시도해 주세요.',
      open: '2단계 인증 초기화',
      optional: (name: string) => ({
        description: `${name} 님이 다시 등록하기 전까지 2단계 인증을 쓰지 않습니다. 초기화한 기록은 활동 기록에 남습니다.`,
        title: '비밀번호만으로 로그인할 수 있게 됩니다',
      }),
      required: (name: string) => ({
        description: `이 사이트는 2단계 인증이 필수라 ${name} 님은 다음 로그인 때 OTP 앱을 다시 연결해야 합니다. 초기화한 기록은 활동 기록에 남습니다.`,
        title: '다음 로그인 때 다시 등록합니다',
      }),
      text: (person: string) => `${person} 님의 2단계 인증을 초기화할까요?`,
      title: '2단계 인증 초기화',
    },
    ownRole: '내 역할은 다른 최고 관리자가 바꿀 수 있습니다.',
    password: {
      confirm: '초기화',
      failed: '비밀번호를 초기화하지 못했습니다. 다시 시도해 주세요.',
      of: (name: string) => `${name} 비밀번호 초기화`,
      open: '비밀번호 초기화',
      text: '지금 로그인된 기기는 모두 로그아웃됩니다. 새 임시 비밀번호는 다음 창에서 한 번만 보여 줍니다.',
      title: '비밀번호를 초기화할까요?',
    },
    role: {
      confirm: '바꾸기',
      done: '역할을 바꿨습니다.',
      failed: '역할을 바꾸지 못했습니다. 다시 시도해 주세요.',
      of: (name: string) => `${name} 역할`,
      open: '역할 바꾸기',
      text: {
        admin: '모든 메뉴를 쓰고 다른 관리자 계정도 관리할 수 있게 됩니다.',
        user: '사이트 설정, 관리자·보안, 시스템, 플러그인 메뉴를 쓸 수 없게 됩니다. 지금 열어 둔 화면에도 바로 적용됩니다.',
      } as Record<Role, string>,
      title: {
        admin: '최고 관리자로 바꿀까요?',
        user: '일반 관리자로 바꿀까요?',
      } as Record<Role, string>,
    },
    roles: { admin: '최고 관리자', user: '일반 관리자' } as Record<
      Role,
      string
    >,
    temporary: {
      confirm: '확인',
      copied: '임시 비밀번호를 복사했습니다.',
      copy: '복사',
      copyFailed: '복사하지 못했습니다. 직접 선택해 복사하세요.',
      expired: '임시 비밀번호 기한 지남',
      leaving: {
        description:
          '나가면 다시 볼 수 없습니다. 놓치면 비밀번호를 초기화해 새로 만들어야 합니다.',
        leave: '나가기',
        stay: '계속 보기',
        title: '임시 비밀번호를 복사했나요?',
      },
      password: '임시 비밀번호',
      title: '임시 비밀번호를 만들었습니다',
      until: (date: string) => `임시 비밀번호 ${date}까지`,
      warning: {
        description:
          '관리자에게 직접 전달하세요. 처음 로그인할 때 새 비밀번호로 바꿔야 하고, 7일이 지나면 쓸 수 없습니다.',
        title: '이 창을 닫으면 다시 볼 수 없습니다',
      },
    },
    title: '관리자 계정',
    total: (count: number) => `총 ${count.toLocaleString()}개`,
    twoStep: {
      off: '사용 안 함',
      on: '사용',
      said: (state: string) => `2단계 인증 ${state}`,
    },
    unknown: '기록 없음',
  },
}

export type AdministratorsText = (typeof TEXT)['ko']

export const administratorsText = (locale: Locale): AdministratorsText =>
  TEXT[locale]
