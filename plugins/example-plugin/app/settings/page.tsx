'use client'

import { Box, Text, VStack } from '@devup-ui/react'
import { useEffect, useState } from 'react'

import { changedSettings } from '@/lib/settings'

interface ExampleSettings {
  homepageMessage: string
  maintenanceMode: boolean
}

const initialSettings: ExampleSettings = {
  homepageMessage: '',
  maintenanceMode: false,
}

export default function ExampleSettingsPage() {
  const [opened, setOpened] = useState(initialSettings)
  const [settings, setSettings] = useState(initialSettings)
  const [status, setStatus] = useState('Loading settings…')
  const [saving, setSaving] = useState(false)

  useEffect(() => {
    const controller = new AbortController()

    void fetch('/api/example-plugin/settings', { signal: controller.signal })
      .then(async (response) => {
        if (!response.ok) throw new Error('Could not load settings')
        const loaded = await response.json()
        setOpened(loaded)
        setSettings(loaded)
        setStatus('')
      })
      .catch((error: unknown) => {
        if (error instanceof Error && error.name !== 'AbortError') {
          setStatus(error.message)
        }
      })

    return () => controller.abort()
  }, [])

  async function save(event: React.FormEvent<HTMLFormElement>) {
    event.preventDefault()
    setSaving(true)
    setStatus('')

    try {
      const response = await fetch('/api/example-plugin/settings', {
        // What someone else changed in the meantime stays.
        body: JSON.stringify(changedSettings(opened, settings)),
        headers: { 'Content-Type': 'application/json' },
        method: 'PATCH',
      })
      if (!response.ok) throw new Error('Could not save settings')
      const saved = await response.json()
      setOpened(saved)
      setSettings(saved)
      setStatus('Settings saved')
    } catch (error) {
      setStatus(
        error instanceof Error ? error.message : 'Could not save settings',
      )
    } finally {
      setSaving(false)
    }
  }

  return (
    <Box p={6}>
      <VStack alignItems="stretch" gap={6} maxW="720px">
        <VStack alignItems="flex-start" gap={2}>
          <Text color="$title" typography="h1">
            Example plugin settings
          </Text>
          <Text color="$caption" typography="body">
            This tailored screen overrides Yeollin&apos;s generated settings
            form.
          </Text>
        </VStack>

        <Box
          as="form"
          bg="$containerBackground"
          border="1px solid $border"
          borderRadius="12px"
          onSubmit={save}
          p={6}
        >
          <VStack alignItems="stretch" gap={5}>
            <VStack alignItems="stretch" gap={2}>
              <Text
                as="label"
                color="$title"
                htmlFor="homepage-message"
                typography="body600"
              >
                Homepage message
              </Text>
              <Box
                _focus={{ borderColor: '$primary' }}
                as="input"
                bg="$containerBackground"
                border="1px solid $border"
                borderRadius="8px"
                color="$text"
                id="homepage-message"
                onChange={(event: React.ChangeEvent<HTMLInputElement>) =>
                  setSettings((current) => ({
                    ...current,
                    homepageMessage: event.target.value,
                  }))
                }
                outline="none"
                p={3}
                value={settings.homepageMessage}
              />
            </VStack>

            <Box alignItems="center" as="label" display="flex" gap={3}>
              <Box
                as="input"
                checked={settings.maintenanceMode}
                onChange={(event: React.ChangeEvent<HTMLInputElement>) =>
                  setSettings((current) => ({
                    ...current,
                    maintenanceMode: event.target.checked,
                  }))
                }
                type="checkbox"
              />
              <Text typography="body">Enable maintenance mode</Text>
            </Box>

            <Box
              _hover={{ bg: '$primaryDark' }}
              as="button"
              bg="$primary"
              border="none"
              borderRadius="8px"
              color="white"
              cursor={saving ? 'not-allowed' : 'pointer'}
              disabled={saving}
              p={3}
              type="submit"
            >
              {saving ? 'Saving…' : 'Save settings'}
            </Box>
            <Text
              aria-live="polite"
              color="$caption"
              minH="21px"
              typography="body"
            >
              {status}
            </Text>
          </VStack>
        </Box>
      </VStack>
    </Box>
  )
}
