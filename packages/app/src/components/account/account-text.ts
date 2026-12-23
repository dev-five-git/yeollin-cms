import type { Locale } from '@/lib/locale'

const ko = {
  info: {
    name: '이름',
    noName: '등록한 이름이 없습니다',
    role: '역할',
    roles: { admin: '최고 관리자', user: '일반 관리자' } as Record<
      string,
      string
    >,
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
      locked: '현재 비밀번호를 5번 틀렸습니다. 5분 뒤에 다시 시도하세요.',
      mismatch: '현재 비밀번호가 맞지 않습니다.',
      next: '12자 이상 입력하세요.',
      same: '지금과 다른 비밀번호를 입력하세요.',
    },
    help: '12자 이상',
    next: '새 비밀번호',
    note: '바꾸면 다른 기기에서는 모두 로그아웃됩니다.',
    submit: '비밀번호 변경',
    title: '비밀번호 변경',
  },
  title: '내 계정',
}

const en: typeof ko = {
  info: {
    name: 'Name',
    noName: 'No name yet',
    role: 'Role',
    roles: { admin: 'Administrator', user: 'Standard administrator' },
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
      locked: 'Wrong current password 5 times. Try again in 5 minutes.',
      mismatch: 'The current password is incorrect.',
      next: 'Enter at least 12 characters.',
      same: 'Choose a password that differs from the current one.',
    },
    help: 'At least 12 characters',
    next: 'New password',
    note: 'Every other device will be signed out.',
    submit: 'Change password',
    title: 'Change password',
  },
  title: 'My account',
}

export const accountText = (locale: Locale) => (locale === 'en' ? en : ko)
