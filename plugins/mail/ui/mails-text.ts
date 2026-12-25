import { particle } from '@/components/content/list-words'
import type { Locale } from '@/lib/locale'

import { inBraces } from './values'

/** A value with the particle that fits the end of its name. */
const withParticle = (name: string, closed: string, open: string) =>
  inBraces(name) + particle(name, closed, open).slice(name.length)

const TEXT = {
  en: {
    body: 'Body',
    bodyMissing: 'Enter the body.',
    cancel: 'Cancel',
    check: (count: number) => `Check what you entered (${count})`,
    complete: {
      help: (owner: string) =>
        `Until it is checked, people who use this language get mails in ${owner} as well.`,
      label: 'Translation complete',
      unused:
        'This mail is always sent in the default language. This text is used once you change the default language.',
      locked: 'Can be checked once the subject and the body are written.',
      title: (language: string) => `${language} translation`,
    },
    empty: 'Nothing sends mails yet',
    failed: 'Could not load the mails',
    first: {
      confirm: 'Restore',
      label: 'Restore the original text',
      text: 'The subject and the body change to the original text. Mails only have it once you press [Save].',
      title: 'Restore the original text?',
    },
    history: 'History',
    loadFailed: 'Could not load it. Try again.',
    more: 'More actions',
    needed: 'required',
    needsPassword: {
      text: 'Enter the password again in [Mail settings].',
      title: 'No mails can be sent now',
    },
    notSetUp: {
      text: 'Mails are sent once you connect a mail server in [Mail settings]. You can change what they say before.',
      title: 'Mails cannot be sent yet',
    },
    noun: 'template',
    open: (name: string) =>
      `The closing braces of {{${name} are missing. Choose the value again below.`,
    outdated: {
      text: (time: string) =>
        `Adapt it to what changed at ${time} and save. If there is nothing to correct, just save it.`,
      title: (owner: string) => `The ${owner} text has changed`,
    },
    retry: 'Try again',
    save: 'Save',
    saved: 'Saved.',
    savedButChanged: (owner: string) =>
      `Saved. Someone has changed the ${owner} text in the meantime, so check the translation again.`,
    saveFailed: 'Could not save. Check the network connection and try again.',
    settings: 'Mail settings',
    subject: 'Subject',
    subjectMissing: 'Enter the subject.',
    templates: 'Templates',
    test: 'Send a test mail',
    testHelp: (language: string) =>
      `It is sent with the ${language} text on this page, and with examples for the values.`,
    title: 'Mails',
    unknown: (name: string) =>
      `There is no value called ${inBraces(name)}. Choose one below.`,
    unwritten: {
      text: 'It is the pale text below. Once you write and save another one, mails have that.',
      title:
        'Nobody has written it yet, so mails have the original text in English',
    },
    valueMissing: (name: string) => `${inBraces(name)} is required.`,
    values: 'Values to insert · They go where you were writing last',
  },
  ko: {
    body: '본문',
    bodyMissing: '내용을 입력하세요.',
    cancel: '취소',
    check: (count: number) => `입력 내용을 확인하세요 (${count}개)`,
    complete: {
      help: (owner: string) =>
        `체크하지 않으면 이 언어를 쓰는 사람에게도 ${particle(owner, '으로', '로')} 보냅니다.`,
      label: '번역 완료',
      unused:
        '이 메일은 늘 기본 언어로 나갑니다. 이 문구는 기본 언어를 바꿨을 때 쓰입니다.',
      locked: '제목과 본문을 모두 쓰면 체크할 수 있습니다.',
      title: (language: string) => `${language} 번역`,
    },
    empty: '메일을 보내는 기능이 아직 없습니다',
    failed: '불러오지 못했습니다',
    first: {
      confirm: '되돌리기',
      label: '처음 문구로 되돌리기',
      text: '제목과 본문이 처음 문구로 바뀝니다. [저장]을 눌러야 메일에 적용됩니다.',
      title: '처음 문구로 되돌릴까요?',
    },
    history: '발송 이력',
    loadFailed: '불러오지 못했습니다. 다시 시도하세요.',
    more: '더 보기',
    needed: '필수',
    needsPassword: {
      text: '[메일 설정]에서 비밀번호를 다시 넣어 주세요.',
      title: '지금 메일을 보낼 수 없습니다',
    },
    notSetUp: {
      text: '[메일 설정]에서 메일 서버를 연결하면 메일이 나갑니다. 문구는 미리 고칠 수 있습니다.',
      title: '아직 메일을 보낼 수 없습니다',
    },
    noun: '템플릿',
    open: (name: string) =>
      `'{{${name}'에 닫는 괄호 }}가 없습니다. 아래에서 다시 골라 넣으세요.`,
    outdated: {
      text: (time: string) =>
        `${time}에 바뀐 내용에 맞춰 고치고 저장하세요. 고칠 것이 없으면 그대로 저장하면 됩니다.`,
      title: (owner: string) => `${owner} 원문이 바뀌었습니다`,
    },
    retry: '다시 시도',
    save: '저장',
    saved: '저장했습니다.',
    savedButChanged: (owner: string) =>
      `저장했습니다. 그사이 ${owner} 원문이 바뀌었으니 번역을 한 번 더 확인하세요.`,
    saveFailed:
      '저장하지 못했습니다. 네트워크 연결을 확인하고 다시 시도하세요.',
    settings: '메일 설정',
    subject: '제목',
    subjectMissing: '제목을 입력하세요.',
    templates: '메일 템플릿',
    test: '테스트 메일 보내기',
    testHelp: (language: string) =>
      `지금 화면에 쓴 ${language} 문구로 보냅니다. 값 자리에는 예시가 들어갑니다.`,
    title: '발송',
    unknown: (name: string) =>
      `${withParticle(name, '은', '는')} 쓸 수 없는 값입니다. 아래에서 골라 넣으세요.`,
    unwritten: {
      text: '아래에 흐리게 보이는 문구입니다. 새로 써서 저장하면 그다음 메일부터 그 문구로 나갑니다.',
      title: '아직 쓰지 않아 영어 처음 문구로 보냅니다',
    },
    valueMissing: (name: string) =>
      `${withParticle(name, '이', '가')} 꼭 있어야 합니다.`,
    values: '넣을 수 있는 값 · 누르면 마지막으로 쓰던 칸에 들어갑니다',
  },
}

export type MailsText = (typeof TEXT)['ko']

export const mailsText = (locale: Locale): MailsText => TEXT[locale]
