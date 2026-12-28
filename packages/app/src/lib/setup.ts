'use client'

import { queryOptions } from '@tanstack/react-query'

import type { Locale } from './locale'
import type { Tokens } from './session'
import type { Site } from './site'

/** Whether this site still waits for its first administrator. */
export const setupQuery = queryOptions({
  queryFn: async (): Promise<boolean> => {
    const response = await fetch('/api/auth/setup')
    if (!response.ok) throw new Error(`setup answered ${response.status}`)
    return ((await response.json()) as { required: boolean }).required
  },
  queryKey: ['auth', 'setup'],
})

export interface FirstAdmin {
  email: string
  name: string
  password: string
  username: string
}

export type KeyCheck =
  | { status: 'accepted' | 'closed' | 'failed' | 'locked' }
  | { remaining: number; status: 'refused' }

const send = (path: string, method: string, body: unknown, token?: string) =>
  fetch(path, {
    body: JSON.stringify(body),
    headers: {
      'Content-Type': 'application/json',
      ...(token && { Authorization: `Bearer ${token}` }),
    },
    method,
  })

export async function checkSetupKey(setupKey: string): Promise<KeyCheck> {
  try {
    const response = await send('/api/auth/setup/verify', 'POST', { setupKey })
    if (response.status === 429) return { status: 'locked' }
    if (response.status === 404) return { status: 'closed' }
    if (!response.ok) return { status: 'failed' }

    const answer = (await response.json()) as {
      accepted: boolean
      remainingAttempts: number
    }
    if (answer.accepted) return { status: 'accepted' }
    return answer.remainingAttempts > 0
      ? { remaining: answer.remainingAttempts, status: 'refused' }
      : { status: 'locked' }
  } catch {
    return { status: 'failed' }
  }
}

export async function createFirstAdmin(
  setupKey: string,
  admin: FirstAdmin,
): Promise<Tokens | 'closed' | 'failed' | 'locked' | 'refused'> {
  try {
    const response = await send('/api/auth/setup', 'POST', {
      ...admin,
      setupKey,
    })
    if (response.ok) return (await response.json()) as Tokens
    if (response.status === 401) return 'refused'
    if (response.status === 404) return 'closed'
    if (response.status === 429) return 'locked'
    return 'failed'
  } catch {
    return 'failed'
  }
}

export async function saveSite(site: Site, token: string): Promise<boolean> {
  try {
    return (await send('/api/site/settings', 'PATCH', site, token)).ok
  } catch {
    return false
  }
}

/** People look for a city by its country too. */
const ZONES: { country?: string[]; en: string; id: string; ko: string }[] = [
  {
    country: ['한국', '대한민국', 'South Korea'],
    en: 'Seoul',
    id: 'Asia/Seoul',
    ko: '서울',
  },
  {
    country: ['일본', 'Japan'],
    en: 'Tokyo',
    id: 'Asia/Tokyo',
    ko: '도쿄',
  },
  {
    country: ['중국', 'China'],
    en: 'Shanghai',
    id: 'Asia/Shanghai',
    ko: '상하이',
  },
  { en: 'Singapore', id: 'Asia/Singapore', ko: '싱가포르' },
  {
    country: ['베트남', 'Vietnam'],
    en: 'Hanoi',
    id: 'Asia/Ho_Chi_Minh',
    ko: '하노이',
  },
  {
    country: ['인도', 'India'],
    en: 'Mumbai',
    id: 'Asia/Kolkata',
    ko: '뭄바이',
  },
  {
    country: ['아랍에미리트', 'United Arab Emirates', 'UAE'],
    en: 'Dubai',
    id: 'Asia/Dubai',
    ko: '두바이',
  },
  {
    country: ['프랑스', 'France'],
    en: 'Paris',
    id: 'Europe/Paris',
    ko: '파리',
  },
  {
    country: ['영국', 'United Kingdom', 'UK', 'England'],
    en: 'London',
    id: 'Europe/London',
    ko: '런던',
  },
  {
    country: ['미국', 'United States', 'USA'],
    en: 'New York',
    id: 'America/New_York',
    ko: '뉴욕',
  },
  {
    country: ['미국', 'United States', 'USA'],
    en: 'Chicago',
    id: 'America/Chicago',
    ko: '시카고',
  },
  {
    country: ['미국', 'United States', 'USA'],
    en: 'Los Angeles',
    id: 'America/Los_Angeles',
    ko: '로스앤젤레스',
  },
  {
    country: ['호주', 'Australia'],
    en: 'Sydney',
    id: 'Australia/Sydney',
    ko: '시드니',
  },
  { en: 'UTC', id: 'UTC', ko: '협정 세계시' },
]

function offsetOf(timeZone: string): string {
  const name = new Intl.DateTimeFormat('en-US', {
    timeZone,
    timeZoneName: 'longOffset',
  })
    .formatToParts(new Date())
    .find((part) => part.type === 'timeZoneName')?.value
  return name === 'GMT' ? 'UTC+00:00' : (name ?? '').replace('GMT', 'UTC')
}

/** Choices such as "서울 (UTC+09:00)", with today's offset. */
export const timeZoneOptions = (locale: 'en' | 'ko') =>
  ZONES.map((zone) => ({
    keywords: [zone.en, zone.ko, zone.id, ...(zone.country ?? [])],
    label: `${zone[locale]} (${offsetOf(zone.id)})`,
    value: zone.id,
  }))

/** What people call a time zone, such as 서울, or its city. */
export const timeZoneName = (id: string, locale: Locale) =>
  ZONES.find((zone) => zone.id === id)?.[locale] ??
  id.split('/').at(-1)?.replaceAll('_', ' ') ??
  id
