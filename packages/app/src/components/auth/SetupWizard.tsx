'use client'

import { Center, Flex, Text, VStack } from '@devup-ui/react'
import { CheckCircleIcon } from '@phosphor-icons/react/dist/ssr/CheckCircle'
import { ShieldCheckIcon } from '@phosphor-icons/react/dist/ssr/ShieldCheck'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { useRouter } from 'next/navigation'
import { type FormEvent, useEffect, useRef, useState } from 'react'

import { Alert } from '@/components/common/Alert'
import { Button } from '@/components/common/Button'
import { PasswordField } from '@/components/common/PasswordField'
import { SelectField } from '@/components/common/SelectField'
import { TextField } from '@/components/common/TextField'
import { useEarlyForm } from '@/lib/early-form'
import { isEmail } from '@/lib/email'
import { LOCALES, useLocale } from '@/lib/locale'
import { passwordProblem } from '@/lib/password-rule'
import { secretForm } from '@/lib/secret-form'
import { storeTokens } from '@/lib/session'
import {
  checkSetupKey,
  createFirstAdmin,
  saveSite,
  setupQuery,
  timeZoneOptions,
} from '@/lib/setup'
import { siteQuery } from '@/lib/site'

import { AuthCard } from './AuthCard'
import { setupText } from './setup-text'
import { StepIndicator } from './StepIndicator'

type Errors = Partial<Record<string, string>>

const EMPTY = {
  confirm: '',
  email: '',
  key: '',
  language: 'ko',
  name: '',
  password: '',
  site: '',
  username: '',
  zone: 'Asia/Seoul',
}

/** Figma: CM-00 (95:41736). Nothing is created before the last step. */
export function SetupWizard() {
  const locale = useLocale()
  const text = setupText(locale)
  const router = useRouter()
  const queryClient = useQueryClient()
  const required = useQuery(setupQuery).data
  const [step, setStep] = useState(0)
  const [values, setValues] = useState(EMPTY)
  const [errors, setErrors] = useState<Errors>({})
  const [notice, setNotice] = useState('')
  const [pending, setPending] = useState(false)
  // Set once the account exists, so a retry only repeats the site details.
  const [token, setToken] = useState('')

  useEffect(() => {
    if (required === false && step === 0) router.replace('/signin')
  }, [required, router, step])

  const field = (name: keyof typeof EMPTY) => ({
    error: errors[name],
    id: `setup-${name}`,
    name,
    onChange: (event: { target: { value: string } }) =>
      change(name, event.target.value),
    value: values[name],
  })
  const change = (name: keyof typeof EMPTY, value: string) => {
    setValues((current) => ({ ...current, [name]: value }))
    setErrors((current) => ({ ...current, [name]: undefined }))
  }
  const form = useEarlyForm((name, value) => {
    if (name in EMPTY) change(name as keyof typeof EMPTY, value)
  })
  const refuse = (found: Errors) => {
    setErrors(found)
    const first = Object.keys(found)[0]
    // The field is already on screen; only its error text is new.
    if (first) document.getElementById(`setup-${first}`)?.focus()
  }
  const move = (next: number) => {
    setErrors({})
    setNotice('')
    setStep(next)
  }

  const submitKey = async () => {
    if (!values.key.trim()) return refuse({ key: text.errors.keyRequired })
    const check = await checkSetupKey(values.key)
    if (check.status === 'accepted') return move(1)
    if (check.status === 'refused')
      return refuse({ key: text.errors.key(check.remaining) })
    setNotice(text.errors[check.status])
  }

  const submitAdmin = () => {
    const found: Errors = {}
    if (!/^[a-z0-9]{4,32}$/.test(values.username))
      found.username = text.errors.username
    if (!values.name.trim()) found.name = text.errors.name
    if (!isEmail(values.email)) found.email = text.errors.email
    const problem = passwordProblem(values.password, values)
    if (problem) found.password = text.errors.password[problem]
    else if (values.password !== values.confirm)
      found.confirm = text.errors.confirm
    if (Object.keys(found).length) return refuse(found)
    move(2)
  }

  const submitSite = async () => {
    if (!values.site.trim()) return refuse({ site: text.errors.siteName })

    let access = token
    if (!access) {
      const created = await createFirstAdmin(values.key, {
        email: values.email.trim(),
        name: values.name.trim(),
        password: values.password,
        username: values.username,
      })
      if (created === 'refused') {
        move(0)
        setNotice(text.errors.keyChanged)
        return
      }
      if (typeof created === 'string') return setNotice(text.errors[created])
      storeTokens(created)
      access = created.access_token
      setToken(access)
    }

    const site = {
      defaultLocale: values.language,
      name: values.site.trim(),
      timeZone: values.zone,
    }
    if (!(await saveSite(site, access))) return setNotice(text.errors.site)
    queryClient.setQueryData(siteQuery.queryKey, site)
    move(3)
  }

  const submit = async (event: FormEvent) => {
    event.preventDefault()
    if (pending) return
    setNotice('')
    setPending(true)
    try {
      await [submitKey, submitAdmin, submitSite][step]?.()
    } finally {
      setPending(false)
    }
  }

  const zones = timeZoneOptions(locale)
  const count = Object.values(errors).filter(Boolean).length
  const summary = count > 1 ? text.errors.summary(count) : ''

  return (
    <AuthCard centered dense locale={locale} width="520px">
      <StepIndicator current={step} label={text.progress} steps={text.steps} />
      {step === 3 ? (
        <Done
          onLeave={(path) => window.location.assign(path)}
          rows={[
            [text.account, `${values.username} · ${values.name.trim()}`],
            [text.site.name, values.site.trim()],
            [
              text.done.language,
              `${LOCALES.find((item) => item.id === values.language)?.name} · ${zones.find((zone) => zone.value === values.zone)?.label}`,
            ],
          ]}
          text={text}
          username={values.username}
        />
      ) : (
        <VStack
          {...secretForm}
          ref={form}
          as="form"
          gap="24px"
          noValidate
          onSubmit={submit}
        >
          <Heading
            key={`title-${step}`}
            announce={step > 0}
            description={[text.key, text.admin, text.site][step].description}
            title={[text.key, text.admin, text.site][step].title}
          />
          {summary && <Alert title={summary} tone="error" />}
          <VStack key={`fields-${step}`} gap="16px">
            {step === 0 && (
              <TextField
                {...field('key')}
                autoCapitalize="characters"
                autoComplete="off"
                help={text.key.help}
                label={text.key.label}
                placeholder={text.key.placeholder}
                spellCheck={false}
              />
            )}
            {step === 1 && (
              <>
                <TextField
                  {...field('username')}
                  autoCapitalize="none"
                  autoComplete="username"
                  help={text.admin.usernameHelp}
                  label={text.admin.username}
                  spellCheck={false}
                />
                <TextField
                  {...field('name')}
                  autoComplete="name"
                  label={text.admin.name}
                  maxLength={50}
                />
                <TextField
                  {...field('email')}
                  autoComplete="email"
                  inputMode="email"
                  label={text.admin.email}
                  type="email"
                />
                <PasswordField
                  {...field('password')}
                  autoComplete="new-password"
                  help={text.admin.passwordHelp}
                  label={text.admin.password}
                />
                <PasswordField
                  {...field('confirm')}
                  autoComplete="new-password"
                  label={text.admin.confirm}
                />
              </>
            )}
            {step === 2 && (
              <>
                <TextField
                  {...field('site')}
                  help={text.site.nameHelp}
                  label={text.site.name}
                  maxLength={50}
                />
                <SelectField
                  help={text.site.languageHelp}
                  id="setup-language"
                  label={text.site.language}
                  onChange={(value) => change('language', value)}
                  options={LOCALES.map((item) => ({
                    label: item.name,
                    value: item.id,
                  }))}
                  value={values.language}
                />
                <SelectField
                  help={text.site.zoneHelp}
                  id="setup-zone"
                  label={text.site.zone}
                  onChange={(value) => change('zone', value)}
                  options={zones}
                  value={values.zone}
                />
              </>
            )}
          </VStack>
          <Flex gap="12px">
            {step > 0 && !token && (
              <Button
                disabled={pending}
                fullWidth
                onClick={() => move(step - 1)}
                variant="secondary"
              >
                {text.back}
              </Button>
            )}
            <Button
              aria-busy={pending}
              disabled={pending}
              fullWidth
              type="submit"
            >
              {step === 2 ? text.site.finish : text.next}
            </Button>
          </Flex>
          {notice && <Alert title={notice} tone="error" />}
        </VStack>
      )}
    </AuthCard>
  )
}

