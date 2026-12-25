import { Box, Text } from '@devup-ui/react'

import { FieldError } from '@/components/common/Field'
import { FormRow, rowHelp } from '@/components/common/FormRow'
import { TextArea } from '@/components/common/TextArea'
import { TextInput } from '@/components/common/TextField'

/** A text in the table of a card. Figma: SI-01 (10:36363). */
export function InfoField({
  count,
  error,
  help,
  id,
  label,
  most,
  onChange,
  onEnter,
  placeholder,
  several = false,
  value,
}: {
  /** Said below it, such as how long it is. */
  count?: { over: boolean; text: string }
  error?: string
  help?: string
  id: string
  label: string
  /** Letters that it can have. */
  most: number
  onChange: (value: string) => void
  onEnter: () => void
  placeholder?: string
  /** Can have several lines. */
  several?: boolean
  value: string
}) {
  const describedBy =
    [help && rowHelp(id), count && `${id}-count`, error && `${id}-error`]
      .filter(Boolean)
      .join(' ') || undefined
  return (
    <FormRow help={help} id={id} label={label} roomy top={several}>
      <Box maxW="480px">
        {several ? (
          <TextArea
            describedBy={describedBy}
            hideLabel
            id={id}
            label={label}
            maxLength={most}
            onChange={onChange}
            placeholder={placeholder}
            value={value}
          />
        ) : (
          <TextInput
            aria-describedby={describedBy}
            autoComplete="off"
            id={id}
            invalid={Boolean(error)}
            maxLength={most}
            onChange={({ currentTarget }) => onChange(currentTarget.value)}
            onKeyDown={({ key, nativeEvent }) => {
              if (key === 'Enter' && !nativeEvent.isComposing) onEnter()
            }}
            placeholder={placeholder}
            value={value}
          />
        )}
      </Box>
      {error && <FieldError id={id}>{error}</FieldError>}
      {count && (
        <Text
          color={count.over ? '$warning' : '$caption'}
          id={`${id}-count`}
          typography="caption"
          wordBreak="keep-all"
        >
          {count.text}
        </Text>
      )}
    </FormRow>
  )
}
