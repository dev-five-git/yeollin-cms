'use client'

import { EditorContent, useEditor } from '@tiptap/react'

import type { RichText } from '@/lib/rich-text'

import { Blocks } from './Blocks'
import { extensions } from './extensions'

/** Formatted text to read. A new `key` shows another one. */
export function RichTextView({
  label,
  value,
}: {
  /** What it is, for people who do not see where it stands. */
  label: string
  value: RichText
}) {
  const editor = useEditor({
    content: value.html,
    editable: false,
    editorProps: { attributes: { 'aria-label': label, role: 'document' } },
    extensions,
    immediatelyRender: false,
  })
  return (
    <Blocks>
      <EditorContent editor={editor} />
    </Blocks>
  )
}
