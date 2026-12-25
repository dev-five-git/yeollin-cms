import { type EntryText, entryText } from '@/components/entry/entry-text'
import type { Locale } from '@/lib/locale'
import { asObject, asTopic, listedInEnglish } from '@/lib/particles'

import type { PolicyStatus } from './api'

export const VERSION = { en: 'version', ko: '버전' }

const TEXT = {
  en: {
    add: 'Add policy',
    all: (count: number) => `Show all earlier versions (${count})`,
    back: 'To the policies',
    begin: 'Write the first version',
    body: {
      blank: 'Nothing was written.',
      error: 'Enter the text.',
      label: 'Text',
      needed:
        'Enter the text. If you are still writing it, leave the day empty and save.',
      placeholder: 'Enter the text',
    },
    columns: {
      author: 'Author',
      inForce: 'In force',
      kind: 'Policy',
      next: 'Next version',
      period: 'In force',
      version: 'Version',
    },
    continue: (number: number) => `Continue v${number}`,
    copy: 'Write a new version from this',
    earlier: 'Earlier versions',
    effective: {
      cleared: 'Saving makes it a draft again and takes it off the site.',
      empty: 'Choose a day',
      help: 'It takes effect at 00:00 on this day, and nobody can change it from then on. Without a day it stays a draft and off the site.',
      label: 'Effective date',
      late: (number: number, day: string) =>
        `Choose a day after ${day}, when v${number} took effect.`,
      now: 'Saving puts it in force at once, and nobody can change it.',
      planned: 'Saving publishes it on the site with its effective date.',
      started: 'It has taken effect, so this cannot change.',
      title: 'Schedule',
      tooEarly: 'Choose a later day.',
    },
    empty: 'There are no policies yet',
    ended: (first: string, last: string) =>
      `Earlier versions cannot change. This one was in force from ${first} to ${last}.`,
    exists: 'There is a version already that is not in force yet.',
    failed: 'Could not load the policies',
    frozen: 'A version cannot change once it has taken effect',
    from: (day: string) => `from ${day}`,
    hidden: {
      help: 'It goes on the site once the language is public, and nobody can change it from then on.',
      note: (language: string) =>
        `${language} is not public yet, so you can still change it. Once the language is public, nobody can.`,
      source: (language: string) =>
        `Match the translation to the ${language} text and save. It goes on the site once the language is public, and nobody can change it from then on.`,
    },
    inForce: 'It has taken effect, so nobody can change it.',
    kind: {
      added: 'Added the policy.',
      changed: 'Changed the policy.',
      confirm: 'Add and write the first version',
      deleted: 'Moved the policy to the trash.',
      deleteTitle: 'Delete this policy?',
      deleteWith: (number: number, status: PolicyStatus) =>
        `${status === 'planned' ? 'The planned' : 'The draft of'} v${number} goes with it.`,
      example: 'Such as Location terms',
      fallback: (language: string) =>
        `Without one, visitors get the ${language} name.`,
      firstNote: 'Next you write its first version (v1).',
      keep: 'A version has taken effect, so it cannot be deleted',
      missing: 'Enter a name.',
      name: 'Name',
      nameIn: (language: string) => `Name (${language})`,
      edit: 'Edit',
      rename: 'Edit the kind',
      renameNote:
        'Versions that have taken effect stay as they are with another name.',
      slug: 'Slug',
      slugFormat: 'Use small letters, digits, and hyphens (-) only.',
      slugHelp:
        'The public API uses it to ask for the policy. Small letters, digits, and hyphens (-) only.',
      slugLocked:
        'A version has taken effect, so it cannot change. The public API uses it to ask for the policy.',
      slugMissing: 'Enter a slug.',
      slugTaken: 'Another policy uses this slug. Enter another one.',
    },
    neverShown:
      'This translation was never on the site. Earlier versions cannot change.',
    none: 'None yet',
    now: 'now',
    outdated: (languages: string[]) =>
      `Saved. The ${listedInEnglish(languages)} translation stays off the site until someone looks at it and saves it.`,
    question: {
      nowConfirm: 'Put in force',
      nowText:
        'The day is today or earlier, so it takes effect as soon as you save. A version in force cannot be changed or deleted.',
      nowTitle: 'Put it in force now?',
      planText:
        'Saving publishes it on the site as the next version. You can change it until that day.',
      planTitle: 'Schedule this version?',
      publish: 'Publish',
      publishText:
        'The version is in force already, so saving publishes the translation at once. A published translation cannot be changed.',
      publishTitle: (languages: string[]) =>
        `Publish the ${listedInEnglish(languages)} translation?`,
      replaced: (number: number, day: string) =>
        `The last day of v${number}, now in force, becomes ${day}.`,
      unfinished: (languages: string[]) =>
        `The ${listedInEnglish(languages)} translation is not on the site yet. You can still write it once the version is in force.`,
    },
    see: 'View',
    seeInForce: (number: number) => `View v${number}, in force`,
    shared: (language: string) =>
      `Every language shares it. Change it in the ${language} tab.`,
    sourceLate: (language: string) =>
      `Match the translation to the ${language} text and save. Saving publishes it on the site, and nobody can change it from then on.`,
    status: {
      draft: 'Draft',
      inForce: 'In force',
      past: 'Earlier version',
      planned: 'Planned',
    },
    title: 'Policies',
    translation: {
      help: 'Only checked translations are on the site. Nobody can change them once the version is in force.',
      late: 'Checked, it is on the site as soon as you save, and nobody can change it from then on.',
      locked:
        'You can check this once there is a text. Only checked translations are on the site.',
      open: (language: string) =>
        `Translations that are not complete can still be written. The ${language} text cannot change.`,
    },
    unseen:
      'Until someone looks at it and saves it, this translation is not on the site.',
    writeNew: 'Write a new version',
  },
  ko: {
    add: '종류 추가',
    all: (count: number) => `이전 버전 모두 보기 (${count}개)`,
    back: '약관·방침 목록으로',
    begin: '첫 버전 작성',
    body: {
      blank: '쓴 내용이 없습니다.',
      error: '내용을 입력하세요.',
      label: '내용',
      needed: '내용을 입력하세요. 아직 쓰는 중이면 시행일을 비우고 저장하세요.',
      placeholder: '내용을 입력하세요',
    },
    columns: {
      author: '작성자',
      inForce: '시행 중',
      kind: '종류',
      next: '다음 버전',
      period: '시행 기간',
      version: '버전',
    },
    continue: (number: number) => `v${number} 이어서 작성`,
    copy: '이 내용으로 새 버전 작성',
    earlier: '이전 버전',
    effective: {
      cleared: '저장하면 작성 중으로 돌아가고 사이트에서 빠집니다.',
      empty: '날짜 선택',
      help: '이 날 0시에 시행되고, 그때부터 고칠 수 없습니다. 비워 두면 작성 중으로 남고 사이트에 나가지 않습니다.',
      label: '시행일',
      late: (number: number, day: string) =>
        `시행 중인 v${number}의 시행일(${day})보다 뒤로 정하세요.`,
      now: '저장하면 바로 시행되고 고칠 수 없습니다.',
      planned: '저장하면 시행일과 함께 사이트에 공개됩니다.',
      started: '시행된 버전이라 바꿀 수 없습니다.',
      title: '시행',
      tooEarly: '더 뒤의 날짜를 고르세요.',
    },
    empty: '아직 만든 종류가 없습니다',
    ended: (first: string, last: string) =>
      `지난 버전은 고칠 수 없습니다. ${first}부터 ${last}까지 시행되었습니다.`,
    exists: '시행 전인 버전이 이미 있습니다.',
    failed: '약관·방침을 불러오지 못했습니다',
    frozen: '시행일이 지난 버전은 고칠 수 없습니다',
    from: (day: string) => `${day}부터`,
    hidden: {
      help: '언어를 공개하면 사이트에 나가고, 그 뒤에는 고칠 수 없습니다.',
      note: (language: string) =>
        `${asTopic(language)} 아직 공개하지 않은 언어라 고칠 수 있습니다. 언어를 공개하면 그때부터 고칠 수 없습니다.`,
      source: (language: string) =>
        `${language}에 맞춰 번역을 확인하고 저장하세요. 언어를 공개하면 사이트에 나가고, 그 뒤에는 고칠 수 없습니다.`,
    },
    inForce: '이미 시행되어 고칠 수 없습니다.',
    kind: {
      added: '종류를 추가했습니다.',
      changed: '종류를 수정했습니다.',
      confirm: '만들고 첫 버전 쓰기',
      deleted: '종류를 삭제했습니다.',
      deleteTitle: '종류를 삭제할까요?',
      deleteWith: (number: number, status: PolicyStatus) =>
        `${status === 'planned' ? '시행 예정인' : '작성 중인'} v${number}도 함께 휴지통으로 옮깁니다.`,
      example: '예: Location Terms',
      fallback: (language: string) => `비우면 ${language} 이름을 보냅니다.`,
      firstNote: '만들면 첫 버전(v1) 작성 화면으로 바로 이동합니다.',
      keep: '시행된 버전이 있어 삭제할 수 없습니다',
      missing: '이름을 입력하세요.',
      name: '이름',
      nameIn: (language: string) => `이름 (${language})`,
      edit: '수정',
      rename: '종류 수정',
      renameNote: '이름을 바꿔도 시행된 버전의 내용은 그대로입니다.',
      slug: '주소 이름',
      slugFormat: '영문 소문자·숫자·하이픈(-)만 쓸 수 있습니다.',
      slugHelp:
        '공개 API에서 이 이름으로 불러옵니다. 영문 소문자·숫자·하이픈(-)만 쓸 수 있습니다.',
      slugLocked:
        '시행된 버전이 있어 바꿀 수 없습니다. 공개 API에서 이 이름으로 불러옵니다.',
      slugMissing: '주소 이름을 입력하세요.',
      slugTaken: '이미 쓰고 있는 주소 이름입니다. 다른 이름을 입력하세요.',
    },
    neverShown:
      '이 번역은 사이트에 나가지 않았습니다. 지난 버전은 고칠 수 없습니다.',
    none: '아직 없음',
    now: '시행 중',
    outdated: (languages: string[]) =>
      `저장했습니다. ${languages.join('·')} 번역은 확인하고 저장할 때까지 사이트에 나가지 않습니다.`,
    question: {
      nowConfirm: '시행',
      nowText:
        '시행일이 오늘이거나 지난 날짜라서 저장하면 바로 시행됩니다. 시행된 버전은 고치거나 지울 수 없습니다.',
      nowTitle: '지금 시행할까요?',
      planText:
        '저장하면 시행 예정 버전으로 사이트에 공개됩니다. 시행일 전까지는 고칠 수 있습니다.',
      planTitle: '시행 예정으로 저장할까요?',
      publish: '공개',
      publishText:
        '이미 시행된 버전이라 저장하면 사이트에 바로 공개됩니다. 공개한 번역은 고칠 수 없습니다.',
      publishTitle: (languages: string[]) =>
        `${asObject(`${languages.join('·')} 번역`)} 공개할까요?`,
      replaced: (number: number, day: string) =>
        `지금 시행 중인 ${asTopic(`v${number}`)} ${day}까지로 남습니다.`,
      unfinished: (languages: string[]) =>
        `${languages.join('·')} 번역은 아직 나가지 않습니다. 시행된 뒤에도 이어서 쓸 수 있습니다.`,
    },
    see: '보기',
    seeInForce: (number: number) => `시행 중인 v${number} 보기`,
    shared: (language: string) =>
      `모든 언어가 함께 씁니다. ${language} 탭에서 바꿀 수 있습니다.`,
    sourceLate: (language: string) =>
      `${language}에 맞춰 번역을 확인하고 저장하세요. 저장하면 사이트에 공개되고, 그 뒤에는 고칠 수 없습니다.`,
    status: {
      draft: '작성 중',
      inForce: '시행 중',
      past: '지난 버전',
      planned: '시행 예정',
    },
    title: '약관·방침',
    translation: {
      help: '체크한 번역만 사이트에 나갑니다. 시행된 뒤에는 고칠 수 없습니다.',
      late: '체크하고 저장하면 사이트에 공개되고, 그 뒤에는 고칠 수 없습니다.',
      locked:
        '내용을 쓰면 체크할 수 있습니다. 체크한 번역만 사이트에 나갑니다.',
      open: (language: string) =>
        `아직 완료하지 않은 번역은 이어서 쓸 수 있습니다. ${language}는 고칠 수 없습니다.`,
    },
    unseen: '확인하고 저장할 때까지 이 번역은 사이트에 나가지 않습니다.',
    writeNew: '새 버전 작성',
  },
}

type Own = (typeof TEXT)['ko']
export type PoliciesText = EntryText & Own & { translation: Own['translation'] }

export function policiesText(locale: Locale): PoliciesText {
  const usual = entryText(locale, VERSION)
  const own: Own = TEXT[locale]
  return {
    ...usual,
    ...own,
    sourceNote: (time) => `${usual.sourceNote(time)} ${own.unseen}`,
    translation: { ...usual.translation, ...own.translation },
  }
}
