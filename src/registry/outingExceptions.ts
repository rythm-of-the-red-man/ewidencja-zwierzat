import { invoke } from '@tauri-apps/api/core'

export const outingReasonLabels = {
  fearful: 'Pies lękliwy',
  aggressive: 'Pies agresywny',
  dam: 'Suka ze szczeniętami',
  puppy: 'Szczenię',
  vet: 'Ograniczenie wyjść zalecone przez lekarza weterynarii',
} as const

export type OutingReason = keyof typeof outingReasonLabels
export interface OutingException {
  id: string
  revision: number
  reason: OutingReason
  start: string
  end: string | null
  voided: boolean
}

export const listOutingExceptions = (stayId: string) =>
  invoke<OutingException[]>('list_outing_exceptions', { stayId })
export const saveOutingException = (stayId: string, input: OutingException) =>
  invoke<void>('save_outing_exception', { stayId, input })
