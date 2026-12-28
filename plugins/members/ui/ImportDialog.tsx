'use client'

import { ProgressBar } from '@devup-ui/components'
import { Box, css, Flex, Input, Text, VStack } from '@devup-ui/react'
import { UploadSimpleIcon } from '@phosphor-icons/react/dist/ssr/UploadSimple'
import { useQuery } from '@tanstack/react-query'
import { type ReactNode, useEffect, useRef, useState } from 'react'

import { Alert, type AlertProps } from '@/components/common/Alert'
import { Badge } from '@/components/common/Badge'
import { Button } from '@/components/common/Button'
import {
  Modal,
  ModalActions,
  ModalBody,
  useCloseModal,
} from '@/components/common/Modal'
import { useLocale } from '@/lib/locale'
import { useCurrentUser } from '@/lib/session'
import { showToast } from '@/lib/toast'

import { importRulesQuery, type MemberImport } from './api'
import {
  readPeople,
  type Refusal,
  RefusedFile,
  saveTemplate,
} from './import-file'
import { type ImportText, importText } from './import-text'
import { ImportSteps } from './ImportSteps'
import { useImport } from './use-import'

const SHOWN_LINES = 5
/** A check that is over by then needs no progress bar. */
const PATIENCE = 1000

type Step =
  | 'checking'
  | 'failed'
  | 'file'
  | 'outdated'
  | 'registering'
  | 'result'
  | 'unsure'

/** Registers many members from an Excel file. Figma: MD-04 (292:153684 and 294:173972). */
export function ImportDialog({
  onClose,
  onRegistered,
}: {
  onClose: () => void
  /** Others may have joined, or someone may have to look for them. */
  onRegistered: () => void
}) {
  const locale = useLocale()
  const text = importText(locale)
  const isAdmin = useCurrentUser()?.role === 'admin'
  const rules = useQuery(importRulesQuery).data
  const {
    hasResetUrl = true,
    mostRows = 5000,
    usernames = 'chosen',
  } = rules ?? {}
  const work = useImport()
  const picker = useRef<HTMLInputElement>(null)
  const [step, setStep] = useState<Step>('file')
  const [name, setName] = useState('')
  const [notice, setNotice] = useState<AlertProps>()
  const [numbers, setNumbers] = useState<number[]>([])

  const refuse = (reason: 'sending' | Refusal) => {
    const { text: description, title } =
      reason === 'many' ? text.refused.many(mostRows) : text.refused[reason]
    setNotice({ description, title, tone: 'error' })
    setStep('file')
  }
  const start = () => {
    setNotice({
      description: text.over.text,
      title: text.over.title,
      tone: 'warning',
    })
    setStep('file')
  }
  /** Shows what a check has found. */
  const settle = async (check: Promise<boolean>) => {
    setNotice(undefined)
    setStep('checking')
    if (await check) setStep('result')
  }
  const read = async (file: File) => {
    work.forget()
    setName(file.name)
    try {
      const found = await readPeople(file, usernames, mostRows)
      setNumbers(found.numbers)
      await settle(work.start(found.people))
    } catch (cause) {
      if (cause instanceof RefusedFile) refuse(cause.reason)
      else if (work.isOver(cause)) start()
      else refuse('sending')
    }
  }
  const again = async () => {
    try {
      await settle(work.check())
    } catch (cause) {
      if (work.isOver(cause)) return start()
      setStep(step)
      showToast(text.failed.title, 'error')
    }
  }
  const register = async (known = false) => {
    setStep('registering')
    const [outcome, count] = await work.register(known)
    switch (outcome) {
      case 'failed':
        setStep('result')
        showToast(text.registerFailed, 'error')
        return
      case 'outdated':
        setStep('outdated')
        return
      case 'over':
        start()
        return
      case 'registered':
        onClose()
        showToast(text.registered(count))
        onRegistered()
        return
      case 'unknown':
        onClose()
        showToast(text.unknown, 'error')
        onRegistered()
        return
      case 'unsure':
        setStep('unsure')
        showToast(text.unsureNote, 'error')
    }
  }

  const failed = step === 'result' && work.state?.status === 'failed'
  const found = work.findings
  const pick = () => picker.current?.click()

  return (
    <Modal
      locked={step === 'registering'}
      onClose={() => {
        // Whether they are registered is not known, so the server keeps the answer.
        if (step !== 'unsure') work.forget()
        onClose()
      }}
      // Closing it throws the list and what the check has found away.
      stays={step !== 'file'}
      table
      title={text.title}
    >
      <Input
        ref={picker}
        accept=".xlsx"
        aria-label={text.file.choose}
        display="none"
        onChange={({ currentTarget }) => {
          const [file] = currentTarget.files ?? []
          // The same file can be chosen again once it is corrected.
          currentTarget.value = ''
          if (file) void read(file)
        }}
        type="file"
      />
      {step === 'file' ? (
        <>
          <ModalBody>
            <ImportSteps names={text.steps} now={0} />
            <Task
              help={text.template.help[usernames]}
              title={text.template.title}
            >
              <Button
                disabled={!rules}
                onClick={() => void saveTemplate(usernames, locale, mostRows)}
                variant="secondary"
              >
                {text.template.get}
              </Button>
            </Task>
            <Task help={text.file.help(mostRows)} title={text.file.title}>
              <Button
                disabled={!rules || !hasResetUrl}
                onClick={pick}
                variant="secondary"
              >
                {text.file.choose}
              </Button>
            </Task>
            {!hasResetUrl && (
              <Alert
                description={text.noPage.text(isAdmin)}
                title={text.noPage.title}
                tone="warning"
              />
            )}
            {notice && <Alert {...notice} />}
            <Alert
              description={text.note.text}
              title={text.note.title}
              tone="info"
            />
          </ModalBody>
          <ModalActions>
            <Cancel>{text.cancel}</Cancel>
          </ModalActions>
        </>
      ) : step === 'checking' ? (
        <Checking name={name} state={work.state} text={text} />
      ) : (
        <>
          <ModalBody>
            <ImportSteps names={text.steps} now={2} />
            <Result
              found={failed ? undefined : found}
              name={name}
              notice={
                failed
                  ? {
                      description: text.failed.text,
                      title: text.failed.title,
                      tone: 'error',
                    }
                  : step === 'outdated'
                    ? {
                        description: text.outdated.text,
                        title: text.outdated.title,
                        tone: 'warning',
                      }
                    : undefined
              }
              numbers={numbers}
              text={text}
            />
          </ModalBody>
          <ModalActions>
            {step !== 'unsure' && (
              <Button
                disabled={step === 'registering'}
                icon={
                  <Flex
                    color={step === 'registering' ? '$gray400' : '$caption'}
                    display={['none', 'flex']}
                  >
                    <UploadSimpleIcon aria-hidden="true" size={20} />
                  </Flex>
                }
                onClick={pick}
                variant="secondary"
              >
                {text.upload}
              </Button>
            )}
            {failed || step === 'outdated' ? (
              <Button onClick={() => void again()}>{text.check}</Button>
            ) : step === 'unsure' ? (
              <Button onClick={() => void register(true)}>{text.unsure}</Button>
            ) : (
              <Button
                aria-busy={step === 'registering'}
                disabled={step === 'registering' || !found?.people}
                onClick={() => void register()}
              >
                {step === 'registering'
                  ? text.registering
                  : text.register(
                      found?.people ?? 0,
                      Boolean(found?.problems.length),
                    )}
              </Button>
            )}
          </ModalActions>
        </>
      )}
    </Modal>
  )
}

