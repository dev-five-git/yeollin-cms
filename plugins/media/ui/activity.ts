import type { PluginActivity } from '@/lib/plugin-parts'

const TEXT = {
  en: { alt: 'Alternative text', media: 'Media' },
  ko: { alt: '대체 텍스트', media: '미디어' },
}

const string = (value: unknown) => (typeof value === 'string' ? value : '')

export const activity: PluginActivity = {
  describe: ({ name, payload }, { locale, on }) => {
    const text = TEXT[locale]
    const file = (payload.media ?? {}) as { originalName?: string }
    switch (name) {
      case 'media.deleted':
        return on(text.media, string(payload.originalName))
      case 'media.updated':
        return on(text.media, string(file.originalName), [text.alt])
      case 'media.restored':
      case 'media.uploaded':
        return on(text.media, string(file.originalName))
    }
  },
  settings: (locale) =>
    locale === 'ko'
      ? {
          altTextRequired: {
            label: '대체 텍스트',
            switch: { off: '권장', on: '필수' },
          },
          maxDocumentMegabytes: { label: '문서 최대 크기', unit: 'MB' },
          maxUploadMegabytes: { label: '이미지 최대 크기', unit: 'MB' },
        }
      : {
          altTextRequired: {
            label: 'Alternative text',
            switch: { off: 'Recommended', on: 'Required' },
          },
          maxDocumentMegabytes: { label: 'Largest document', unit: 'MB' },
          maxUploadMegabytes: { label: 'Largest image', unit: 'MB' },
        },
  webhookEvents: [
    {
      name: 'media.uploaded',
      short: { en: 'Media uploaded', ko: '미디어 올림' },
      when: { en: 'A file is uploaded', ko: '미디어 파일을 올렸을 때' },
    },
    {
      name: 'media.deleted',
      short: { en: 'Media deleted', ko: '미디어 삭제' },
      when: { en: 'A file is deleted', ko: '미디어 파일을 삭제했을 때' },
    },
  ],
}
