import { invoke } from '@tauri-apps/api/core'
import type { OutingReason } from './outingExceptions'

export type OutingKind = 'walk' | 'run'
export const outingKindLabel: Record<OutingKind, string> = {
  walk: 'Spacer',
  run: 'Wybieg',
}

interface DogIdentity {
  stayId: string
  animalId: string
  name: string | null
  registryNumber: string | null
}

export interface OutingDog extends DogIdentity {
  admittedOn: string
  endedOn: string | null
  housing: string | null
  inFosterCare: boolean
  weeklyCount: number
  inQuarantine: boolean
  exceptionReasons?: OutingReason[]
}

export interface OutingEntry extends DogIdentity {
  id: string
  day: string
  kind: OutingKind
  revision: number
}

export function outingDogName(dog: DogIdentity) {
  const name = dog.name || 'Pies'
  return dog.registryNumber
    ? name
    : name + ' · karta ' + dog.animalId.slice(0, 8)
}

export function listOutingDogs(day: string) {
  return invoke<OutingDog[]>('list_outing_dogs', { day })
}

export function saveOutingGroup(
  requestId: string,
  day: string,
  kind: OutingKind,
  stayIds: string[],
) {
  return invoke<void>('save_outing_group', { requestId, day, kind, stayIds })
}

export function listOutings(from: string, to: string) {
  return invoke<OutingEntry[]>('list_outings', { from, to })
}

export function listStayOutings(stayId: string) {
  return invoke<OutingEntry[]>('list_stay_outings', { stayId })
}

export function correctOuting(
  id: string,
  expectedRevision: number,
  day: string,
  kind: OutingKind,
  voided: boolean,
) {
  return invoke<void>('correct_outing', {
    id,
    expectedRevision,
    day,
    kind,
    voided,
  })
}

export function previewOutingsPdf(pdfBase64: string) {
  return invoke<void>('preview_outings_pdf', { pdfBase64 })
}

export function saveOutingsPdf(pdfBase64: string, from: string, to: string) {
  return invoke<boolean>('save_outings_pdf', { pdfBase64, from, to })
}
