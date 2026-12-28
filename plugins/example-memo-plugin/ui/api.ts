import { queryOptions } from '@tanstack/react-query'

import { requestTo } from '@/components/entry/request'
import type { RequestNumber } from '@/lib/make-once'

export interface MemoDraft {
  content: string
  title: string
}

export interface Memo extends MemoDraft {
  id: string
  updatedAt: string
}

/** The server counts them. */
type Stored = Omit<Memo, 'id'> & { id: number }

const request = requestTo('/api/example-memo-plugin')
const read = (memo: Stored): Memo => ({ ...memo, id: String(memo.id) })

export const memosQuery = queryOptions({
  queryFn: async () => {
    const { memos } = await request<{ memos: Stored[] }>('')
    return memos.map(read)
  },
  queryKey: ['memos'],
})

export const createMemo = async (draft: MemoDraft, number: RequestNumber) =>
  read(await request<Stored>('', 'POST', draft, number))
export const changeMemo = async (id: string, changes: Partial<MemoDraft>) =>
  read(await request<Stored>(`/${id}`, 'PATCH', changes))
export const deleteMemo = (id: string) => request(`/${id}`, 'DELETE')
