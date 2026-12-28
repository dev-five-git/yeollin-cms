'use client'

import { Box, Flex, Text, VStack } from '@devup-ui/react'
import { TrashIcon } from '@phosphor-icons/react/dist/ssr/Trash'
import { Fragment } from 'react'

import { Badge } from '@/components/common/Badge'
import { IconButton } from '@/components/common/IconButton'
import { RadioButton } from '@/components/common/RadioButton'
import { Switch } from '@/components/common/Switch'
import { nativeName } from '@/lib/content-edit'
import { wholeCell } from '@/lib/press-row'

import type { LanguageDraft, SiteLanguage } from './language-draft'
import type { LanguagesText } from './languages-text'

const cell = {
  borderBottom: 'solid 1px $borderLight',
  px: '16px',
  py: '8px',
  textAlign: 'left',
} as const

interface LanguageRowsProps {
  /** What is finished in a language, such as 페이지 18 / 24, by kind of content. */
  completeOf: (code: string) => string[]
  draft: LanguageDraft
  onDefault: (code: string) => void
  onPublic: (language: SiteLanguage, shown: boolean) => void
  onRemove: (code: string) => void
  text: LanguagesText
}

/** The languages as a table, or as cards on mobile. Figma: SI-03 (10:18307). */
export function LanguageRows(props: LanguageRowsProps) {
  const { draft, text } = props
  // The second width is for screens with room for the design's.
  const heads = [
    { title: text.columns.name, widths: ['auto', 'auto'] },
    { title: text.columns.default, widths: ['104px', '140px'] },
    { title: text.columns.public, widths: ['136px', '160px'] },
    { title: text.columns.complete, widths: ['168px', '240px'] },
  ]
  return (
    <>
      <Box
        border="solid 1px $borderLight"
        borderRadius="12px"
        display={['none', 'block']}
        overflow="hidden"
      >
        <Box
          aria-label={text.languages}
          as="table"
          borderCollapse="collapse"
          selectors={{ '& tbody tr:last-child td': { borderBottom: 0 } }}
          tableLayout="fixed"
          w="100%"
        >
          <thead>
            <Box as="tr" bg="$gray100" h="48px">
              {heads.map(({ title, widths }) => (
                <Box
                  key={title}
                  {...cell}
                  as="th"
                  borderColor="$border"
                  color="$text"
                  scope="col"
                  styleVars={{ narrow: widths[0], wide: widths[1] }}
                  typography="body700"
                  w={['var(--narrow)', null, null, 'var(--wide)']}
                >
                  {title}
                </Box>
              ))}
              <Box
                {...cell}
                aria-label={text.removing.confirm}
                as="th"
                borderColor="$border"
                scope="col"
                w="72px"
              />
            </Box>
          </thead>
          <tbody>
            {draft.languages.map((language) => (
              <Box key={language.code} as="tr" h="57px">
                <Box {...cell} as="td">
                  <Flex alignItems="center" columnGap="8px" flexWrap="wrap">
                    <Text color="$title" typography="body600">
                      {nativeName(language.code)}
                    </Text>
                    <Text color="$caption" typography="caption">
                      {language.code}
                    </Text>
                    {language.code === draft.defaultLocale && (
                      <Badge tone="primary">{text.default}</Badge>
                    )}
                  </Flex>
                </Box>
                <Box {...cell} as="td" className={wholeCell}>
                  <Flex>
                    <DefaultRadio {...props} language={language} place="row" />
                  </Flex>
                </Box>
                <Box {...cell} as="td" className={wholeCell}>
                  <PublicSwitch {...props} language={language} />
                </Box>
                <Box {...cell} as="td">
                  <Text color="$text" typography="body">
                    <Complete {...props} language={language} />
                  </Text>
                </Box>
                <Box {...cell} as="td">
                  <RemoveButton {...props} language={language} />
                </Box>
              </Box>
            ))}
          </tbody>
        </Box>
      </Box>

      <VStack
        as="ul"
        display={['flex', 'none']}
        gap="8px"
        listStyle="none"
        m="0"
        p="0"
      >
        {draft.languages.map((language) => (
          <Flex
            key={language.code}
            as="li"
            border="solid 1px $borderLight"
            borderRadius="12px"
            gap="12px"
            p="16px"
          >
            <VStack flex="1" gap="6px" minW="0">
              <Flex alignItems="center" gap="6px">
                {language.code === draft.defaultLocale && (
                  <Badge tone="primary">{text.default}</Badge>
                )}
                <Text color="$title" typography="body600">
                  {nativeName(language.code)}
                </Text>
              </Flex>
              <Text color="$caption" typography="caption">
                {language.code}
              </Text>
              <Text color="$caption" typography="caption">
                <Complete {...props} language={language} />
              </Text>
              <Flex
                alignItems="center"
                columnGap="20px"
                flexWrap="wrap"
                rowGap="6px"
              >
                <Flex
                  py="10px"
                  // Fingers need more room than the 24px that show.
                  selectors={{ '& > label::before': { inset: '-10px -4px' } }}
                >
                  <DefaultRadio {...props} language={language} place="card" />
                </Flex>
                <PublicSwitch {...props} language={language} />
              </Flex>
            </VStack>
            <RemoveButton {...props} language={language} />
          </Flex>
        ))}
      </VStack>
    </>
  )
}

type OfOne = LanguageRowsProps & { language: SiteLanguage }

/** Breaks between the kinds of content, not between a name and its numbers. */
function Complete({ completeOf, language }: OfOne) {
  const kinds = completeOf(language.code)
  return kinds.map((kind, index) => (
    <Fragment key={kind}>
      <Box as="span" display="inline-block">
        {index < kinds.length - 1 ? `${kind},` : kind}
      </Box>{' '}
    </Fragment>
  ))
}

function DefaultRadio({
  draft,
  language: { code },
  onDefault,
  place,
  text,
}: OfOne & {
  /** Only one of the two lists shows, and each needs a group of its own. */
  place: 'card' | 'row'
}) {
  return (
    <RadioButton
      aria-label={text.defaultOf(nativeName(code))}
      checked={code === draft.defaultLocale}
      name={`default-language-${place}`}
      onChange={() => onDefault(code)}
      value={code}
    >
      {place === 'card' ? text.default : undefined}
    </RadioButton>
  )
}

function PublicSwitch({ draft, language, onPublic, text }: OfOne) {
  const isDefault = language.code === draft.defaultLocale
  const shown = language.public || isDefault
  return (
    <Switch
      checked={shown}
      disabled={isDefault}
      label={text.publicOf(nativeName(language.code))}
      onChange={(next) => onPublic(language, next)}
      words={{ off: text.private, on: text.public }}
    />
  )
}

function RemoveButton({ draft, language: { code }, onRemove, text }: OfOne) {
  const isDefault = code === draft.defaultLocale
  return (
    <IconButton
      aria-label={
        isDefault ? text.removeDefault : text.remove(nativeName(code))
      }
      disabled={isDefault}
      onClick={() => onRemove(code)}
      title={isDefault ? text.removeDefault : undefined}
    >
      <TrashIcon aria-hidden="true" size={20} />
    </IconButton>
  )
}
