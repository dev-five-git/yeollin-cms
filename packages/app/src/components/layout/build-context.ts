'use client'

import { createContext, useContext } from 'react'

const KeepsDeleted = createContext(false)

export const KeepsDeletedProvider = KeepsDeleted.Provider

/** Whether a plugin of this build brings back what people delete. */
export const useKeepsDeleted = () => useContext(KeepsDeleted)
