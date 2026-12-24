'use client'

import { Flex, VStack } from '@devup-ui/react'
import { useState } from 'react'

import { Button } from '@/components/common/Button'
import { LabeledCheckbox } from '@/components/common/LabeledCheckbox'
import { Modal, ModalActions, useCloseModal } from '@/components/common/Modal'
import { TextField } from '@/components/common/TextField'

import type { EditorText } from './editor-text'

const MOST = { cols: 20, rows: 100 }

export interface TableSize {
  cols: number
  rows: number
  withHeaderRow: boolean
}

function CancelButton({ children }: { children: string }) {
  return (
    <Button onClick={useCloseModal()} variant="secondary">
      {children}
    </Button>
  )
}

/** Figma: 230:54276. */
export function TableDialog({
  onClose,
  onInsert,
  text,
}: {
  onClose: () => void
  onInsert: (size: TableSize) => void
  text: EditorText
}) {
  const [size, setSize] = useState({ cols: '3', rows: '3' })
  const [withHeaderRow, setHeaderRow] = useState(true)
  const [tried, setTried] = useState(false)
  const wrong = (name: 'cols' | 'rows') => {
    const count = Number(size[name])
    return Number.isInteger(count) && count >= 1 && count <= MOST[name]
      ? undefined
      : text.limits(MOST[name])
  }

  return (
    <Modal onClose={onClose} title={text.insertTable}>
      <form
        noValidate
        onSubmit={(event) => {
          event.preventDefault()
          event.stopPropagation()
          setTried(true)
          if (wrong('rows') || wrong('cols')) return
          onInsert({
            cols: Number(size.cols),
            rows: Number(size.rows),
            withHeaderRow,
          })
        }}
      >
        <VStack gap="24px">
          <VStack gap="16px">
            <Flex gap="12px">
              {(['rows', 'cols'] as const).map((name) => (
                <TextField
                  key={name}
                  error={tried ? wrong(name) : undefined}
                  id={`table-${name}`}
                  inputMode="numeric"
                  label={name === 'rows' ? text.row : text.column}
                  onChange={(event) =>
                    setSize({ ...size, [name]: event.target.value })
                  }
                  value={size[name]}
                />
              ))}
            </Flex>
            <Flex>
              <LabeledCheckbox checked={withHeaderRow} onChange={setHeaderRow}>
                {text.headerRow}
              </LabeledCheckbox>
            </Flex>
          </VStack>
          <ModalActions>
            <CancelButton>{text.cancel}</CancelButton>
            <Button type="submit">{text.insert}</Button>
          </ModalActions>
        </VStack>
      </form>
    </Modal>
  )
}
