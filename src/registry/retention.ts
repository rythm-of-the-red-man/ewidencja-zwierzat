import { invoke } from '@tauri-apps/api/core'

export const retentionLabels = {
  sender: 'Dane przekazującego',
  recipient: 'Dane odbiorcy zwierzęcia',
  foster: 'Dane opiekunów w domach tymczasowych',
  documents: 'Archiwalne wypisy i skany',
}
export type RetentionCategory = keyof typeof retentionLabels
export type RetentionStatus = Partial<Record<RetentionCategory, boolean>>

export interface RetentionPreview {
  stayId: string
  category: RetentionCategory
  endedOn: string
  earliestOn: string | null
  blockedReason: string | null
  decidedOn: string | null
  affectedRows: number
  senderRevisions: number
  exitRevisions: number
  digitalCopies: number
  paperCopies: number
  scans: number
  token: string
}

export function previewRetention(stayId: string, category: RetentionCategory) {
  return invoke<RetentionPreview>('preview_retention', { stayId, category })
}
export function applyRetention(preview: RetentionPreview, confirmed: boolean) {
  const { stayId, category, token } = preview
  return invoke<void>('apply_retention', { stayId, category, token, confirmed })
}
