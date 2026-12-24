import { css } from '@devup-ui/react'
import { Image } from '@tiptap/extension-image'
import { TableKit } from '@tiptap/extension-table'
import StarterKit from '@tiptap/starter-kit'

import { imageAddress, ImagePicker } from '@/lib/images'
import { readLocale } from '@/lib/locale'
import { isLinkAddress } from '@/lib/rich-text-paste'

import { editorText } from './editor-text'

/** Stands in for an image that no plugin of the build can show. */
function absentImage() {
  const box = document.createElement('div')
  box.className = css({
    bg: '$gray100',
    border: 'solid 1px $borderLight',
    borderRadius: '8px',
    color: '$caption',
    px: '16px',
    py: '24px',
    textAlign: 'center',
    typography: 'caption',
    wordBreak: 'keep-all',
  })
  box.dataset.absent = ''
  box.textContent = editorText(readLocale()).imageAbsent
  return box
}

/** Keeps the reference in the text and shows the file behind it. */
const MediaImage = Image.extend({
  addNodeView() {
    return ({ node }) => {
      if (!ImagePicker) return { dom: absentImage() }
      const dom = document.createElement('img')
      dom.src = imageAddress(node.attrs.src)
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
