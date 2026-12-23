import { Image } from '@tiptap/extension-image'
import { TableKit } from '@tiptap/extension-table'
import StarterKit from '@tiptap/starter-kit'

import { isLinkAddress } from '@/lib/rich-text-paste'

/** Where the browser finds a file of the media library. */
export const mediaUrl = (reference: string) =>
  `/api/media/file?reference=${encodeURIComponent(reference)}`

/** Keeps the reference in the text and shows the file behind it. */
const MediaImage = Image.extend({
  addNodeView() {
    return ({ node }) => {
      const dom = document.createElement('img')
      dom.src = mediaUrl(node.attrs.src)
      dom.alt = node.attrs.alt ?? ''
      return { dom }
    }
  },
  parseHTML() {
    return [{ tag: 'img[src^="media:"]' }]
  },
})

/** Exactly the formats that `RichText` of the server keeps. */
export const extensions = [
  StarterKit.configure({
    code: false,
    codeBlock: false,
    heading: { levels: [2, 3] },
    horizontalRule: false,
    link: {
      HTMLAttributes: { rel: null, target: null },
      autolink: false,
      isAllowedUri: (address) => isLinkAddress(address ?? ''),
      openOnClick: false,
    },
    strike: false,
  }),
  MediaImage,
  TableKit.configure({ table: { resizable: false } }),
]
