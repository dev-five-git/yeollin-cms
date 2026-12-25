'use client'

import { Flex, VStack } from '@devup-ui/react'
import { useQuery } from '@tanstack/react-query'

import { SelectField } from '@/components/common/SelectField'
import { TextField } from '@/components/common/TextField'
import { SideCard } from '@/components/content/SideCard'
import type { FieldsProps, SharedProps } from '@/components/entry/EntryEditor'
import { AltField } from '@/components/shown/AltField'
import { ImageSlot } from '@/components/shown/ImageSlot'
import { LinkFields } from '@/components/shown/LinkFields'
import { pickImage } from '@/components/shown/pick-image'
import { type Days, isAddress } from '@/components/shown/shown'
import { ShownEditor, type ShownKind } from '@/components/shown/ShownEditor'
import { useAltRequired } from '@/lib/images'
import { useLocale } from '@/lib/locale'

import {
  type Banner,
  type BannerFields,
  type Position,
  positionsQuery,
  request,
} from './api'
import { BANNER, type BannersText, bannersText } from './banners-text'

/** What every language of a banner shares. */
interface Shared extends Days {
  name: string
  positionId: string
}

const BLANK: BannerFields = {
  alt: '',
  image: null,
  link: '',
  mobileImage: null,
  newWindow: false,
}
const hasImage = ({ image, mobileImage }: BannerFields) =>
  Boolean(image ?? mobileImage)

const kindOf = (
  text: BannersText,
  positions: Position[],
  position: string | null,
  altRequired: boolean,
): ShownKind<Banner, BannerFields, Shared> => ({
  begin: {
    name: '',
    positionId:
      (positions.find(({ slug }) => slug === position) ?? positions[0])?.id ??
      '',
  },
  blank: BLANK,
  bodyOf: (fields) => ({ fields }),
  clears: (next) => ('mobileImage' in next ? ['image'] : []),
  differences: (mine, latest) => {
    const mark = (on: boolean) => (on ? '✓' : '')
    const nameOf = ({ positionId }: Shared) =>
      positions.find(({ id }) => id === positionId)?.name ?? ''
    return [
      ...(['image', 'mobileImage'] as const).map((name) => ({
        image: true,
        label: name === 'image' ? text.images.wide : text.images.mobile,
        latest: latest.written[name] ?? '',
        mine: mine.written[name] ?? '',
        part: 'content',
      })),
      ...(['alt', 'link'] as const).map((name) => ({
        label: text[name].label,
        latest: latest.written[name],
        mine: mine.written[name],
        part: 'content',
      })),
      {
        label: text.link.newWindow,
        latest: mark(latest.written.newWindow),
        mine: mark(mine.written.newWindow),
        part: 'content',
      },
      {
        label: text.name.label,
        latest: latest.shared.name,
        mine: mine.shared.name,
        part: 'content',
      },
      {
        label: text.position,
        latest: nameOf(latest.shared),
        mine: nameOf(mine.shared),
        part: 'options',
      },
    ]
  },
  id: 'banner',
  locked: (fields) => {
    if (!hasImage(fields)) {
      return altRequired ? text.locked.both : text.locked.image
    }
    return altRequired && !fields.alt.trim() ? text.locked.alt : undefined
  },
  nameOf: ({ name }) => name,
  noun: BANNER,
  order: ['image', 'alt', 'link', 'endsOn', 'name'],
  reasons: {
    alt: ['alt', text.alt.error],
    image: ['image', text.images.error],
    title: ['name', text.name.error],
  },
  request,
  sharedOf: ({ endsOn, name, positionId, startsOn }) => ({
    endsOn: endsOn ?? '',
    name,
    positionId,
    startsOn,
  }),
  sourceTitle: text.source,
  text,
  writtenOf: ({ fields }) => fields as BannerFields,
  wrongIn: (fields, needed) => ({
    ...(needed && !hasImage(fields) && { image: text.images.error }),
    ...(needed &&
      altRequired &&
      hasImage(fields) &&
      !fields.alt.trim() && { alt: text.alt.error }),
    ...(fields.link && !isAddress(fields.link) && { link: text.link.error }),
  }),
  wrongShared: ({ name }): Record<string, string> =>
    name.trim() ? {} : { name: text.name.error },
})

/** Writes one banner in every language. Figma: CT-10 (10:31273). */
export function BannerEditor({
  position,
  ...props
}: {
  /** Null for a new banner. */
  id: string | null
  /** To begin with, if it is one of the others. */
  language: string | null
  listAddress: string
  onClose: () => void
  /** Slug of the position that a new banner begins with. */
  position: string | null
}) {
  const text = bannersText(useLocale())
  const altRequired = useAltRequired()
  const { data: positions = [] } = useQuery(positionsQuery)

  const fields = ({
    errors,
    language,
    onReplaced,
    owner,
    replaced,
    saved,
    source,
    write,
    written,
  }: FieldsProps<BannerFields>) => (
    <>
      <SideCard
        help={
          !language
            ? text.images.help
            : (['image', 'mobileImage'] as const).some(
                  (name) => written[name] && written[name] === source?.[name],
                )
              ? text.images.helpIn(owner, language)
              : undefined
        }
        title={text.images.title}
      >
        <VStack gap="20px">
          <Flex flexDirection={['column', 'row']} gap="16px">
            {(['image', 'mobileImage'] as const).map((name) => (
              <ImageSlot
                key={`${language}-${name}`}
                error={name === 'image' ? errors.image : undefined}
                height="140px"
                id={`banner-${name}`}
                image={written[name]}
                label={name === 'image' ? text.images.wide : text.images.mobile}
                missing={
                  !hasImage(written)
                    ? text.image.missing
                    : name === 'image'
                      ? text.images.wideMissing
                      : text.images.mobileMissing
                }
                onChange={(...image) =>
                  pickImage(name, image, { onReplaced, saved, write, written })
                }
                suggestAlt={!language}
                text={text}
              />
            ))}
          </Flex>
          <AltField
            error={errors.alt}
            hasImage={hasImage(written)}
            help={language ? text.alt.helpIn(language) : text.alt.help}
            id="banner-alt"
            onChange={(alt) => {
              onReplaced(false)
              write({ alt })
            }}
            replaced={replaced}
            text={text}
            value={written.alt}
          />
        </VStack>
      </SideCard>
      <SideCard title={text.linkCard.title}>
        <LinkFields
          error={errors.link}
          id="banner-link"
          onChange={write}
          placeholder={text.linkCard.placeholder}
          text={text}
          value={written}
        />
      </SideCard>
    </>
  )
  const place = ({ onChange, values }: SharedProps<Shared>) => (
    <SelectField
      disabled={!onChange}
      id="banner-positionId"
      label={text.position}
      onChange={(positionId) => onChange?.({ positionId })}
      options={positions.map(({ id, name }) => ({ label: name, value: id }))}
      value={values.positionId}
    />
  )
  const name = ({ errors, onChange, values }: SharedProps<Shared>) => (
    <TextField
      disabled={!onChange}
      error={errors.name}
      help={text.name.help}
      id="banner-name"
      label={text.name.label}
      maxLength={200}
      onChange={(event) => onChange?.({ name: event.target.value })}
      placeholder={text.name.placeholder}
      value={values.name}
    />
  )

  return (
    <ShownEditor
      {...props}
      afterDays={name}
      beforeDays={place}
      fields={fields}
      kind={kindOf(text, positions, position, altRequired)}
      translate={(written) => ({ ...written, alt: '' })}
    />
  )
}
