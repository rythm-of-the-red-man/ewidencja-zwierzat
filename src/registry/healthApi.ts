import { invoke } from '@tauri-apps/api/core'
export type HealthKind = 'weight' | 'assessment'
export interface HealthInput {
  id: string
  revision: number
  kind: HealthKind
  on: string
  grams: number | null
  note: string | null
}
export interface HealthEntry extends HealthInput {
  stayId: string
}
export function saveHealth(stayId: string, input: HealthInput) {
  return invoke<void>('save_health_entry', { stayId, input })
}
