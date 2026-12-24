import { useQuery } from '@tanstack/react-query'

import { type ContentConflict, editTime } from '@/lib/content-edit'
import { type Locale, useLocale } from '@/lib/locale'
import { siteQuery } from '@/lib/site'

import { particle } from './list-words'

/** `thing` is what one entry is called: page, 페이지. */
const textOf = (locale: Locale, thing: string) =>
  ({
    en: {
      back: 'Back to my text',
      changed: (who: string, time: string, what: string) =>
        `${who} changed ${what} at ${time}.`,
      compare: (who: string, time: string, what: string) =>
        `Shows only what differs from ${what} that ${who} saved at ${time}.`,
      copy: 'You can copy parts into your text.',
      empty: 'Empty',
      compareAll:
        'Shows only what differs from the latest version that others saved.',
      compareTitle: 'Compare with the latest version',
      changedPart: {
        content: (language: string) =>
          `the ${language} content of this ${thing}`,
        media: () => `the main image of this ${thing}`,
        options: () => `the settings of this ${thing}`,
        slug: () => `the address of this ${thing}`,
      },
      deleted: (who: string, time: string, restore: string) =>
        `${who} deleted this ${thing} at ${time}, so it cannot be saved. ${restore}What you wrote is still on the screen. Copy the parts you need.`,
      deletedTitle: `This ${thing} was deleted`,
      kept: (who: string) =>
        `What you wrote is still here. "Save anyway" replaces the changes of ${who} with yours.`,
      latest: 'Latest',
      list: 'To the list',
      mine: 'What I wrote',
      same: 'Nothing differs from the latest version.',
      save: 'Save anyway',
      savedPart: {
        content: (language: string) => `the ${language} content`,
        media: () => 'the main image',
        options: () => 'the settings',
        slug: () => 'the address',
      },
      show: 'Show latest version',
      title: 'Someone else changed this first',
    },
    ko: {
      back: '내 글로 돌아가기',
      changed: (who: string, time: string, what: string) =>
        `${who} 관리자가 ${time}에 ${what} 고쳤습니다.`,
      compare: (who: string, time: string, what: string) =>
        `${who} 관리자가 ${time}에 저장한 ${what} 다른 칸만 보여 줍니다.`,
      copy: '필요한 부분은 복사해서 내 글에 넣을 수 있습니다.',
      empty: '비어 있음',
      compareAll: '다른 관리자가 저장한 최신 내용과 다른 칸만 보여 줍니다.',
      compareTitle: '최신 내용과 비교',
      changedPart: {
        content: (language: string) => `이 ${thing}의 ${language} 내용을`,
        media: () => `이 ${thing}의 대표 이미지를`,
        options: () => `이 ${thing}의 게시 설정을`,
        slug: () => `이 ${thing}의 주소를`,
      },
      deleted: (who: string, time: string, restore: string) =>
        `${who} 관리자가 ${time}에 이 ${particle(thing, '을', '를')} 삭제해서 저장할 수 없습니다. ${restore}내가 쓴 내용은 아직 화면에 있으니 필요한 부분을 복사해 두세요.`,
      deletedTitle: `이 ${particle(thing, '이', '가')} 삭제되었습니다`,
      kept: (who: string) =>
        `내가 쓴 내용은 그대로 있습니다. [그래도 저장]을 누르면 ${who} 관리자가 고친 내용이 내 내용으로 바뀝니다.`,
      latest: '최신 내용',
      list: '목록으로',
      mine: '내가 쓴 내용',
      same: '최신 내용과 다른 칸이 없습니다.',
      save: '그래도 저장',
      savedPart: {
        content: (language: string) => `${language} 내용과`,
        media: () => '대표 이미지와',
        options: () => '게시 설정과',
        slug: () => '주소와',
      },
      show: '최신 내용 보기',
      title: '다른 관리자가 먼저 고쳤습니다',
    },
  })[locale]

export type EditText = ReturnType<typeof textOf>

/** What was edited, for a dialog that says something else than about pages. */
export type EditWords = Omit<EditText, 'changedPart' | 'savedPart'>

/** An edit that someone else made in the meantime, in words. */
export interface SeenEdit {
  at: string
  by: string
  /** Fits "… changed {this}". */
  changed: string
  part: string
  /** Fits "… differs from {this} that … saved". */
  saved: string
}

/** The parts of a page. One of its languages was being saved. */
export const pageEdits = (
  conflicts: ContentConflict[],
  language: string,
  text: EditText,
): SeenEdit[] =>
  conflicts.map(({ edit, part }) => ({
    at: edit.editedAt ?? '',
    by: edit.editedBy ?? '',
    changed: text.changedPart[part](language),
    part,
    saved: text.savedPart[part](language),
  }))

const PAGE = { en: 'page', ko: '페이지' }

export function useEditText(thing?: string) {
  const locale = useLocale()
  const timeZone = useQuery(siteQuery).data?.timeZone ?? 'Asia/Seoul'
  return {
    locale,
    text: textOf(locale, thing ?? PAGE[locale]),
    time: (value: string) => editTime(value, timeZone),
  }
}
