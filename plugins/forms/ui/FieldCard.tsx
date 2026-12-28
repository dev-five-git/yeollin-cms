'use client'

import { Box, Flex, Text, VStack } from '@devup-ui/react'
import { DotsSixVerticalIcon } from '@phosphor-icons/react/dist/ssr/DotsSixVertical'
import { PencilSimpleIcon } from '@phosphor-icons/react/dist/ssr/PencilSimple'
import { PlusIcon } from '@phosphor-icons/react/dist/ssr/Plus'
import { TrashIcon } from '@phosphor-icons/react/dist/ssr/Trash'
import { WarningCircleIcon } from '@phosphor-icons/react/dist/ssr/WarningCircle'
import { XIcon } from '@phosphor-icons/react/dist/ssr/X'
import type { KeyboardEvent, PointerEvent } from 'react'
import { flushSync } from 'react-dom'

import { Badge } from '@/components/common/Badge'
import { Button } from '@/components/common/Button'
import { FieldError } from '@/components/common/Field'
import { IconButton } from '@/components/common/IconButton'
import { SelectField } from '@/components/common/SelectField'
import { Switch } from '@/components/common/Switch'
import { TextArea } from '@/components/common/TextArea'
import { TextField, TextInput } from '@/components/common/TextField'

import type { FieldKind, FormField } from './api'
import { asKind, MOST, NEW_KINDS, takesHint, takesOptions } from './form-draft'
import type { FormText } from './form-text'
import { KIND_ICONS } from './kinds'

interface FieldCardProps {
  /** What a new consent field asks people to agree to. */
  consent: string
  dragged: boolean
  errorOf: (id: string) => string | undefined
  field: FormField
  olderKind: boolean
  onChange: (field: FormField) => void
  /** Gets where on the screen the pointer is. */
  onGrab: (y: number) => void
  onRemove: () => void
  onStep: (by: -1 | 1) => void
  onToggle: () => void
  open: boolean
  text: FormText
  /** Something in the settings has to be corrected. */
  wrong: boolean
}