/** Moves focus to the title when a step replaces the previous one. */
function Heading({
  announce = false,
  description,
  title,
}: {
  announce?: boolean
  description: string
  title: string
}) {
  const heading = useRef<HTMLHeadingElement>(null)
  useEffect(() => {
    if (announce) heading.current?.focus()
  }, [announce])

  return (
    <VStack gap="8px">
      <Text
        ref={heading}
        as="h1"
        color="$title"
        m="0"
        outline="none"
        tabIndex={-1}
        typography="h1"
        wordBreak="keep-all"
      >
        {title}
      </Text>
      <Text
        color="$caption"
        typography="body"
        whiteSpace="pre-line"
        wordBreak="keep-all"
      >
        {description}
      </Text>
    </VStack>
  )
}

function Done({
  onLeave,
  rows,
  text,
  username,
}: {
  onLeave: (path: string) => void
  rows: [string, string][]
  text: ReturnType<typeof setupText>
  username: string
}) {
  return (
    <>
      <Center
        aria-hidden="true"
        bg="$successBg"
        borderRadius="28px"
        boxSize="56px"
        color="$success"
      >
        <CheckCircleIcon size={32} weight="fill" />
      </Center>
      <Heading
        announce
        description={text.done.description(username)}
        title={text.done.title}
      />
      <VStack as="dl" bg="$gray100" borderRadius="8px" gap="8px" m="0" p="16px">
        {rows.map(([label, value]) => (
          <Flex key={label} gap="16px">
            <Text
              as="dt"
              color="$caption"
              flexShrink={0}
              typography="caption"
              w={['104px', '120px']}
            >
              {label}
            </Text>
            <Text
              as="dd"
              color="$text"
              flex="1"
              m="0"
              minW="0"
              overflowWrap="anywhere"
              typography="body"
            >
              {value}
            </Text>
          </Flex>
        ))}
      </VStack>
      <VStack gap="8px">
        <Button
          fullWidth
          icon={<ShieldCheckIcon aria-hidden="true" size={20} />}
          onClick={() => onLeave('/account/two-step')}
        >
          {text.done.twoStep}
        </Button>
        <Button fullWidth onClick={() => onLeave('/')} variant="secondary">
          {text.done.later}
        </Button>
      </VStack>
    </>
  )
}
