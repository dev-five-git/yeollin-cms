import { toHome } from '@/lib/home'
import type { Locale } from '@/lib/locale'

const ko = {
  account: '관리자 계정',
  admin: {
    confirm: '비밀번호 확인',
    description:
      '이 계정은 모든 메뉴와 설정을 쓸 수 있습니다. 다른 관리자는 설정을 마친 뒤 관리자·보안 > 관리자 계정에서 추가합니다.',
    email: '이메일',
    name: '이름',
    password: '비밀번호',
    passwordHelp: '10자 이상',
    title: '최고 관리자 계정 만들기',
    username: '아이디',
    usernameHelp: '영문 소문자·숫자 4~32자',
  },
  back: '이전',
  done: {
    later: `나중에 하고 ${toHome('ko')}`,
    description: (username: string) =>
      `${username} 계정으로 로그인했습니다.\n계정을 지키려면 2단계 인증을 먼저 등록하세요.`,
    language: '기본 언어 · 시간대',
    title: '처음 설정을 마쳤습니다',
    twoStep: '2단계 인증 등록',
  },
  errors: {
    closed: '이미 관리자 계정이 있습니다. 로그인 화면으로 이동해 주세요.',
    confirm: '비밀번호가 서로 다릅니다. 같은 비밀번호를 넣어 주세요.',
    email: '이메일 주소를 확인해 주세요. 예: name@example.com',
    failed: '저장하지 못했습니다. 입력한 내용은 그대로 있으니 다시 시도하세요.',
    key: (remaining: number) =>
      `설치 확인 키가 맞지 않습니다. 서버에서 받은 키를 다시 확인하세요. (남은 횟수 ${remaining}번)`,
    keyChanged:
      '설치 확인 키가 바뀌었습니다. 서버를 다시 시작했다면 새 키를 넣어 주세요.',
    keyRequired: '설치 확인 키를 넣어 주세요.',
    locked: '키를 5번 틀려 잠겼습니다. 5분 뒤에 다시 시도하세요.',
    name: '이름을 넣어 주세요.',
    password: {
      obvious:
        '쉽게 맞힐 수 있는 비밀번호입니다. 같은 글자나 이어지는 글자만 쓰지 마세요.',
      ofAccount: '아이디나 이메일과 똑같습니다. 다른 비밀번호를 입력하세요.',
      short: '비밀번호를 10자 이상으로 넣어 주세요.',
    },
    site: '계정은 만들었지만 사이트 정보를 저장하지 못했습니다. 다시 시도하세요.',
    siteName: '사이트 이름을 넣어 주세요.',
    summary: (count: number) => `입력한 내용을 확인해 주세요 (${count}곳)`,
    username: '영문 소문자·숫자로 4~32자를 넣어 주세요.',
  },
  key: {
    description:
      '아직 관리자 계정이 없어 처음 설정을 시작합니다. 설치할 때 서버에서 받은 설치 확인 키를 넣어 주세요.',
    help: '서버 실행 기록이나 환경 변수 YEOLLIN_SETUP_KEY에서 볼 수 있습니다. 한 번 쓰면 사라집니다.',
    label: '설치 확인 키',
    placeholder: '예: 7F3K-92QX-LM4D',
    title: '열린 CMS 처음 설정',
  },
  next: '다음',
  progress: '처음 설정 단계',
  signIn: '로그인 화면으로',
  site: {
    description:
      '기본 언어는 글을 쓴 뒤에는 바꾸기 어려우니 지금 확인하세요. 나머지는 나중에 사이트 설정에서 바꿀 수 있습니다.',
    finish: '설정 마치기',
    language: '기본 언어',
    languageHelp: '공개 API가 기본으로 내보내는 언어입니다.',
    name: '사이트 이름',
    nameHelp: '관리자 화면 왼쪽 위에 보이는 이름입니다.',
    title: '사이트 기본 정보',
    zone: '시간대',
    zoneHelp:
      '날짜와 시각을 이 시간대로 보여 줍니다. 날짜가 바뀌는 시각도 이 시간대를 따릅니다.',
  },
  steps: ['설치 확인', '관리자 계정', '사이트 정보'],
}

const en: typeof ko = {
  account: 'Administrator',
  admin: {
    confirm: 'Confirm password',
    description:
      'This account can use every menu and setting. Add other administrators later under Admin & Security > Administrators.',
    email: 'Email',
    name: 'Name',
    password: 'Password',
    passwordHelp: 'At least 10 characters',
    title: 'Create the administrator',
    username: 'Username',
    usernameHelp: '4 to 32 lowercase letters or digits',
  },
  back: 'Back',
  done: {
    later: `Later, ${toHome('en').toLowerCase()}`,
    description: (username) =>
      `You are signed in as ${username}.\nSet up two-step verification first to protect your account.`,
    language: 'Language · Time zone',
    title: 'Setup is complete',
    twoStep: 'Set up two-step verification',
  },
  errors: {
    closed: 'An administrator already exists. Go to the sign-in page.',
    confirm: 'The passwords do not match. Enter the same password twice.',
    email: 'Check the email address, for example name@example.com.',
    failed: 'Could not save. Your entries are still here, so try again.',
    key: (remaining) =>
      `The setup key does not match. Check the key from the server. (${remaining} attempts left)`,
    keyChanged:
      'The setup key has changed. If the server restarted, enter the new key.',
    keyRequired: 'Enter the setup key.',
    locked: 'Locked after 5 wrong keys. Try again in 5 minutes.',
    name: 'Enter a name.',
    password: {
      obvious:
        'This password is easy to guess. Do not use only repeated characters or characters in a row.',
      ofAccount:
        'This is the same as your username or email. Enter another password.',
      short: 'Enter a password of at least 10 characters.',
    },
    site: 'The account was created, but the site details were not saved. Try again.',
    siteName: 'Enter a site name.',
    summary: (count) => `Check your entries (${count})`,
    username: 'Enter 4 to 32 lowercase letters or digits.',
  },
  key: {
    description:
      'There is no administrator yet, so setup starts here. Enter the setup key you received from the server.',
    help: 'Find it in the server log or the YEOLLIN_SETUP_KEY environment variable. It works once.',
    label: 'Setup key',
    placeholder: 'e.g. 7F3K-92QX-LM4D',
    title: 'Set up Yeollin CMS',
  },
  next: 'Next',
  progress: 'Setup steps',
  signIn: 'Go to sign in',
  site: {
    description:
      'Check the default language now, because it is hard to change once you have content. You can change the rest later in the site settings.',
    finish: 'Finish setup',
    language: 'Default language',
    languageHelp: 'The language the public API answers in by default.',
    name: 'Site name',
    nameHelp: 'Shown at the top left of the admin.',
    title: 'Site details',
    zone: 'Time zone',
    zoneHelp:
      'Dates and times are shown in this time zone. Days begin and end by it as well.',
  },
  steps: ['Verify', 'Administrator', 'Site'],
}

export const setupText = (locale: Locale) => (locale === 'en' ? en : ko)
