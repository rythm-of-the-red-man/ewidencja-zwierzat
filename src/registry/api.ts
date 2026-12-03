import type { FosterPlacement } from './foster'
import type { StayDuties } from './careDuties'
import type { ClinicalEntry } from './clinical'
import type { Description, DescriptionRecord } from './description'
import type { VaccinationData } from './vaccination'
import type { HealthEntry } from './healthApi'
import type { ExitRecord } from './exitApi'
import type { RetentionStatus } from './retention'
import { invoke } from '@tauri-apps/api/core'

export type Species = 'dog' | 'cat' | 'other'
export interface AnimalRow {
  animalId: string
  species: Species
  speciesLabel: string
  name: string | null
  registryNumber: string | null
  chip: string | null
  currentStayId: string | null
  recordedDeath?: boolean
  inFosterCare?: boolean
  missingPhoto: {
    label: string
    source: string
    animalId: string
    stayId: string
  } | null
}
export const fosterLocationLabel = 'W domu tymczasowym'

export function stayStatusLabel(row: AnimalRow, ended = 'Poza schroniskiem') {
  if (row.recordedDeath) return 'Odnotowano śmierć'
  if (!row.currentStayId) return ended
  return row.inFosterCare ? fosterLocationLabel : 'W schronisku'
}
export type SenderKind = 'person' | 'organization' | 'shelter' | 'unknown'
export interface Handover {
  senderKind: SenderKind | null
  senderName: string | null
  senderLocation: string | null
  senderAddress: string | null
  arrivalNote: string | null
  originEstablishment?: boolean
  originPlace?: string | null
  originNumber?: string | null
}
export function emptyHandover(): Handover {
  return {
    senderKind: null,
    senderName: null,
    senderLocation: null,
    senderAddress: null,
    arrivalNote: null,
    originEstablishment: false,
    originPlace: null,
    originNumber: null,
  }
}
export function handoverOf(stay: Handover): Handover {
  const { senderKind, senderName, senderLocation, senderAddress, arrivalNote } =
    stay
  return {
    senderKind,
    senderName,
    senderLocation,
    senderAddress,
    arrivalNote,
    originEstablishment: stay.originEstablishment ?? false,
    originPlace: stay.originPlace ?? null,
    originNumber: stay.originNumber ?? null,
  }
}
export const senderLabels: Record<SenderKind, string> = {
  person: 'Osoba prywatna',
  organization: 'Firma, instytucja lub organizacja',
  shelter: 'Zespół schroniska',
  unknown: 'Nie ustalono',
}
export interface Stay extends Handover {
  hasStoredDischarge?: boolean
  retention?: RetentionStatus
  baselineHousing?: string | null
  legacyHousing?: boolean
  id: string
  admittedOn: string
  endedOn: string | null
  condition: string | null
  housing: string | null
  municipality: string | null
}
export interface Card {
  animal: AnimalRow
  fosterPlacements?: FosterPlacement[]
  exits?: ExitRecord[]
  health?: HealthEntry[]
  clinical?: ClinicalEntry[]
  duties?: StayDuties[]
  vaccinations?: VaccinationData
  description?: DescriptionRecord | null
  stays: Stay[]
  photoPreview: string | null
}
export interface Admission extends Handover {
  description?: Description | null
  generateNumber: boolean
  requestId: string
  animalId: string | null
  species: Species | null
  speciesName: string | null
  registryNumber: string | null
  name: string | null
  chip: string | null
  admittedOn: string
  condition: string | null
  housing: string | null
  municipality: string | null
}
export interface WorkItem {
  animalId: string
  stayId: string
  admittedOn: string
  field: string | null
  year?: number
  target:
    | 'description'
    | 'identity'
    | 'photo'
    | 'housing'
    | 'housingException'
    | 'condition'
    | 'handover'
    | 'exit'
    | 'discharge'
    | 'paperDischarge'
    | 'health'
    | 'clinical'
    | 'reproduction'
    | 'chipSubmission'
    | 'vaccination'
    | 'quarantine'
    | 'chip'
  label: string
  source: string
  kind: 'gap' | 'upcoming' | 'overdue'
  dueOn: string | null
}
export function isCardWideIssue(item: Pick<WorkItem, 'target'>) {
  return ['identity', 'photo', 'description', 'vaccination'].includes(item.target)
}

export const registry = {
  worklist: () => invoke<WorkItem[]>('get_worklist'),
  list: (query = '') => invoke<AnimalRow[]>('list_animals', { query }),
  card: (animalId: string) => invoke<Card>('get_card', { animalId }),
  admit: (input: Admission) =>
    invoke<{ animalId: string; stayId: string }>('admit_animal', { input }),
  suggestNumber: () => invoke<string>('suggest_registry_number'),
  fillIdentity: (
    animalId: string,
    name: string | null,
    number: string | null,
    generateNumber: boolean,
  ) =>
    invoke<void>('fill_identity', { animalId, name, number, generateNumber }),
  saveHandover: (stayId: string, input: Handover) =>
    invoke<void>('save_handover', { stayId, input }),
  attach: (animalId: string) =>
    invoke<'cancelled' | 'saved'>('choose_and_attach_photo', { animalId }),
}
// Some system WebViews expose getRandomValues but lack randomUUID.
export function createRequestId(): string {
  if (typeof crypto.randomUUID === 'function') return crypto.randomUUID()
  const bytes = crypto.getRandomValues(new Uint8Array(16))
  bytes[6] = (bytes[6] & 0x0f) | 0x40
  bytes[8] = (bytes[8] & 0x3f) | 0x80
  const hex = Array.from(bytes, (byte) =>
    byte.toString(16).padStart(2, '0'),
  ).join('')
  return [
    hex.slice(0, 8),
    hex.slice(8, 12),
    hex.slice(12, 16),
    hex.slice(16, 20),
    hex.slice(20),
  ].join('-')
}

export function workAnimalLabel(id: string, animal?: AnimalRow) {
  const name = animal?.name || animal?.speciesLabel || 'Zwierzę'
  const identifier = animal?.registryNumber || 'karta ' + id.slice(0, 8)
  return name + ' · ' + identifier
}
const polishDate = new Intl.DateTimeFormat('pl-PL')

export function dayLabel(value: string) {
  return polishDate.format(new Date(value + 'T12:00:00'))
}
export function today() {
  const d = new Date()
  return [
    d.getFullYear(),
    String(d.getMonth() + 1).padStart(2, '0'),
    String(d.getDate()).padStart(2, '0'),
  ].join('-')
}
export function errorMessage(error: unknown) {
  return typeof error === 'string'
    ? error
    : 'Nie udało się wykonać operacji. Spróbuj ponownie.'
}
