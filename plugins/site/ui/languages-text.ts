import type { Locale } from '@/lib/locale'
import { listedInEnglish } from '@/lib/particles'

const TEXT = {
  en: {
    add: 'Add language',
    addConfirm: 'Add',
    adding: {
      found: (count: number) =>
        count === 1 ? '1 language found' : `${count} languages found`,
      help: 'Search by name or code, such as zh or vi.',
      label: 'Language',
      missing: 'Choose a language.',
      none: 'No such language',
      note: 'A new language starts out private. Make it public once the translations are done.',
    },
    blocked: {
      all: (name: string, count: number) =>
        `All ${count} entries with an unfinished ${name} translation, or one whose original has changed, are in the trash. Restore and translate them, or delete them for good.`,
      close: 'OK',
      entries: 'Show entries',
      note: (name: string, count: number) =>
        `${count} entries have an unfinished ${name} translation, or one whose original has changed. Check and save the translations first.`,
      some: (count: number) =>
        `${count} of them are in the trash. Restore and translate them, or delete them for good.`,
      title: 'The default language cannot be changed',
      trash: 'Show trash',
    },
    cancel: 'Cancel',
    collection: (name: string, complete: number, total: number) =>
      `${name} ${complete.toLocaleString()} / ${total.toLocaleString()}`,
    columns: {
      complete: 'Finished content',
      default: 'Default',
      name: 'Language',
      public: 'Public',
    },
    default: 'Default',
    defaultOf: (name: string) => `Make ${name} the default language`,
    hide: {
      confirm: 'Make private',
      note: (name: string) =>
        `Saving takes ${name} content off the site. It is not deleted, and is back once the language is public again.`,
      title: 'Make this language private?',
    },
    languages: 'Languages',
    missing: {
      defaultLanguage: 'Show the default language instead',
      empty: 'Send an entry without a text',
      note: 'Applies when the public API sends content to other sites.',
      title: 'Without a translation',
    },
    private: 'Private',
    public: 'Public',
    publicOf: (name: string) => `${name} on the site`,
    remove: (name: string) => `Delete ${name}`,
    removeDefault: 'The default language cannot be deleted',
    removing: {
      confirm: 'Delete',
      note: (name: string, count: number) =>
        `Saving hides ${count} ${count === 1 ? 'entry' : 'entries'} with ${name} content. Nothing is deleted, so it is back once you add the language again.`,
      title: 'Delete the language?',
    },
    switching: {
      confirm: 'Change',
      fills: (to: string, from: string, named: string[]) =>
        `What is empty in ${to} in the basic information${named.length > 0 ? ` and in the names of ${listedInEnglish(named)}` : ''} is filled with the ${from} text.`,
      note: (to: string, from: string) =>
        `From now on ${to} content is the source, and ${from} content is a translation. What is written stays in both languages.`,
      publicNote: (count: number) =>
        `Saving shows the translations of ${count} published entries on the site.`,
      publicTitle: (name: string) => `${name} becomes public as well`,
      stands: (name: string) =>
        `Languages without a translation show ${name} content, the default language, instead.`,
      title: 'Change the default language?',
    },
    title: 'Languages',
  },
  ko: {
    add: '언어 추가',
    addConfirm: '추가',
    adding: {
      found: (count: number) => `언어 ${count}개를 찾았습니다`,
      help: '이름이나 코드(예: zh, vi)로 찾을 수 있습니다.',
      label: '언어',
      missing: '언어를 고르세요.',
      none: '찾는 언어가 없습니다',
      note: '추가한 언어는 비공개로 시작합니다. 번역을 마친 뒤 공개로 바꾸세요.',
    },
    blocked: {
      all: (name: string, count: number) =>
        `${name} 번역이 끝나지 않았거나 원문이 바뀐 항목 ${count.toLocaleString()}건이 모두 휴지통에 있습니다. 복원해서 번역하거나 영구 삭제하세요.`,
      close: '확인',
      entries: '항목 보기',
      note: (name: string, count: number) =>
        `${name} 번역이 끝나지 않았거나 원문이 바뀐 항목이 ${count.toLocaleString()}건 있습니다. 번역을 확인하고 저장한 뒤에 바꿀 수 있습니다.`,
      some: (count: number) =>
        `이 중 ${count.toLocaleString()}건은 휴지통에 있습니다. 복원해서 번역하거나 영구 삭제하세요.`,
      title: '기본 언어를 바꿀 수 없습니다',
      trash: '휴지통 보기',
    },
    cancel: '취소',
    collection: (name: string, complete: number, total: number) =>
      `${name} ${complete.toLocaleString()} / ${total.toLocaleString()}`,
    columns: {
      complete: '완료한 콘텐츠',
      default: '기본 언어',
      name: '언어',
      public: '공개',
    },
    default: '기본 언어',
    defaultOf: (name: string) => `${name} 기본 언어로 정하기`,
    hide: {
      confirm: '비공개로 바꾸기',
      note: (name: string) =>
        `저장하면 ${name} 콘텐츠가 사이트에서 빠집니다. 콘텐츠는 지워지지 않고 다시 공개하면 돌아옵니다.`,
      title: '이 언어를 비공개로 바꿀까요?',
    },
    languages: '사용 언어',
    missing: {
      defaultLanguage: '기본 언어 내용을 대신 보여 줌',
      empty: '비어 있는 것으로 보냄',
      note: '공개 API가 다른 사이트에 콘텐츠를 보낼 때 적용됩니다.',
      title: '번역이 없을 때',
    },
    private: '비공개',
    public: '공개',
    publicOf: (name: string) => `${name} 공개`,
    remove: (name: string) => `${name} 삭제`,
    removeDefault: '기본 언어는 삭제할 수 없음',
    removing: {
      confirm: '삭제',
      note: (name: string, count: number) =>
        `저장하면 ${name} 내용 ${count.toLocaleString()}건이 숨겨집니다. 지우지는 않으니 이 언어를 다시 추가하면 숨긴 내용이 되살아납니다.`,
      title: '언어를 삭제할까요?',
    },
    switching: {
      confirm: '바꾸기',
      fills: (to: string, from: string, named: string[]) =>
        `기본 정보${named.length > 0 ? `와 ${named.join('·')} 이름` : ''}에서 비어 있는 ${to} 칸은 ${from} 내용으로 채웁니다.`,
      note: (to: string, from: string) =>
        `앞으로는 ${to} 내용이 원문이 되고, ${from} 내용은 번역이 됩니다. 이미 쓴 내용은 두 언어 모두 그대로 남습니다.`,
      publicNote: (count: number) =>
        `저장하면 게시 중인 콘텐츠 ${count.toLocaleString()}건의 번역이 사이트에 보입니다.`,
      publicTitle: (name: string) => `${name}도 사이트에 공개됩니다`,
      stands: (name: string) =>
        `번역이 없는 언어에는 기본 언어인 ${name} 내용이 대신 나갑니다.`,
      title: '기본 언어를 바꿀까요?',
    },
    title: '언어',
  },
}

export type LanguagesText = (typeof TEXT)['ko']

export const languagesText = (locale: Locale): LanguagesText => TEXT[locale]
