import type { DemoMail } from '@/lib/plugin-parts'

const NAME = {
  example: { en: 'Sky Kim', ko: '김하늘' },
  key: 'name',
  name: { en: 'Name', ko: '이름' },
  needed: false,
}
const SITE = {
  example: { en: 'Example site', ko: '예시 사이트' },
  key: 'site-name',
  name: { en: 'Site name', ko: '사이트 이름' },
  needed: false,
}
const LINK = 'https://www.example.com/reset?token=…'

/** As `plugins/members/src/mails.rs` has them. */
export const demoMails: DemoMail[] = [
  {
    first: {
      en: {
        body: '<p>Hello {{name}},</p><p>Choose a new password here. It works once, for 30 minutes: {{reset-link}}</p><p>If you did not ask for this, you can ignore this mail. Your password stays as it is.</p>',
        title: '[{{site-name}}] Choose a new password',
      },
      ko: {
        body: '<p>{{name}} 님, 안녕하세요.</p><p>아래 주소에서 새 비밀번호를 정해 주세요. 30분 동안 한 번만 쓸 수 있습니다. {{reset-link}}</p><p>요청하지 않으셨다면 이 메일은 무시하셔도 됩니다. 비밀번호는 바뀌지 않습니다.</p>',
        title: '[{{site-name}}] 비밀번호를 새로 정해 주세요',
      },
    },
    id: 'members-reset',
    name: { en: 'Password reset', ko: '비밀번호 재설정' },
    note: {
      en: 'Goes to members who ask for another password. The link works once, for 30 minutes.',
      ko: '회원이 비밀번호 재설정을 요청하면 그 회원에게 갑니다. 링크는 30분 동안 한 번만 쓸 수 있습니다.',
    },
    values: [
      NAME,
      {
        example: { en: LINK, ko: LINK },
        key: 'reset-link',
        name: { en: 'Reset link', ko: '재설정 링크' },
        needed: true,
      },
      SITE,
    ],
  },
  {
    first: {
      en: {
        body: '<p>Hello {{name}},</p><p>You joined with your {{services}} account, so you have no password here. Please sign in with {{services}} on the sign-in page.</p><p>If you did not ask for this, you can ignore this mail.</p>',
        title: '[{{site-name}}] How to sign in',
      },
      ko: {
        body: '<p>{{name}} 님, 안녕하세요.</p><p>{{services}} 계정으로 가입하셔서 비밀번호가 없습니다. 로그인 화면에서 {{services}}로 로그인해 주세요.</p><p>요청하지 않으셨다면 이 메일은 무시하셔도 됩니다.</p>',
        title: '[{{site-name}}] 로그인 방법을 알려 드립니다',
      },
    },
    id: 'members-social-sign-in',
    name: {
      en: 'How to sign in with another service',
      ko: '간편 가입 로그인 안내',
    },
    note: {
      en: 'Goes to members who only sign in with another service and ask for another password.',
      ko: '간편 가입만 쓰는 회원이 비밀번호 재설정을 요청하면 그 회원에게 갑니다.',
    },
    values: [
      NAME,
      {
        example: { en: 'Kakao', ko: '카카오' },
        key: 'services',
        name: { en: 'Service', ko: '가입 방식' },
        needed: true,
      },
      SITE,
    ],
  },
]