function Cancel({ children }: { children: string }) {
  return (
    <Button onClick={useCloseModal()} variant="secondary">
      {children}
    </Button>
  )
}

/** Something to do, with its button. */
function Task({
  children,
  help,
  title,
}: {
  children: ReactNode
  help: string
  title: string
}) {
  return (
    <Flex
      alignItems="flex-start"
      bg="$gray100"
      borderRadius="8px"
      gap="12px"
      px="16px"
      py="12px"
    >
      <VStack flex="1" gap="2px" minW="0">
        <Text color="$title" typography="body600">
          {title}
        </Text>
        <Text color="$caption" typography="caption" wordBreak="keep-all">
          {help}
        </Text>
      </VStack>
      {children}
    </Flex>
  )
}

function FileName({ children, name }: { children?: ReactNode; name: string }) {
  return (
    <Flex
      alignItems="center"
      bg="$gray100"
      borderRadius="8px"
      flexWrap="wrap"
      gap={['6px', '16px']}
      px="16px"
      py="12px"
    >
      <Text
        color="$title"
        flex="1"
        minW="120px"
        overflowWrap="anywhere"
        typography="body600"
      >
        {name}
      </Text>
      {children}
    </Flex>
  )
}

/** Figma: 294:174355. */
function Checking({
  name,
  state,
  text,
}: {
  name: string
  state?: MemberImport
  text: ImportText
}) {
  const [slow, setSlow] = useState(false)
  useEffect(() => {
    const timer = setTimeout(() => setSlow(true), PATIENCE)
    return () => clearTimeout(timer)
  }, [])
  const { checked = 0, total = 0 } = state ?? {}
  const words = text.checking.progress(checked, total)
  return (
    <>
      <ModalBody>
        <ImportSteps names={text.steps} now={2} />
        <FileName name={name} />
        {slow && total > 0 && (
          <>
            <VStack gap="8px">
              <ProgressBar
                aria-label={text.steps[2]}
                aria-valuetext={words}
                classNames={{ track: css({ borderRadius: '4px', h: '8px' }) }}
                colors={{ track: 'var(--gray200)' }}
                max={total}
                status="progress"
                value={checked}
              />
              <Text color="$caption" typography="caption">
                {words}
              </Text>
            </VStack>
            <Text color="$caption" typography="caption" wordBreak="keep-all">
              {text.checking.note}
            </Text>
          </>
        )}
      </ModalBody>
      <ModalActions>
        <Cancel>{text.cancel}</Cancel>
      </ModalActions>
    </>
  )
}

