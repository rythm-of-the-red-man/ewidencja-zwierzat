import { invoke } from '@tauri-apps/api/core'
export const exitLabels = {
  release: 'Wydanie',
  death: 'Śmierć',
  missing: 'Zaginięcie',
}
export const partyLabels = {
  person: 'Osoba nabywająca zwierzę',
  owner: 'Dotychczasowy właściciel odbiera swoje zwierzę',
  organization: 'Firma, instytucja lub organizacja',
  establishment: 'Inny zakład utrzymujący zwierzęta',
}
export type ExitReason = keyof typeof exitLabels
export type Party = keyof typeof partyLabels
export interface ExitInput {
  endedOn: string
  reason: ExitReason
  party: Party | null
  name: string | null
  surname: string | null
  location: string | null
  address: string | null
  destinationNumber: string | null
}
export interface ExitRecord extends ExitInput {
  stayId: string
  revision: number
}
export function saveExit(
  stayId: string,
  input: ExitInput,
  expectedRevision: number,
) {
  return invoke<void>('save_stay_exit', { stayId, input, expectedRevision })
}
