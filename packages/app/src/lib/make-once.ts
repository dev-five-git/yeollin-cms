import { type QueryKey, useQueryClient } from '@tanstack/react-query'
import { useState } from 'react'

import { dismissError } from './toast'

/** What a request that makes something is sent with. */
export type RequestNumber = Record<'Idempotency-Key', string>

/** Not `randomUUID`, which browsers only have for addresses with https. */
const newNumber = () =>
  Array.from(crypto.getRandomValues(new Uint8Array(16)), (byte) =>
    byte.toString(16).padStart(2, '0'),
  ).join('')

/** Thrown when the same request has made something before, and only its answer got lost. */
export class AlreadyMade extends Error {
  constructor(readonly id: string) {
    super(`made ${id} before`)
  }
}

/** To call with the answer to a request that failed. */
export function throwIfMade(answer: { code?: unknown; madeId?: unknown }) {
  if (answer.code === 'ALREADY_MADE')
    throw new AlreadyMade(String(answer.madeId))
}

const statusOf = (cause: unknown) =>
  cause instanceof Error && 'status' in cause ? Number(cause.status) : 0

interface Making<Value, Made> {
  /** What is different in `after`. */
  changed: (before: Value, after: Value) => Partial<Value>
  create: (value: Value, number: RequestNumber) => Promise<Made>
  /** Cannot change once it is there. With another one it is something else. */
  fixed?: keyof Value
  /** Saves that to what is there. `sent` is what it may have by now. */
  goOn: (id: string, changes: Partial<Value>, sent: Value[]) => Promise<Made>
}

/**
 * Makes something once, also if only the answer to a request gets lost and someone presses
 * the button again. The server refuses the second one then, and what people have changed
 * since goes to what is there. The rest stays, as someone else may have changed it.
 */
export class MakeOnce<Value extends object> {
  private number = newNumber()
  /** What the server may have, as nobody knows how these ended. */
  private unsure: Value[] = []

  /** `onUnsure` is for the lists, which may have it as well. */
  constructor(private readonly onUnsure: () => void) {}

  /** Whatever comes next is something else. */
  forget() {
    this.number = newNumber()
    this.unsure = []
  }

  private finish() {
    this.forget()
    // Of an answer that got lost before.
    dismissError()
  }

  async make<Made>(value: Value, making: Making<Value, Made>): Promise<Made> {
    try {
      const made = await making.create(value, {
        'Idempotency-Key': this.number,
      })
      this.finish()
      return made
    } catch (cause) {
      if (cause instanceof AlreadyMade)
        return this.goOn(cause.id, value, making)
      this.note(cause, value)
      throw cause
    }
  }

  /** The server may have it, unless it has refused it. */
  private note(cause: unknown, value: Value) {
    const status = statusOf(cause)
    if (status !== 0 && status < 500) return
    this.unsure.push(value)
    this.onUnsure()
  }

  private async goOn<Made>(
    id: string,
    value: Value,
    making: Making<Value, Made>,
  ): Promise<Made> {
    const since: Partial<Value> = Object.assign(
      {},
      ...this.unsure.map((sent) => making.changed(sent, value)),
    )
    if (making.fixed && making.fixed in since) {
      this.forget()
      return this.make(value, making)
    }
    try {
      const made = await making.goOn(id, since, this.unsure)
      this.finish()
      return made
    } catch (cause) {
      if (![404, 410].includes(statusOf(cause))) {
        this.note(cause, value)
        throw cause
      }
      // Someone has deleted it since.
      this.forget()
      return this.make(value, making)
    }
  }
}

/** One for as long as the screen or the dialog is there. `lists` show what it makes. */
export function useMakeOnce<Value extends object>(lists?: QueryKey) {
  const client = useQueryClient()
  const [once] = useState(
    () =>
      new MakeOnce<Value>(() => {
        if (lists) void client.invalidateQueries({ queryKey: lists })
      }),
  )
  return once
}

/** For editors, which go on by themselves. */
class Numbers {
  now: RequestNumber = { 'Idempotency-Key': newNumber() }

  /** For something else. */
  next() {
    this.now = { 'Idempotency-Key': newNumber() }
  }
}

export const useNumbers = () => useState(() => new Numbers())[0]

/** For a request that the server itself goes on with. */
export const useRequestNumber = (): RequestNumber =>
  useState(() => ({ 'Idempotency-Key': newNumber() }))[0]

/** For values with fields that are compared as a whole. */
export const changedFields = <Value extends object>(
  before: Value,
  after: Value,
) =>
  Object.fromEntries(
    Object.entries(after).filter(
      ([name, value]) =>
        JSON.stringify(value) !== JSON.stringify(before[name as keyof Value]),
    ),
  ) as Partial<Value>
