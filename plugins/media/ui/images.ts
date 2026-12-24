import { useQuery } from '@tanstack/react-query'

import type { ImageLibrary } from '@/lib/plugin-parts'
import { DEMO_MODE } from '@/lib/session'

import { mediaInfoQuery, mediaRulesQuery } from './api'
import { demoAddress } from './demo'
import { MediaPicker } from './MediaPicker'

export const images: ImageLibrary = {
  addressOf: (reference) =>
    DEMO_MODE
      ? demoAddress(reference)
      : `/api/media/file?reference=${encodeURIComponent(reference)}`,
  Picker: MediaPicker,
  useAltRequired: () => useQuery(mediaRulesQuery).data?.altTextRequired ?? true,
  useImageInfo: (reference) =>
    useQuery({ ...mediaInfoQuery(reference), enabled: Boolean(reference) })
      .data,
}
