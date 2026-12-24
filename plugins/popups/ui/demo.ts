import { json } from '@/lib/demo'
import { demoDay as day, demoShown } from '@/lib/demo-shown'
import type { PluginDemo } from '@/lib/plugin-parts'
import { plainText } from '@/lib/rich-text'

import type { Display, PopupFields } from './api'

const text = (...paragraphs: string[]): PopupFields => ({
  alt: '',
  body: { html: paragraphs.map((words) => `<p>${words}</p>`).join('') },
  image: null,
  kind: 'text',
  link: '',
  newWindow: false,
})
const picture = (alt: string, link: string): PopupFields => ({
  ...text(),
  alt,
  image: `media:${'2'.repeat(32)}`,
  kind: 'image',
  link,
})
/** Without what the other kind had, as the server keeps it. */
const tidy = (fields: PopupFields): PopupFields =>
  fields.kind === 'image'
    ? { ...fields, body: { html: '' } }
    : { ...text(), body: fields.body }

export const demo: PluginDemo = (server) => {
  const popups = demoShown<PopupFields, object>(server, {
    begin: ({ fields }) => ({
      fields: { ...fields, alt: '', body: { html: '' } },
      title: '',
    }),
    collection: 'popups',
    isWritten: ({ fields, title }) =>
      Boolean(
        title.trim() &&
        (fields.kind === 'image'
          ? fields.image && fields.alt.trim()
          : plainText(fields.body).trim()),
      ),
    label: { en: 'Popups', ko: '팝업' },
    ownOf: () => ({}),
    restoredNote: {
      en: 'Restored the popup {name}. It is not on the site until someone shows it again.',
      ko: '{name} 팝업을 복원했습니다. 노출은 끝난 상태라 [다시 노출]을 눌러야 사이트에 보입니다.',
    },
    severalNote: {
      en: 'Popups are not on the site until someone shows them again.',
      ko: '팝업은 노출이 끝난 상태로 돌아왔습니다. [다시 노출]을 눌러야 사이트에 보입니다.',
    },
    source: ({ fields: { alt, body, image, kind, link }, title }) =>
      kind === 'image' ? [title, image, alt, link] : [title, body.html],
    words: ({ alt, body, link }) => `${plainText(body)} ${alt} ${link}`,
  })
  const { make } = popups
  popups.fill([
    make(
      'popup-holiday',
      '연말 휴관 안내',
      [day(20), day(38)],
      text(
        '12월 31일부터 1월 2일까지 휴관합니다. 온라인 예약은 그대로 받습니다.',
      ),
      {},
    ),
    make(
      'popup-parking',
      '축제 기간 주차 안내',
      [day(-6), day(3)],
      text(
        '11월 8일(토)과 9일(일)에는 본관 주차장을 쓸 수 없습니다. 시청 공영주차장(도보 5분)을 이용해 주세요.',
      ),
      {},
    ),
    make(
      'popup-sea',
      '특별전 예매 시작',
      [day(-12), null],
      picture(
        '특별전 바다의 기억, 온라인 예매를 시작합니다',
        '/exhibitions/sea',
      ),
      {},
      {
        fields: picture(
          'Memories of the Sea: tickets are on sale online',
          '/exhibitions/sea',
        ),
        title: 'Tickets for Memories of the Sea',
      },
    ),
    make(
      'popup-check',
      '시스템 점검 안내',
      [day(-42), day(-41)],
      text('9월 20일 밤 12시부터 새벽 4시까지 예약을 받지 않습니다.'),
      {},
      {
        fields: text(
          'You cannot book from midnight to 4 a.m. on September 20.',
        ),
        title: 'System maintenance',
      },
    ),
  ])

  return {
    ...popups.answers,
    answer: (request) => {
      const { body, method, path } = request
      if (!/^\/api\/popups(\/|$)/.test(path)) return
      if (path === '/api/popups/settings') {
        if (method === 'PATCH') Object.assign(server.settings.popups, body)
        return json(server.settings.popups)
      }
      const { fields } = body as { fields?: PopupFields }
      return popups.answer(
        {
          ...request,
          body: { ...body, ...(fields && { fields: tidy(fields) }) },
        },
        { more: { display: server.settings.popups } },
      )
    },
    records: [
      {
        action: 'settingsChanged',
        actor: 'admin',
        hours: 150,
        kind: 'change',
        name: 'settings.changed',
        payload: {
          changes: [
            { after: 1, before: 3, key: 'atOnce' },
            { after: 5, before: 10, key: 'seconds' },
          ],
          plugin: 'popups',
        },
      },
      {
        action: 'published',
        actor: 'editor',
        hours: 144,
        kind: 'change',
        name: 'content.published',
        payload: {
          content: { collection: 'popups', title: '축제 기간 주차 안내' },
        },
      },
    ],
    settings: {
      atOnce: 1,
      autoAdvance: true,
      seconds: 5,
    } satisfies Display,
  }
}