/** One field of a form, with its settings while it is open. Figma: 10:14402. */
export function FieldCard({
  consent,
  dragged,
  errorOf,
  field,
  olderKind,
  onChange,
  onGrab,
  onRemove,
  onStep,
  onToggle,
  open,
  text,
  wrong,
}: FieldCardProps) {
  const { id, kind, label, required } = field
  const name = label.trim() || text.unnamed
  const KindIcon = KIND_ICONS[kind]

  return (
    <VStack
      bg="$containerBackground"
      border="solid"
      borderColor={open ? '$primary' : wrong ? '$error' : '$borderLight'}
      borderRadius="12px"
      borderWidth={open ? '2px' : '1px'}
      boxShadow={dragged ? '0 4px 16px $shadow' : 'none'}
      gap="16px"
      pl="12px"
      pos="relative"
      pr="16px"
      py="12px"
      zIndex={dragged ? 1 : undefined}
    >
      <Flex alignItems="center" gap="12px">
        <Box
          // Fingers need more room than the 20px that show.
          _before={{ content: '""', inset: '-12px', pos: 'absolute' }}
          _focusVisible={{ boxShadow: '0 0 0 2px $primary', outline: 'none' }}
          aria-description={text.moveHelp}
          aria-label={text.moveOf(name)}
          as="button"
          bg="transparent"
          border="none"
          borderRadius="4px"
          color="$gray400"
          cursor={dragged ? 'grabbing' : 'grab'}
          display="flex"
          flexShrink={0}
          id={`${id}-handle`}
          onKeyDown={(event: KeyboardEvent<HTMLElement>) => {
            if (event.key !== 'ArrowUp' && event.key !== 'ArrowDown') return
            event.preventDefault()
            onStep(event.key === 'ArrowUp' ? -1 : 1)
          }}
          onPointerDown={(event: PointerEvent<HTMLElement>) => {
            if (event.button === 0) onGrab(event.clientY)
          }}
          p="0"
          pos="relative"
          // Dragging must not scroll the page.
          touchAction="none"
          type="button"
        >
          <DotsSixVerticalIcon aria-hidden="true" size={20} />
        </Box>
        <Flex
          alignItems="center"
          cursor="pointer"
          flex="1"
          gap="12px"
          minW="0"
          onClick={onToggle}
        >
          <Flex
            aria-hidden="true"
            bg="$gray100"
            borderRadius="8px"
            color="$caption"
            flexShrink={0}
            p="8px"
          >
            <KindIcon size={20} />
          </Flex>
          <VStack flex="1" minW="0">
            <Text
              color="$title"
              display="-webkit-box"
              overflow="hidden"
              overflowWrap="anywhere"
              typography="body600"
              WebkitBoxOrient="vertical"
              WebkitLineClamp="2"
              wordBreak="keep-all"
            >
              {name}
            </Text>
            {wrong && !open ? (
              // While it is open, the controls say what is wrong.
              <Flex alignItems="center" color="$error" gap="4px">
                <WarningCircleIcon aria-hidden="true" size={16} />
                <Text typography="caption600">{text.needsCheck}</Text>
              </Flex>
            ) : (
              <Text color="$caption" typography="caption">
                {text.kinds[kind]}
                {required && (
                  <Text as="span" display={['inline', 'none']}>
                    {` · ${text.required}`}
                  </Text>
                )}
              </Text>
            )}
          </VStack>
          {required && (
            <Box display={['none', 'block']} flexShrink={0}>
              <Badge>{text.required}</Badge>
            </Box>
          )}
        </Flex>
        <Flex flexShrink={0}>
          <IconButton
            aria-controls={open ? `${id}-settings` : undefined}
            aria-expanded={open}
            aria-label={text.edit(name)}
            onClick={onToggle}
          >
            <PencilSimpleIcon aria-hidden="true" size={20} />
          </IconButton>
          <IconButton aria-label={text.remove(name)} onClick={onRemove}>
            <TrashIcon aria-hidden="true" size={20} />
          </IconButton>
        </Flex>
      </Flex>
      {open && (
        <VStack gap="16px" id={`${id}-settings`} pl="44px" pr="4px" py="4px">
          <FieldSettings
            consent={consent}
            errorOf={errorOf}
            field={field}
            olderKind={olderKind}
            onChange={onChange}
            text={text}
          />
        </VStack>
      )}
    </VStack>
  )
}

