import type { DemoMail } from '@/lib/plugin-parts'

/** As `plugins/forms/src/mails.rs` has it. */
export const demoMails: DemoMail[] = [
  {
    first: {
      en: {
        body: '<p>There is a new response to {{form-name}}.</p><p>Response number: {{response-number}} / Received at: {{received-at}}</p><p>You can read it here: {{response-link}}</p>',
        title: '[{{site-name}}] New response to {{form-name}}',
      },
      ko: {
        body: '<p>{{form-name}}에 새 응답이 들어왔습니다.</p><p>응답 번호: {{response-number}} / 접수 시각: {{received-at}}</p><p>아래 주소에서 확인하세요. {{response-link}}</p>',
        title: '[{{site-name}}] {{form-name}}에 새 응답이 들어왔습니다',
      },
    },
    id: 'forms-received',
    inDefaultLanguage: true,
    name: { en: 'New form response', ko: '폼 접수 알림' },
    note: {
      en: 'Goes to the addresses of a form when it gets a response. As they belong to administrators, it is always in the default language.',
      ko: '폼에 새 응답이 들어오면 폼마다 정한 주소로 보냅니다. 받는 사람이 관리자라 늘 기본 언어로 나갑니다.',
    },
    values: [
      {
        example: { en: 'Example site', ko: '예시 사이트' },
        key: 'site-name',
        name: { en: 'Site name', ko: '사이트 이름' },
        needed: false,
      },
      {
        example: { en: 'Group visits', ko: '단체 관람 신청' },
        key: 'form-name',
        name: { en: 'Form name', ko: '폼 이름' },
        needed: false,
      },
      {
        example: { en: '12', ko: '12' },
        key: 'response-number',
        name: { en: 'Response number', ko: '응답 번호' },
        needed: false,
      },
      {
        example: { en: '2026-12-25 14:22', ko: '2026-12-25 14:22' },
        key: 'received-at',
        name: { en: 'Received at', ko: '접수 시각' },
        needed: false,
      },
      {
        example: {
          en: 'https://cms.example.com/forms/submissions',
          ko: 'https://cms.example.com/forms/submissions',
        },
        key: 'response-link',
        name: { en: 'Response link', ko: '응답 링크' },
        needed: true,
      },
    ],
  },
]
