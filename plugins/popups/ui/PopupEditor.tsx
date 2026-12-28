'use client'

import { Box, Text, VStack } from '@devup-ui/react'

import { Alert } from '@/components/common/Alert'
import { FieldError } from '@/components/common/Field'
import { SegmentedControl } from '@/components/common/SegmentedControl'
import { TextField } from '@/components/common/TextField'
import { editorWords } from '@/components/content/editor-words'
import { RichTextEditor } from '@/components/editor/RichTextEditor'
import type { FieldsProps } from '@/components/entry/EntryEditor'
import { AltField } from '@/components/shown/AltField'
import { ImageSlot } from '@/components/shown/ImageSlot'
import { LinkFields } from '@/components/shown/LinkFields'
import { pickImage } from '@/components/shown/pick-image'
import { type Days, isAddress } from '@/components/shown/shown'
import { ShownEditor, type ShownKind } from '@/components/shown/ShownEditor'
import { isEmpty } from '@/lib/content-draft'
import { ImagePicker, useAltRequired } from '@/lib/images'
import { useLocale } from '@/lib/locale'
import { plainText } from '@/lib/rich-text'

import { type Popup, type PopupFields, request } from './api'
import { POPUP, type PopupsText, popupsText } from './popups-text'

/** What people write in one language. */
interface Written extends PopupFields {
  title: string
}

const BLANK: Written = {
  alt: '',
  body: { html: '' },
  image: null,
  kind: 'text',
  link: '',
  newWindow: false,
  title: '',
}

/** An application without images only has the editor, whatever a popup was before. */
const kindOf = ({ kind }: PopupFields) => (ImagePicker ? kind : 'text')

const popupKind = (
  text: PopupsText,
  altRequired: boolean,
): ShownKind<Popup, Written, Days> => ({
  begin: {},
  blank: BLANK,
  bodyOf: ({ title, ...fields }) => ({ fields, title }),
  // The other kind needs other fields.
  clears: (next) => ('kind' in next ? ['alt', 'body', 'image', 'link'] : []),
  differences: ({ written: mine }, { written: latest }) => {
    const mark = (on: boolean) => (on ? '✓' : '')
    const rows = [
      [text.heading.label, ({ title }: Written) => title],
      [text.kind.label, ({ kind }: Written) => text.kind[kind]],
      [text.body.label, ({ body }: Written) => plainText(body)],
      [text.alt.label, ({ alt }: Written) => alt],
      [text.link.label, ({ link }: Written) => link],
      [text.link.newWindow, ({ newWindow }: Written) => mark(newWindow)],
    ] as const
    return [
      ...rows.map(([label, of]) => ({
        label,
        latest: of(latest),
        mine: of(mine),
        part: 'content',
      })),
      {
        image: true,
        label: text.kind.image,
        latest: latest.image ?? '',
        mine: mine.image ?? '',
        part: 'content',
      },
    ]
  },
  id: 'popup',
  locked: (written) => {
    const { locked } = text
    const titled = Boolean(written.title.trim())
    if (kindOf(written) === 'text') {
      return titled && !isEmpty(written.body) ? undefined : locked.text
    }
    if (!written.image) return altRequired ? locked.both : locked.image
    if (altRequired && !written.alt.trim()) return locked.alt
    return titled ? undefined : altRequired ? locked.alt : locked.title
  },
  nameOf: ({ title }) => title,
  noun: POPUP,
  order: ['title', 'body', 'image', 'alt', 'link', 'endsOn'],
  reasons: {
    alt: ['alt', text.alt.error],
    body: ['body', text.body.error],
    image: ImagePicker ? ['image', text.imageError] : ['body', text.body.error],
    title: ['title', text.heading.error],
  },
  request,
  sharedOf: ({ endsOn, startsOn }) => ({ endsOn: endsOn ?? '', startsOn }),
  sourceTitle: text.source,
  text,
  warning: ({ kind }, { showing }) =>
    !ImagePicker && kind === 'image' && showing === 'shown'
      ? text.unseen
      : undefined,
  writtenOf: ({ fields, title }) => ({ ...(fields as PopupFields), title }),
  wrongIn: (written, needed) => {
    const { alt, body, image, link, title } = written
    const untitled = needed && !title.trim() && { title: text.heading.error }
    if (kindOf(written) === 'text') {
      return {
        ...untitled,
        ...(needed && isEmpty(body) && { body: text.body.error }),
      }
    }
    return {
      ...untitled,
      ...(needed && !image && { image: text.imageError }),
      ...(needed &&
        altRequired &&
        image &&
        !alt.trim() && { alt: text.alt.error }),
      ...(link && !isAddress(link) && { link: text.link.error }),
    }
  },
})

