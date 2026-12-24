import { liveLinks } from '@/lib/menu'
import type { PluginMenu } from '@/lib/plugin-parts'

import { type Board, boardsQuery, nameOf } from './api'
import { postsAddress } from './posts-api'

export const menu: PluginMenu = {
  live: liveLinks({
    ...boardsQuery,
    select: (boards: Board[]) =>
      boards
        .filter(({ inMenu }) => inMenu)
        .map(({ names, slug }) => ({
          label: {
            en: nameOf(names, 'en', 'ko'),
            ko: nameOf(names, 'ko', 'en'),
          },
          path: postsAddress(slug),
        })),
  }),
  stays: {
    en: 'Boards and the public API stay as they are.',
    ko: '게시판과 공개 API는 그대로입니다.',
  },
}
