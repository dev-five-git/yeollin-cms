import { liveLinks } from '@/lib/menu'
import { nameOf } from '@/lib/names'
import type { PluginMenu } from '@/lib/plugin-parts'

import { type Board, boardsQuery } from './api'
import { postsAddress } from './posts-api'
import { APPROVALS_PATH } from './reviews-api'

export const menu: PluginMenu = {
  live: liveLinks({
    ...boardsQuery,
    select: (boards: Board[]) => [
      ...boards
        .filter(({ inMenu }) => inMenu)
        .map(({ names, slug }) => ({
          label: {
            en: nameOf(names, 'en', 'ko'),
            ko: nameOf(names, 'ko', 'en'),
          },
          path: postsAddress(slug),
        })),
      // Nobody has to approve anything elsewhere.
      ...(boards.some(({ approvalEnabled }) => approvalEnabled)
        ? [
            {
              label: { en: 'Approvals', ko: '승인 관리' },
              path: APPROVALS_PATH,
              separated: true,
            },
          ]
        : []),
    ],
  }),
  named: [
    { en: 'boards', ko: '게시판' },
    { en: 'categories', ko: '분류' },
  ],
  stays: {
    en: 'Boards and the public API stay as they are.',
    ko: '게시판과 공개 API는 그대로입니다.',
  },
}
