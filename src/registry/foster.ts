import { invoke } from '@tauri-apps/api/core'
import type { Card } from './api'

export interface FosterPlacement {
  id: string
  revision: number
  stayId: string
  startedOn: string
  returnedOn: string | null
  caregiverName: string | null
  caregiverSurname: string | null
  caregiverAddress: string | null
}

export function saveFosterPlacement(
  { stayId, ...entry }: FosterPlacement,
  voided = false,
) {
  const input = voided ? { ...entry, voided: true } : entry
  return invoke<number>('save_foster_placement', { stayId, input })
}

export function withoutCaregiver(row: FosterPlacement): FosterPlacement {
  return {
    ...row,
    caregiverName: null,
    caregiverSurname: null,
    caregiverAddress: null,
  }
}

export type FosterChange =
  | { saved: FosterPlacement }
  | { withdrawn: string }
  | { retired: string }

// Apply the committed change immediately, including when reloading the card fails.
export function applyFosterChange(card: Card, change: FosterChange): Card {
  const rows = card.fosterPlacements ?? []
  if ('retired' in change) {
    return {
      ...card,
      stays: card.stays.map((stay) =>
        stay.id === change.retired
          ? { ...stay, retention: { ...stay.retention, foster: true } }
          : stay,
      ),
      fosterPlacements: rows.map((row) =>
        row.stayId === change.retired ? withoutCaregiver(row) : row,
      ),
    }
  }
  let placements: FosterPlacement[]
  if ('withdrawn' in change) {
    placements = rows.filter((row) => row.id !== change.withdrawn)
  } else {
    const saved = change.saved
    const stay = card.stays.find((stay) => stay.id === saved.stayId)
    const entry = stay?.retention?.foster ? withoutCaregiver(saved) : saved
    placements = [entry, ...rows.filter((row) => row.id !== entry.id)].sort(
      (a, b) => b.startedOn.localeCompare(a.startedOn),
    )
  }
  return {
    ...card,
    fosterPlacements: placements,
    animal: {
      ...card.animal,
      inFosterCare: placements.some(
        (row) => row.stayId === card.animal.currentStayId && !row.returnedOn,
      ),
    },
  }
}
