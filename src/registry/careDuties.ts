import { invoke } from '@tauri-apps/api/core'

export interface ChipSubmission {
  revision: number
  submittedOn: string
  databaseName: string
}
export interface ReproductionAssessment {
  revision: number
  assessedOn: string
  maturity: 'mature' | 'immature' | 'unknown'
  status: 'intact' | 'unknown' | 'cleared'
  reviewedContraindication?: string | null
}
export const reproductionLabels = {
  assessmentNeeded: 'Do ustalenia dojrzałość płciowa lub stan po zabiegu',
  sexNeeded: 'Sprawdź płeć w opisie zwierzęcia',
  immature: 'Zwierzę niedojrzałe płciowo w dniu oceny',
  quarantineConflict:
    'Koniec kwarantanny przypada po upływie 8 miesięcy od przyjęcia',
  quarantineNeeded: 'Do ustalenia data zakończenia kwarantanny',
  window: 'Okres na kastrację lub sterylizację',
  beforeRelease: 'Kastracja dojrzałego kocura przed wydaniem',
  completed: 'Udokumentowany zabieg kastracji lub sterylizacji',
  contraindicated: 'Przeciwwskazania udokumentowane przez lekarza',
  contraindicationReview:
    'Aktualność wcześniejszych przeciwwskazań wymaga oceny lekarza',
} as const
export const maturityLabels = {
  unknown: 'Nie ustalono',
  mature: 'Dojrzałe płciowo',
  immature: 'Niedojrzałe płciowo',
}
export const reproductiveStatusLabels = {
  unknown: 'Nie ustalono',
  intact: 'Ustalono, że zabiegu nie wykonano',
  cleared: 'Lekarz potwierdził ustanie przeciwwskazań do niewykonanego zabiegu',
}
export interface StayDuties {
  stayId: string
  markedOn: string | null
  markedNumber: string | null
  chipSubmission: ChipSubmission | null
  submissionRevision: number
  assessment: ReproductionAssessment | null
  reproductionState: keyof typeof reproductionLabels
  windowStart: string | null
  dueOn: string | null
  evidenceOn: string | null
  contraindicationKey?: string | null
}
export function getStayDuties(stayId: string) {
  return invoke<StayDuties>('get_stay_duties', { stayId })
}
export function saveChipSubmission(d: StayDuties, input: ChipSubmission) {
  return invoke<void>('save_chip_submission', {
    stayId: d.stayId,
    markedOn: d.markedOn,
    markedNumber: d.markedNumber,
    input,
  })
}
export function withdrawChipSubmission(d: StayDuties) {
  return invoke<void>('withdraw_chip_submission', {
    stayId: d.stayId,
    markedOn: d.markedOn,
    markedNumber: d.markedNumber,
    expectedRevision: d.submissionRevision,
  })
}
export function saveAssessment(stayId: string, input: ReproductionAssessment) {
  return invoke<void>('save_reproduction_assessment', { stayId, input })
}
