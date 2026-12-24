import type { Locale } from '@/lib/locale'

const TEXT = {
  en: {
    others: 'Saved. Changes by another administrator were loaded as well.',
    saved: 'Saved.',
  },
  ko: {
    others: '저장했습니다. 다른 관리자가 바꾼 내용도 함께 불러왔습니다.',
    saved: '저장했습니다.',
  },
}

/** After saving settings. Values that nobody touched here may look different. */
export const savedNotice = (
  locale: Locale,
  others: boolean,
  saved = TEXT[locale].saved,
) => (others ? TEXT[locale].others : saved)
