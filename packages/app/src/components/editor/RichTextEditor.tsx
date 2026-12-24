'use client'

import { Box, Flex } from '@devup-ui/react'
import { ArrowUUpLeftIcon } from '@phosphor-icons/react/dist/ssr/ArrowUUpLeft'
import { ArrowUUpRightIcon } from '@phosphor-icons/react/dist/ssr/ArrowUUpRight'
import { ImageIcon } from '@phosphor-icons/react/dist/ssr/Image'
import { LinkSimpleIcon } from '@phosphor-icons/react/dist/ssr/LinkSimple'
import { ListBulletsIcon } from '@phosphor-icons/react/dist/ssr/ListBullets'
import { ListNumbersIcon } from '@phosphor-icons/react/dist/ssr/ListNumbers'
import { QuotesIcon } from '@phosphor-icons/react/dist/ssr/Quotes'
import { TableIcon } from '@phosphor-icons/react/dist/ssr/Table'
import { TextBIcon } from '@phosphor-icons/react/dist/ssr/TextB'
import { TextHOneIcon } from '@phosphor-icons/react/dist/ssr/TextHOne'
import { TextHTwoIcon } from '@phosphor-icons/react/dist/ssr/TextHTwo'
import { TextItalicIcon } from '@phosphor-icons/react/dist/ssr/TextItalic'
import { TextUnderlineIcon } from '@phosphor-icons/react/dist/ssr/TextUnderline'
import { NodeSelection, TextSelection } from '@tiptap/pm/state'
import {
  type Editor,
  EditorContent,
  useEditor,
  useEditorState,
} from '@tiptap/react'
import { useEffect, useRef, useState } from 'react'
import { createPortal } from 'react-dom'

import { Button } from '@/components/common/Button'
import { ImagePicker } from '@/lib/images'
import { useLocale } from '@/lib/locale'
import type { RichText } from '@/lib/rich-text'
import { cleanPaste } from '@/lib/rich-text-paste'
import { showToast } from '@/lib/toast'

import { AltDialog } from './AltDialog'
import { editorText } from './editor-text'
import { extensions } from './extensions'
import { LinkDialog, type LinkValue } from './LinkDialog'
import { TableDialog } from './TableDialog'
import { ToolBar } from './ToolBar'
import { ToolButton } from './ToolButton'

type Dialog = 'alt' | 'image' | 'link' | 'table'

/** What the toolbar shows about the place of the cursor. */
const stateOf = ({ editor }: { editor: Editor }) => ({
  alt: String(editor.getAttributes('image').alt ?? ''),
  blockquote: editor.isActive('blockquote'),
  bold: editor.isActive('bold'),
  bulletList: editor.isActive('bulletList'),
  canRedo: editor.can().redo(),
  canUndo: editor.can().undo(),
  heading2: editor.isActive('heading', { level: 2 }),
  heading3: editor.isActive('heading', { level: 3 }),
  image: editor.isActive('image'),
  italic: editor.isActive('italic'),
  link: editor.isActive('link'),
  linkAddress: String(editor.getAttributes('link').href ?? ''),
  linkInNewWindow: editor.getAttributes('link').target === '_blank',
  orderedList: editor.isActive('orderedList'),
  selectedText: editor.state.doc.textBetween(
    editor.state.selection.from,
    editor.state.selection.to,
    ' ',
  ),
  table: editor.isActive('table'),
  underline: editor.isActive('underline'),
})

/**
 * The text without the empty paragraph that the editor keeps below a quote, list,
 * table, heading, or image. It is there to go on writing, and nobody wrote it.
 */
function writtenHtml(editor: Editor) {
  const { doc } = editor.state
  const beforeLast = doc.childCount > 1 && doc.child(doc.childCount - 2)
  const html = editor.getHTML()
  return beforeLast && beforeLast.type.name !== 'paragraph'
    ? html.replace(/<p><\/p>$/, '')
    : html
}

function Divider() {
  return <Box bg="$border" flexShrink={0} h="20px" w="1px" />
}

/**
 * Writes formatted text. Shared by every screen with a body.
 * Figma: 본문 편집기 (230:54118).
 */
