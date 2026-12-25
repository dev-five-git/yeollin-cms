'use client'

import { createContext, useContext } from 'react'

import type { Plugin } from '@/lib/plugins'

const Build = createContext<Plugin[]>([])

export const BuildProvider = Build.Provider

/** The plugins that this build is made of. */
export const usePlugins = () => useContext(Build)

/** Whether one of them brings back what people delete. */
export const useKeepsDeleted = () =>
  usePlugins().some(({ restores_trash }) => restores_trash)

/** Whether administrators choose with one of them for how long personal data stays. */
export const useChoosesPeriods = () =>
  usePlugins().some(({ chooses_periods }) => chooses_periods)
