import { invoke } from '@tauri-apps/api/core'

export const clinicalLabels = {
  exam: 'Badanie',
  treatment: 'Leczenie',
  deworming: 'Odrobaczenie',
  externalParasites: 'Zabieg przeciw pasożytom zewnętrznym',
  prevention: 'Inny zabieg profilaktyczny',
  sterilization: 'Kastracja lub sterylizacja – wykonany zabieg',
  contraindication: 'Przeciwwskazania do kastracji lub sterylizacji',
  checkup: 'Kontrola lub powtórzenie zabiegu',
} as const

export type ClinicalKind = keyof typeof clinicalLabels

export interface ClinicalInput {
  id: string
  revision: number
  kind: ClinicalKind
  on: string
  note: string
  external: boolean
  dueOn: string | null
  followUpOf: string | null
}

export interface ClinicalEntry extends ClinicalInput {
  stayId: string
  voided?: boolean
}

export function saveClinical(stayId: string, input: ClinicalInput) {
  return invoke<void>('save_clinical_entry', { stayId, input })
}

export function voidClinicalFollowup(
  stayId: string,
  id: string,
  expectedRevision: number,
) {
  return invoke<void>('void_clinical_followup', {
    stayId,
    id,
    expectedRevision,
  })
}