export function RichTextEditor({
  disabled = false,
  invalid = false,
  labelledBy,
  onChange,
  placeholder,
  suggestAlt = false,
  value,
}: {
  disabled?: boolean
  invalid?: boolean
  /** Id of the visible label. */
  labelledBy: string
  onChange: (value: RichText) => void
  /** Shown while there is no text. */
  placeholder?: string
  /** Images bring the description of the library, for the default language. */
  suggestAlt?: boolean
  /** Read once. A new `key` starts with another text. */
  value: RichText
}) {
  const text = editorText(useLocale())
  // How the editor writes the text it was given. Until that changes, the text
  // counts as untouched, however the server had written it.
  const untouched = useRef({ html: '', value })

  const skipImages = (count: number) => {
    if (count) showToast(text.skipped(count, Boolean(ImagePicker)), 'info')
  }
  const editor = useEditor({
    content: value.html,
    editable: !disabled,
    editorProps: {
      attributes: {
        'aria-labelledby': labelledBy,
        'aria-multiline': 'true',
        ...(placeholder && { 'data-placeholder': placeholder }),
        role: 'textbox',
      },
      handleDrop: (_, event, __, moved) => {
        const files = event.dataTransfer?.files.length ?? 0
        if (moved || !files) return false
        event.preventDefault()
        skipImages(files)
        return true
      },
      handlePaste: (_, event) => {
        const data = event.clipboardData
        const files = data?.files.length ?? 0
        if (!data || !files || data.types.includes('text/html')) return false
        skipImages(files)
        return true
      },
      transformPastedHTML: (html) => {
        const pasted = cleanPaste(html)
        skipImages(pasted.images)
        return pasted.html
      },
    },
    extensions,
    immediatelyRender: false,
    onCreate: ({ editor: created }) => {
      untouched.current = { html: writtenHtml(created), value }
    },
    onUpdate: ({ editor: updated }) => {
      const html = writtenHtml(updated)
      const before = untouched.current
      onChange(html === before.html ? before.value : { html })
    },
    parseOptions: { preserveWhitespace: true },
  })
  // As high as the empty editor, so nothing moves.
  if (!editor) return <Box h="367px" />
  return (
    <EditorFrame
      disabled={disabled}
      editor={editor}
      invalid={invalid}
      suggestAlt={suggestAlt}
    />
  )
}