/** Writes one popup in every language. Figma: CT-12 (10:32432). */
export function PopupEditor(props: {
  /** Null for a new popup. */
  id: string | null
  /** To begin with, if it is one of the others. */
  language: string | null
  listAddress: string
  onClose: () => void
}) {
  const locale = useLocale()
  const text = popupsText(locale)
  const { optional } = editorWords(locale, text.noun)
  const altRequired = useAltRequired()

  const fields = ({
    begun,
    errors,
    language,
    onReplaced,
    owner,
    replaced,
    saved,
    source,
    version,
    write,
    written,
  }: FieldsProps<Written>) => {
    const kind = kindOf(written)
    const { alt, body, image, link } = written
    // The image that a translation begins with is still there in the default language.
    const given =
      begun &&
      saved &&
      image === saved.image &&
      link === saved.link &&
      !alt.trim()
    // Whoever has written nothing on the other side loses nothing.
    const loses =
      kind === 'image'
        ? !isEmpty(body)
        : Boolean(ImagePicker && !given && (image ?? (alt.trim() || link)))
    const lost = kind === 'image' ? text.kind.losesText : text.kind.losesImage
    return (
      <VStack
        as="section"
        bg="$containerBackground"
        border="solid 1px $borderLight"
        borderRadius="12px"
        gap="20px"
        p={['16px', '24px']}
      >
        <TextField
          error={errors.title}
          id="popup-title"
          label={text.heading.label}
          maxLength={200}
          onChange={(event) => write({ title: event.target.value })}
          placeholder={text.heading.placeholder}
          value={written.title}
        />
        {ImagePicker && (
          <VStack gap="8px">
            <Text color="$title" typography="body600">
              {text.kind.label}
            </Text>
            <SegmentedControl
              label={text.kind.label}
              onChange={(next: PopupFields['kind']) => write({ kind: next })}
              options={(['text', 'image'] as const).map((value) => ({
                label: text.kind[value],
                value,
              }))}
              value={kind}
            />
          </VStack>
        )}
        {/* Always there, so that screen readers tell what comes into it. */}
        <Box aria-live="polite" selectors={{ '&:empty': { mb: '-20px' } }}>
          {loses && <Alert {...lost} tone="warning" />}
        </Box>
        {kind === 'text' ? (
          <VStack gap="8px" id="popup-body">
            <Text color="$title" id="popup-body-label" typography="body600">
              {text.body.label}
            </Text>
            <RichTextEditor
              key={version}
              describedBy="popup-body-error"
              invalid={Boolean(errors.body)}
              labelledBy="popup-body-label"
              onChange={(next) =>
                // In an application without images, this makes it a text again.
                write(
                  ImagePicker ? { body: next } : { body: next, kind: 'text' },
                )
              }
              placeholder={text.body.placeholder}
              suggestAlt={!language}
              value={body}
            />
            {errors.body && (
              <FieldError id="popup-body">{errors.body}</FieldError>
            )}
          </VStack>
        ) : (
          <>
            <ImageSlot
              key={language}
              error={errors.image}
              height="240px"
              help={
                language &&
                image &&
                source?.kind === 'image' &&
                image === source.image
                  ? text.image.helpIn(owner, language)
                  : undefined
              }
              id="popup-image"
              image={image}
              missing={text.image.missing}
              onChange={(...next) =>
                pickImage('image', next, { onReplaced, saved, write, written })
              }
              suggestAlt={!language}
              text={text}
            />
            <AltField
              error={errors.alt}
              hasImage={Boolean(image)}
              id="popup-alt"
              onChange={(next) => {
                onReplaced(false)
                write({ alt: next })
              }}
              replaced={replaced}
              text={text}
              value={alt}
            />
            <LinkFields
              error={errors.link}
              id="popup-link"
              onChange={write}
              optional={optional}
              placeholder={text.linkPlaceholder}
              text={text}
              value={written}
            />
          </>
        )}
      </VStack>
    )
  }

  return (
    <ShownEditor
      {...props}
      fields={fields}
      kind={popupKind(text, altRequired)}
      translate={(written) => ({
        ...written,
        alt: '',
        body: BLANK.body,
        title: '',
      })}
    />
  )
}
