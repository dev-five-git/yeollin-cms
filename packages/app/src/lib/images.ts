import { parts } from '@/plugin-parts/images'

const [library] = Object.values(parts)
const notNeeded = () => false
const unknown = () => undefined

/**
 * Images for content, which come from a plugin. A build without such a plugin has
 * no `ImagePicker`, and nothing that would open one.
 */
export const ImagePicker = library?.Picker
export const imageAddress = (reference: string) =>
  library?.addressOf(reference) ?? ''
export const useAltRequired = library?.useAltRequired ?? notNeeded
export const useImageInfo = library?.useImageInfo ?? unknown