/** The toolbar and dialogs, once there is an editor to follow. */
function EditorFrame({
  disabled,
  editor,
  invalid,
  suggestAlt,
}: {
  disabled: boolean
  editor: Editor
  invalid: boolean
  suggestAlt: boolean
}) {
  const locale = useLocale()
  const text = editorText(locale)
  const [dialog, setDialog] = useState<Dialog | null>(null)
  const state = useEditorState({
    editor,
    selector: stateOf,
  })

  // The browser gives the focus back to the button that opened a dialog.
  const wasOpen = useRef(false)
  useEffect(() => {
    if (wasOpen.current && !dialog) editor.commands.focus()
    wasOpen.current = dialog !== null
  }, [dialog, editor])

  const run = () => editor.chain().focus()
  const close = () => setDialog(null)

  /** An image that is selected would be replaced by what is inserted. */
  const besideImage = () =>
    run().command(({ state: current, tr }) => {
      const { selection } = current
      if (!(selection instanceof NodeSelection)) return true
      const after = selection.to
      if (!tr.doc.nodeAt(after)?.isTextblock) {
        tr.insert(after, current.schema.nodes.paragraph.create())
      }
      tr.setSelection(TextSelection.create(tr.doc, after + 1))
      return true
    })

  const openLink = () => {
    // The whole link, also from its middle.
    if (state.link) run().extendMarkRange('link').run()
    setDialog('link')
  }
  const saveLink = ({ address, newWindow, text: words }: LinkValue) => {
    const mark = { href: address, target: newWindow ? '_blank' : null }
    if (words === state.selectedText) run().setLink(mark).run()
    else {
      run()
        .insertContent({
          marks: [{ attrs: mark, type: 'link' }],
          text: words,
          type: 'text',
        })
        .run()
    }
    setDialog(null)
  }

  const groups = [
    [
      {
        icon: TextHOneIcon,
        name: text.heading2,
        onClick: () => run().toggleHeading({ level: 2 }).run(),
        pressed: state.heading2,
        shortcut: 'Ctrl+Alt+2',
      },
      {
        icon: TextHTwoIcon,
        name: text.heading3,
        onClick: () => run().toggleHeading({ level: 3 }).run(),
        pressed: state.heading3,
        shortcut: 'Ctrl+Alt+3',
      },
    ],
    [
      {
        icon: TextBIcon,
        name: text.bold,
        onClick: () => run().toggleBold().run(),
        pressed: state.bold,
        shortcut: 'Ctrl+B',
      },
      {
        icon: TextItalicIcon,
        name: text.italic,
        onClick: () => run().toggleItalic().run(),
        pressed: state.italic,
        shortcut: 'Ctrl+I',
      },
      {
        icon: TextUnderlineIcon,
        name: text.underline,
        onClick: () => run().toggleUnderline().run(),
        pressed: state.underline,
        shortcut: 'Ctrl+U',
      },
    ],
    [
      {
        icon: ListBulletsIcon,
        name: text.bulletList,
        onClick: () => run().toggleBulletList().run(),
        pressed: state.bulletList,
        shortcut: 'Ctrl+Shift+8',
      },
      {
        icon: ListNumbersIcon,
        name: text.orderedList,
        onClick: () => run().toggleOrderedList().run(),
        pressed: state.orderedList,
        shortcut: 'Ctrl+Shift+7',
      },
      {
        icon: QuotesIcon,
        name: text.blockquote,
        onClick: () => run().toggleBlockquote().run(),
        pressed: state.blockquote,
        shortcut: 'Ctrl+Shift+B',
      },
    ],
    [
      {
        icon: LinkSimpleIcon,
        name: text.link,
        onClick: openLink,
        pressed: state.link,
      },
      ...(ImagePicker
        ? [
            {
              icon: ImageIcon,
              name: text.image,
              onClick: () => setDialog('image'),
            },
          ]
        : []),
      {
        icon: TableIcon,
        name: text.table,
        onClick: () => setDialog('table'),
      },
    ],
    [
      {
        disabled: !state.canUndo,
        icon: ArrowUUpLeftIcon,
        name: text.undo,
        onClick: () => run().undo().run(),
        shortcut: 'Ctrl+Z',
      },
      {
        disabled: !state.canRedo,
        icon: ArrowUUpRightIcon,
        name: text.redo,
        onClick: () => run().redo().run(),
        shortcut: 'Ctrl+Shift+Z',
      },
    ],
  ]

  const blockTools = state.image
    ? [
        ...(ImagePicker
          ? [{ name: text.editAlt, onClick: () => setDialog('alt') }]
          : []),
        {
          danger: true,
          name: text.remove,
          onClick: () => run().deleteSelection().run(),
        },
      ]
    : [
        { name: text.rowAdd, onClick: () => run().addRowAfter().run() },
        { name: text.columnAdd, onClick: () => run().addColumnAfter().run() },
        { name: text.rowDelete, onClick: () => run().deleteRow().run() },
        { name: text.columnDelete, onClick: () => run().deleteColumn().run() },
        {
          danger: true,
          name: text.tableDelete,
          onClick: () => run().deleteTable().run(),
        },
      ]

  return (
    <Box
      _focusWithin={{
        borderColor: invalid ? '$error' : '$primary',
        boxShadow: invalid
          ? 'inset 0 0 0 1px $error'
          : 'inset 0 0 0 1px $primary',
      }}
      bg="$innerBg"
      border="solid 1px"
      borderColor={invalid ? '$error' : '$border'}
      borderRadius="8px"
      boxShadow={invalid ? 'inset 0 0 0 1px $error' : 'none'}
      lang={locale}
    >
      <ToolBar label={text.toolbar}>
        {groups.map((group, index) => (
          <Flex
            key={group[0].name}
            alignItems="center"
            flexShrink={0}
            gap="2px"
          >
            {index > 0 && <Divider />}
            {group.map(({ icon: Icon, ...tool }) => (
              <ToolButton
                key={tool.name}
                {...tool}
                disabled={disabled || ('disabled' in tool && tool.disabled)}
              >
                <Icon aria-hidden="true" size={20} />
              </ToolButton>
            ))}
          </Flex>
        ))}
      </ToolBar>
      {(state.image || state.table) && (
        <Flex
          aria-label={state.image ? text.image : text.table}
          bg="$gray100"
          borderBottom="solid 1px $border"
          flexWrap="wrap"
          gap="8px"
          px="8px"
          py="6px"
          role="toolbar"
        >
          {blockTools.map(({ danger, name, onClick }) => (
            <Button
              key={name}
              disabled={disabled}
              onClick={onClick}
              onMouseDown={(event) => event.preventDefault()}
              size="sm"
              variant={danger ? 'dangerSecondary' : 'secondary'}
            >
              {name}
            </Button>
          ))}
        </Flex>
      )}
      <Box
        color="$text"
        selectors={{
          '& .ProseMirror': {
            minHeight: '320px',
            outline: 'none',
            overflowWrap: 'anywhere',
            padding: '20px 24px 24px',
          },
          // The class twice, to win over the margins of the blocks below.
          '& .ProseMirror.ProseMirror > * + *': { marginTop: '12px' },
          '& .ProseMirror:has(> p:only-child > br:only-child)::before': {
            color: '$caption',
            content: 'attr(data-placeholder)',
            float: 'left',
            height: '0',
            pointerEvents: 'none',
          },
          '& .ProseMirror a': {
            color: '$link',
            textDecoration: 'underline',
          },
          '& .ProseMirror blockquote': {
            borderLeft: 'solid 3px $border',
            margin: '0',
            paddingLeft: '16px',
          },
          '& .ProseMirror h2': {
            color: '$title',
            fontSize: '22px',
            fontWeight: '700',
            lineHeight: '32px',
            margin: '0',
          },
          '& .ProseMirror h3': {
            color: '$title',
            fontSize: '18px',
            fontWeight: '700',
            lineHeight: '28px',
            margin: '0',
          },
          '& .ProseMirror img': {
            borderRadius: '8px',
            display: 'block',
            maxWidth: '100%',
          },
          '& .ProseMirror img.ProseMirror-selectednode, & .ProseMirror [data-absent].ProseMirror-selectednode':
            {
              outline: 'solid 2px $primary',
            },
          '& .ProseMirror p': { margin: '0' },
          '& .ProseMirror .tableWrapper': { overflowX: 'auto' },
          '& .ProseMirror table': {
            borderCollapse: 'collapse',
            minWidth: '100%',
          },
          '& .ProseMirror td, & .ProseMirror th': {
            border: 'solid 1px $border',
            minWidth: '80px',
            padding: '8px 12px',
            textAlign: 'left',
            verticalAlign: 'top',
          },
          '& .ProseMirror th': { background: '$gray100', fontWeight: '600' },
          '& .ProseMirror ul, & .ProseMirror ol': {
            margin: '0',
            paddingLeft: '24px',
          },
        }}
        typography="body"
      >
        <EditorContent editor={editor} />
      </Box>

      {/* Outside of the page's own form, as a form cannot hold another. */}
      {dialog &&
        createPortal(
          <>
            {dialog === 'link' && (
              <LinkDialog
                editing={state.link}
                initial={{
                  address: state.linkAddress,
                  newWindow: state.linkInNewWindow,
                  text: state.selectedText,
                }}
                onClose={close}
                onRemove={() => {
                  run().unsetLink().run()
                  setDialog(null)
                }}
                onSave={saveLink}
                text={text}
              />
            )}
            {dialog === 'table' && (
              <TableDialog
                onClose={close}
                onInsert={(size) => {
                  besideImage().insertTable(size).run()
                  setDialog(null)
                }}
                text={text}
              />
            )}
            {dialog === 'image' && ImagePicker && (
              <ImagePicker
                onClose={close}
                onPick={(image) => {
                  besideImage().setImage(image).run()
                  besideImage().run()
                  setDialog(null)
                }}
                suggestAlt={suggestAlt}
              />
            )}
            {dialog === 'alt' && (
              <AltDialog
                initial={state.alt}
                onClose={close}
                onSave={(alt) => {
                  run().updateAttributes('image', { alt }).run()
                  setDialog(null)
                }}
                text={text}
              />
            )}
          </>,
          document.body,
        )}
    </Box>
  )
}
