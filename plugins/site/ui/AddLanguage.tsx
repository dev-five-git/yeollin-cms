'use client'

import { Box, Button as Plain, Flex, Text, VStack } from '@devup-ui/react'
import { CaretDownIcon } from '@phosphor-icons/react/dist/ssr/CaretDown'
import { type KeyboardEvent, useRef, useState } from 'react'

import { Button } from '@/components/common/Button'
import { ControlBox, describedBy, Field } from '@/components/common/Field'
import {
  Modal,
  ModalActions,
  useCloseModal,
  useFirstFocus,
} from '@/components/common/Modal'
import { nativeName } from '@/lib/content-edit'
import { useLocale } from '@/lib/locale'

import { findLanguages, optionOf } from './language-draft'
import type { LanguagesText } from './languages-text'

const ID = 'new-language'

/**
 * What the parts are to a screen reader. No element of HTML is a list that opens
 * below a text field and can be styled.
 */
const ROLES = {
  field: { 'aria-autocomplete': 'list', role: 'combobox' },
  list: { role: 'listbox' },
  option: { role: 'option' },
} as const

/** Picks one more language. Figma: SI-03 (23:54547). */
export function AddLanguage(props: AddLanguageProps) {
  return (
    <Modal onClose={props.onClose} title={props.text.add}>
      <LanguageForm {...props} />
    </Modal>
  )
}

interface AddLanguageProps {
  onAdd: (code: string) => void
  onClose: () => void
  /** Codes that the site has already. */
  taken: string[]
  text: LanguagesText
}

function LanguageForm({ onAdd, taken, text }: AddLanguageProps) {
  const locale = useLocale()
  const close = useCloseModal()
  useFirstFocus(ID)
  const [chosen, setChosen] = useState<string>()
  // What someone types, until a language is chosen.
  const [words, setWords] = useState('')
  const [open, setOpen] = useState(false)
  const [refused, setRefused] = useState(false)
  const input = useRef<HTMLInputElement>(null)
  const list = useRef<HTMLUListElement>(null)

  const found = findLanguages(words, taken, locale)
  const field = {
    error: refused ? text.adding.missing : undefined,
    help: text.adding.help,
    id: ID,
    label: text.adding.label,
  }

  const choose = (code: string) => {
    setChosen(code)
    setWords('')
    setRefused(false)
    input.current?.focus()
    setOpen(false)
  }
  const add = () => {
    if (!chosen) {
      setRefused(true)
      input.current?.focus()
      return
    }
    onAdd(chosen)
    close()
  }

  const onKeyDown = (event: KeyboardEvent) => {
    if (event.nativeEvent.isComposing) return
    const typing = event.target === input.current
    if (event.key === 'Escape' && open) {
      // Closes the list first, and the dialog the next time.
      event.preventDefault()
      event.stopPropagation()
      input.current?.focus()
      setOpen(false)
    } else if (event.key === 'Enter' && typing) {
      event.preventDefault()
      if (open && found.length > 0) choose(found[0].code)
      else add()
    } else if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
      event.preventDefault()
      setOpen(true)
      const buttons = [...(list.current?.querySelectorAll('button') ?? [])]
      const at = buttons.findIndex((button) => button === event.target)
      const next = event.key === 'ArrowDown' ? at + 1 : at - 1
      ;(next < 0 ? input.current : buttons[next])?.focus()
    }
  }

  return (
    <>
      <VStack gap="16px">
        <VStack
          gap="4px"
          onBlur={({ currentTarget, relatedTarget }: React.FocusEvent) => {
            if (!currentTarget.contains(relatedTarget)) setOpen(false)
          }}
          onKeyDown={onKeyDown}
        >
          <Field {...field}>
            <ControlBox invalid={refused}>
              <Box
                {...ROLES.field}
                ref={input}
                aria-controls={`${ID}-list`}
                aria-describedby={describedBy(field)}
                aria-expanded={open}
                aria-invalid={refused || undefined}
                as="input"
                autoComplete="off"
                bg="transparent"
                border="none"
                color="$text"
                flex="1"
                h="100%"
                id={ID}
                minW="0"
                // Reaches under the arrow, so the whole box opens the list.
                mr="-28px"
                onChange={(event: React.ChangeEvent<HTMLInputElement>) => {
                  setChosen(undefined)
                  setWords(event.target.value)
                  setOpen(true)
                }}
                onClick={() => setOpen(true)}
                outline="none"
                pr="28px"
                spellCheck={false}
                typography="body"
                value={
                  chosen
                    ? optionOf({ code: chosen, name: nativeName(chosen) })
                    : words
                }
              />
              <Flex color="$caption" flexShrink={0} pointerEvents="none">
                <CaretDownIcon aria-hidden="true" size={20} />
              </Flex>
            </ControlBox>
          </Field>
          <Box
            {...ROLES.list}
            ref={list}
            aria-label={text.adding.label}
            as="ul"
            bg="$containerBackground"
            border="solid 1px $border"
            borderRadius="8px"
            display={open ? 'block' : 'none'}
            id={`${ID}-list`}
            listStyle="none"
            m="0"
            maxH="232px"
            overflowY="auto"
            p="4px"
          >
            {found.map((language) => (
              <li key={language.code} role="presentation">
                <Plain
                  {...ROLES.option}
                  _focusVisible={{ bg: '$gray100', outline: 'none' }}
                  _hover={{ bg: '$gray100' }}
                  alignItems="center"
                  aria-selected={language.code === chosen}
                  bg="transparent"
                  border="none"
                  borderRadius="6px"
                  cursor="pointer"
                  display="flex"
                  gap="8px"
                  minH={['44px', '36px']}
                  onClick={() => choose(language.code)}
                  px="12px"
                  py="0"
                  type="button"
                  w="100%"
                >
                  <Text color="$text" typography="body">
                    {optionOf(language)}
                  </Text>
                  {language.translated !== language.name && (
                    <Text color="$caption" typography="caption">
                      {language.translated}
                    </Text>
                  )}
                </Plain>
              </li>
            ))}
            {found.length === 0 && (
              <Box
                as="li"
                color="$caption"
                p="12px"
                role="presentation"
                typography="body"
              >
                {text.adding.none}
              </Box>
            )}
          </Box>
          <Box
            aria-live="polite"
            boxSize="1px"
            clipPath="inset(50%)"
            overflow="hidden"
            pos="absolute"
          >
            {open &&
              (found.length > 0
                ? text.adding.found(found.length)
                : text.adding.none)}
          </Box>
        </VStack>
        <Text color="$caption" typography="caption" wordBreak="keep-all">
          {text.adding.note}
        </Text>
      </VStack>
      <ModalActions>
        <Button onClick={close} variant="secondary">
          {text.cancel}
        </Button>
        <Button onClick={add}>{text.addConfirm}</Button>
      </ModalActions>
    </>
  )
}
