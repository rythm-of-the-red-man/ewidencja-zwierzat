import { invoke } from '@tauri-apps/api/core'

export interface HousingEntry {
  id: string
  revision: number
  kind: 'move' | 'exception'
  day: string
  end: string | null
  approvedUntil: string | null
  place: string | null
  reason: string | null
  vetApproved: boolean
  voided: boolean
}
export interface BaselineChange {
  previous: string | null
  replacement: string | null
  recordedAt: string
}
export interface HousingTimeline {
  baseline: string | null
  legacyBaseline: boolean
  current: string | null
  entries: HousingEntry[]
  legacy: BaselineChange[]
  corrections: BaselineChange[]
  revisions: (HousingEntry & { recordedAt: string })[]
}
export const readHousing = (stayId: string) =>
  invoke<HousingTimeline>('get_stay_housing', { stayId })
export const saveHousing = (stayId: string, input: HousingEntry) =>
  invoke<void>('save_housing_entry', { stayId, input })