/** Figma: 292:154139, 294:173972, and 294:176163. */
function Result({
  found,
  name,
  notice,
  numbers,
  text,
}: {
  /** Nothing if the server could not check the file. */
  found?: MemberImport
  name: string
  /** Why nobody is registered. */
  notice?: AlertProps
  /** Lines whose username is a number. */
  numbers: number[]
  text: ImportText
}) {
  const linesOf = (all: number[]) =>
    all.length > SHOWN_LINES
      ? text.lines(all.slice(0, 1), all.length - 1)
      : text.lines(all, 0)
  const { people = 0, problems = [], returning = [] } = found ?? {}
  const wrong = new Set(problems.map(({ line }) => line)).size
  return (
    <>
      <VStack aria-live="polite" gap="16px">
        <FileName name={name}>
          {found && <Badge tone="success">{text.good(people)}</Badge>}
          {wrong > 0 && <Badge tone="error">{text.errors(wrong)}</Badge>}
        </FileName>
        {notice && <Alert {...notice} />}
        {!notice && returning.length > 0 && (
          <Alert
            description={text.returning.text}
            title={text.returning.title(returning.length, linesOf(returning))}
            tone="warning"
          />
        )}
        {!notice && numbers.length > 0 && (
          <Alert
            description={text.numbers.text}
            title={text.numbers.title(numbers.length, linesOf(numbers))}
            tone="warning"
          />
        )}
      </VStack>
      {problems.length > 0 && (
        <Box
          border="solid 1px $borderLight"
          borderRadius="12px"
          flexShrink={0}
          maxH={['none', '340px']}
          overflowY="auto"
        >
          <Box
            aria-label={text.steps[2]}
            as="table"
            borderCollapse="separate"
            borderSpacing="0"
            selectors={{ '& tbody tr:last-child td': { borderBottom: 0 } }}
            tableLayout="fixed"
            w="100%"
          >
            <thead>
              <Box as="tr" h="48px">
                <Head width={['64px', '72px']}>{text.columns.line}</Head>
                <Head width={['84px', '120px']}>{text.columns.field}</Head>
                <Head>{text.columns.reason}</Head>
              </Box>
            </thead>
            <tbody>
              {problems.map((problem) => (
                <Box
                  key={`${problem.line}-${problem.field}`}
                  as="tr"
                  color="$text"
                  h="48px"
                  typography="body"
                >
                  <Cell>{problem.line}</Cell>
                  <Cell>{text.fields[problem.field]}</Cell>
                  <Cell>{text.problem(problem)}</Cell>
                </Box>
              ))}
            </tbody>
          </Box>
        </Box>
      )}
    </>
  )
}

function Head({
  children,
  width = ['auto', 'auto'],
}: {
  children: string
  width?: [string, string]
}) {
  return (
    <Box
      as="th"
      bg="$gray100"
      borderBottom="solid 1px $border"
      color="$text"
      pos="sticky"
      px="16px"
      py="0"
      scope="col"
      styleVars={{ narrow: width[0], wide: width[1] }}
      textAlign="left"
      top="0"
      typography="body700"
      w={['var(--narrow)', 'var(--wide)']}
      whiteSpace="nowrap"
    >
      {children}
    </Box>
  )
}

function Cell({ children }: { children: ReactNode }) {
  return (
    <Box
      as="td"
      borderBottom="solid 1px $borderLight"
      px="16px"
      py="8px"
      wordBreak="keep-all"
    >
      {children}
    </Box>
  )
}
