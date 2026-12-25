import { entryText } from '@/components/entry/entry-text'
import type { Locale } from '@/lib/locale'

export const QUESTION = { en: 'question', ko: '질문' }

const ko = {
  add: '질문 추가',
  answer: {
    error: '답변을 입력하세요.',
    label: '답변',
    needed: '답변을 입력하세요. 아직 쓰는 중이면 공개를 끄고 저장하세요.',
    placeholder: '답변을 입력하세요',
  },
  categories: {
    add: '분류 추가',
    added: '분류를 추가했습니다.',
    change: '분류 수정',
    changed: '분류를 수정했습니다.',
    confirm: '추가',
    deleted: '분류를 삭제했습니다.',
    deleteText: (count: number) =>
      `${count > 0 ? `이 분류를 쓰는 질문 ${count}개는 지워지지 않고 '분류 없음'이 됩니다. ` : ''}지운 분류는 되돌릴 수 없습니다.`,
    deleteTitle: '분류를 삭제할까요?',
    empty: '아직 만든 분류가 없습니다',
    failed: '분류를 불러오지 못했습니다',
    fallback: (language: string) => `비우면 ${language} 이름을 보냅니다.`,
    help: '질문 목록과 사이트에 이 순서대로 보입니다. 분류가 없는 질문은 맨 뒤에 나옵니다.',
    helpEmpty:
      '분류를 만들지 않으면 질문 목록과 사이트에 분류가 나오지 않습니다.',
    missing: '분류 이름을 입력하세요.',
    name: '이름',
    placeholders: { en: '예: Facilities', ko: '예: 시설 이용' } as Record<
      string,
      string
    >,
    column: '질문',
    questions: (count: number) => `${count}개`,
    questionsOf: (count: number) => `질문 ${count}개`,
    taken: '이미 있는 분류입니다.',
    title: '분류',
  },
  category: {
    all: '전체',
    gone: "고른 분류가 지워져 '분류 없음'으로 바꿨습니다. 확인하고 저장하세요.",
    label: '분류',
    none: '분류 없음',
    of: (name: string) => `분류 ${name}`,
  },
  empty: '아직 등록한 질문이 없습니다',
  emptyCategory: '이 분류에 등록한 질문이 없습니다',
  heading: {
    error: '질문을 입력하세요.',
    label: '질문',
    placeholder: '질문을 입력하세요',
  },
  locked:
    '질문과 답변을 모두 쓰면 체크할 수 있습니다. 체크한 번역만 사이트에 나갑니다.',
  public: {
    appears: '저장하면 바로 사이트에 보입니다.',
    disappears: '저장하면 사이트에서 바로 사라집니다.',
    help: (owner: string) =>
      `모든 언어가 함께 씁니다. ${owner} 탭에서 바꿀 수 있습니다.`,
    hidden: '비공개로 바꿨습니다.',
    label: '공개',
    of: (question: string) => `${question}: 공개`,
    private: '비공개',
    refused: '답변을 쓴 뒤에 공개할 수 있습니다.',
    shown: '공개했습니다.',
    title: '공개 설정',
  },
  saved: { options: '분류' },
  search: '질문으로 검색',
  settings: 'FAQ 설정',
  source: (owner: string) => `${owner} 질문이나 답변이 바뀌었습니다`,
  title: 'FAQ',
}

const en: typeof ko = {
  add: 'Add question',
  answer: {
    error: 'Enter the answer.',
    label: 'Answer',
    needed:
      'Enter the answer. If you are still writing it, turn off Public and save.',
    placeholder: 'Enter the answer',
  },
  categories: {
    add: 'Add category',
    added: 'Added the category.',
    change: 'Edit category',
    changed: 'Changed the category.',
    confirm: 'Add',
    deleted: 'Deleted the category.',
    deleteText: (count) =>
      `${count > 0 ? `${count} ${count === 1 ? 'question' : 'questions'} with this category will stay and have no category. ` : ''}You cannot undo this.`,
    deleteTitle: 'Delete this category?',
    empty: 'No categories yet',
    failed: 'Could not load the categories',
    fallback: (language) =>
      `If this is empty, the site gets the name in ${language}.`,
    help: 'The list and the site show them in this order. Questions without a category come last.',
    helpEmpty:
      'Without categories, neither the list nor the site shows any for the questions.',
    missing: 'Enter a name for the category.',
    name: 'Name',
    placeholders: { en: 'Such as Facilities', ko: 'Such as 시설 이용' },
    column: 'Questions',
    questions: (count) => String(count),
    questionsOf: (count) =>
      `${count} ${count === 1 ? 'question' : 'questions'}`,
    taken: 'There is a category with this name.',
    title: 'Categories',
  },
  category: {
    all: 'All',
    gone: 'Someone deleted the category you chose, so this is now set to No category. Check it and save.',
    label: 'Category',
    none: 'No category',
    of: (name) => `Category: ${name}`,
  },
  empty: 'No questions yet',
  emptyCategory: 'No questions in this category',
  heading: {
    error: 'Enter the question.',
    label: 'Question',
    placeholder: 'Enter the question',
  },
  locked:
    'Can be checked once the question and the answer are written. Only checked translations are on the site.',
  public: {
    appears: 'The site shows it as soon as you save.',
    disappears: 'The site stops showing it as soon as you save.',
    help: (owner) =>
      `Every language uses these. They can be changed in the ${owner} tab.`,
    hidden: 'It is private now.',
    label: 'Public',
    of: (question) => `${question}: public`,
    private: 'Private',
    refused: 'Write the answer before you make it public.',
    shown: 'It is public now.',
    title: 'On the site',
  },
  saved: { options: 'the category' },
  search: 'Search questions',
  settings: 'FAQ settings',
  source: (owner) => `The ${owner} question or answer has changed`,
  title: 'FAQ',
}

const words = (locale: Locale) => ({
  ...entryText(locale, QUESTION),
  ...{ en, ko }[locale],
})
export type FaqText = ReturnType<typeof words>
export const faqText: (locale: Locale) => FaqText = words
