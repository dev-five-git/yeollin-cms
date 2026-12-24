import { parts } from '@/plugin-parts/home'

import type { Locale } from './locale'
import { toward } from './particles'

const [home] = Object.values(parts)

/** On a button that leads to the first page of the admin. */
export const toHome = (locale: Locale) =>
  locale === 'ko'
    ? toward(home?.title.ko ?? '첫 화면')
    : `Go to ${home?.title.en.toLowerCase() ?? 'the first page'}`
