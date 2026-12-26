import { useQueryClient } from '@tanstack/react-query'
import { useState } from 'react'

import { Card } from '@/components/common/Card'
import { SelectField } from '@/components/common/SelectField'
import { ContentRequestError } from '@/lib/content'
import { showToast } from '@/lib/toast'

import {
  type Handling,
  type InquiryDetail,
  inquiryListKey,
  type InquiryState,
  request,
  STATES,
} from './api'
import type { DetailText } from './detail-text'
import type { InquiriesText } from './inquiries-text'
import { personName, personOptions } from './words'

/** Instead of a username, which only has letters and digits. */
const NOBODY = '-'

/** How far an inquiry is, and who looks after it. Both are saved at once. */
export function HandlingCard({
  change,
  detail,
  listText,
  text,
}: {
  change: (next: () => Partial<InquiryDetail>) => void
  detail: InquiryDetail
  listText: InquiriesText
  text: DetailText
}) {
  const { assignee, assignees, id, people, state } = detail
  const own = text.handling
  const client = useQueryClient()
  const [busy, setBusy] = useState(false)

  const save = async (
    path: 'assignee' | 'state',
    wanted: Partial<Handling>,
  ) => {
    if (busy) return
    setBusy(true)
    try {
      const now = await request<Handling>(`/${id}/${path}`, 'PUT', wanted)
      change(() => now)
      showToast(own[`${path}Saved`])
      void client.invalidateQueries({ queryKey: inquiryListKey })
    } catch (cause) {
      const gone = cause instanceof ContentRequestError && cause.status === 404
      showToast(gone ? own.gone : own[`${path}Failed`], 'error')
    }
    setBusy(false)
  }

  // The account may be gone, but the inquiry was done before.
  const gone = assignee !== null && !assignees.includes(assignee)
  return (
    <Card title={own.title}>
      <SelectField
        id="inquiry-state"
        label={listText.columns.state}
        onChange={(value) =>
          void save('state', { state: value as InquiryState })
        }
        options={STATES.map((value) => ({
          label: listText.states[value],
          value,
        }))}
        value={state}
      />
      <SelectField
        id="inquiry-assignee"
        label={listText.columns.assignee}
        onChange={(value) =>
          void save('assignee', { assignee: value === NOBODY ? null : value })
        }
        options={[
          { label: listText.nobody, value: NOBODY },
          ...(gone
            ? [
                {
                  label: personName(assignee, people, listText),
                  value: assignee,
                },
              ]
            : []),
          ...personOptions(assignees, people),
        ]}
        value={assignee ?? NOBODY}
      />
    </Card>
  )
}
