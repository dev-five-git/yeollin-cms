'use client'

import { createContext, useContext } from 'react'

import type { Menu } from '@/lib/menu'

const MenuContext = createContext<Menu>({ main: [], pinned: [], settings: [] })

export const MenuProvider = MenuContext.Provider

/** Everything that the plugins add to the menu, hidden or not. */
export const useWholeMenu = () => useContext(MenuContext)
