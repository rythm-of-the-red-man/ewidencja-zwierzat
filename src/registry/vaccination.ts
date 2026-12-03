import type { Species } from './api'

export const diseaseLabels = {
  rabies: 'Wścieklizna',
  parvovirus: 'Parwowiroza',
  parainfluenza: 'Parainfluenza',
  distemper: 'Nosówka',
  panleukopenia: 'Panleukopenia',
  herpesvirus: 'Herpeswiroza',
  calicivirus: 'Kaliciwiroza',
  custom: 'Inne szczepienie',
} as const
export type Disease = keyof typeof diseaseLabels
export const diseasesBySpecies: Record<Species, Disease[]> = {
  dog: ['rabies', 'parvovirus', 'parainfluenza', 'distemper', 'custom'],
  cat: ['rabies', 'panleukopenia', 'herpesvirus', 'calicivirus', 'custom'],
  other: ['custom'],
}
export const kindLabels = {
  given: 'Wykonane szczepienie',
  plan: 'Zalecenie lekarza',
  first: 'Potwierdzono brak wcześniejszego szczepienia przeciw wściekliźnie',
  unknown:
    'Nie udało się potwierdzić historii szczepienia przeciw wściekliźnie',
} as const
export type EntryKind = keyof typeof kindLabels
export interface VaccinationEntry {
  id: string
  revision: number
  stayId: string | null
  kind: EntryKind
  on: string
  diseases: Disease[]
  dueOn: string | null
  note: string | null
}
export interface VaccinationData {
  entries: VaccinationEntry[]
  schedule: {
    diseases: Disease[]
    label: string
    source: string
    dueOn: string | null
  }[]
}
export function diseaseNames(diseases: Disease[]) {
  return diseases.map((d) => diseaseLabels[d]).join(', ')
}
