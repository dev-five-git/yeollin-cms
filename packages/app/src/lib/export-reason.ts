/** Why personal data leaves the CMS. The server knows the same ones. */
export const EXPORT_REASONS = [
  'work',
  'report',
  'personRequest',
  'audit',
  'other',
] as const

export type ExportReason = (typeof EXPORT_REASONS)[number]
