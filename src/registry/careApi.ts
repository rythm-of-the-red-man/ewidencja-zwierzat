import { invoke } from '@tauri-apps/api/core'

export type CareTarget = 'quarantine' | 'chip'
export type ChipStatus = 'compliant' | 'missing' | 'noncompliant'

export interface CareInput {
  startedOn: string | null
  endedOn: string | null
  observations: { on: string; note: string }[]
  chipStatus: ChipStatus | null
  admissionChip: string | null
  bookedOn: string | null
  awaitingVet: boolean
  vetNote: string | null
  vetDueOn: string | null
  markedOn: string | null
  markedNumber: string | null
}

export interface Care {
  input: CareInput
  dueOn: string | null
  standardDueOn: string | null
  plannedOn: string | null
}

export const careApi = {
  get: (stayId: string) => invoke<Care>('get_care', { stayId }),
  save: (stayId: string, input: CareInput, expectedAdmittedOn: string) =>
    invoke<void>('save_care', { stayId, input, expectedAdmittedOn }),
}