function FieldSettings({
  consent,
  errorOf,
  field,
  olderKind,
  onChange,
  text,
}: Pick<
  FieldCardProps,
  'consent' | 'errorOf' | 'field' | 'olderKind' | 'onChange' | 'text'
>) {
  const { details, id, kind, label, maxFiles, placeholder, required } = field
  const change = (next: Partial<FormField>) => onChange({ ...field, ...next })
  const kinds: FieldKind[] = olderKind ? [...NEW_KINDS, 'checkbox'] : NEW_KINDS

  return (
    <>
      <Flex
        flexDirection={['column', 'row']}
        gap="16px"
        selectors={{ '& > div': { flex: ['0 0 auto', '1 1 0'], minW: '0' } }}
      >
        <Box>
          <TextField
            autoComplete="off"
            error={errorOf(`${id}-label`)}
            id={`${id}-label`}
            label={kind === 'consent' ? text.consentLabel : text.label}
            maxLength={MOST.label}
            onChange={(event) => change({ label: event.target.value })}
            placeholder={kind === 'consent' ? undefined : text.labelHint}
            value={label}
          />
        </Box>
        <Box>
          <SelectField
            id={`${id}-kind`}
            label={text.kind}
            onChange={(next) =>
              onChange(asKind(field, next as FieldKind, consent))
            }
            options={kinds.map((value) => ({
              label: text.kinds[value],
              value,
            }))}
            value={kind}
          />
        </Box>
      </Flex>
      {takesHint(kind) && (
        <TextField
          autoComplete="off"
          id={`${id}-placeholder`}
          label={text.hint}
          maxLength={MOST.placeholder}
          onChange={(event) => change({ placeholder: event.target.value })}
          optional={text.optional}
          value={placeholder ?? ''}
        />
      )}
      {takesOptions(kind) && (
        <Options
          errorOf={errorOf}
          field={field}
          onChange={(options) => change({ options })}
          text={text}
        />
      )}
      {kind === 'file' && (
        <SelectField
          id={`${id}-files`}
          label={text.files}
          note={text.filesNote}
          onChange={(count) => change({ maxFiles: Number(count) })}
          options={Array.from({ length: MOST.files }, (_, index) => ({
            label: text.fileCount(index + 1),
            value: String(index + 1),
          }))}
          value={String(maxFiles ?? 1)}
        />
      )}
      {kind === 'consent' && (
        <TextArea
          error={errorOf(`${id}-details`)}
          height="190px"
          help={text.detailsHelp}
          id={`${id}-details`}
          label={text.details}
          maxLength={MOST.details}
          onChange={(value) => change({ details: value })}
          value={details ?? ''}
        />
      )}
      {/* Figma: 10:14834, off 237:56996. */}
      <VStack gap="8px">
        <Text color="$title" typography="body600">
          {text.requiredTitle}
        </Text>
        <Flex>
          <Switch
            checked={required}
            label={text.requiredTitle}
            onChange={(next) => change({ required: next })}
            words={text.requiredWords}
          />
        </Flex>
      </VStack>
    </>
  )
}

function Options({
  errorOf,
  field: { id, options },
  onChange,
  text,
}: {
  errorOf: (id: string) => string | undefined
  field: FormField
  onChange: (options: string[]) => void
  text: FormText
}) {
  const inputId = (index: number) => `${id}-option-${index}`
  const put = (next: string[], focus: number) => {
    flushSync(() => onChange(next))
    document.getElementById(inputId(focus))?.focus()
  }

  return (
    <VStack
      aria-labelledby={`${id}-options`}
      as="fieldset"
      border="none"
      gap="8px"
      m="0"
      minW="0"
      p="0"
    >
      <Text color="$title" id={`${id}-options`} typography="body600">
        {text.options}
      </Text>
      {options.map((option, index) => {
        const error = errorOf(inputId(index))
        return (
          // Options have nothing but their text and their place.
          <VStack key={index} gap="8px">
            <Flex alignItems="center" gap="8px">
              <Box flex="1" minW="0">
                <TextInput
                  aria-describedby={
                    error ? `${inputId(index)}-error` : undefined
                  }
                  aria-label={text.optionOf(index + 1)}
                  autoComplete="off"
                  id={inputId(index)}
                  invalid={Boolean(error)}
                  maxLength={MOST.option}
                  onChange={(event) =>
                    onChange(options.with(index, event.target.value))
                  }
                  placeholder={text.option}
                  value={option}
                />
              </Box>
              <IconButton
                aria-label={text.removeOption(index + 1)}
                disabled={options.length === 1}
                onClick={() =>
                  put(options.toSpliced(index, 1), Math.max(0, index - 1))
                }
              >
                <XIcon aria-hidden="true" size={20} />
              </IconButton>
            </Flex>
            {error && <FieldError id={inputId(index)}>{error}</FieldError>}
          </VStack>
        )
      })}
      <Flex>
        <Button
          disabled={options.length >= MOST.options}
          icon={
            <Flex color="$caption">
              <PlusIcon aria-hidden="true" size={16} />
            </Flex>
          }
          onClick={() => put([...options, ''], options.length)}
          size="sm"
          variant="secondary"
        >
          {text.addOption}
        </Button>
      </Flex>
    </VStack>
  )
}
