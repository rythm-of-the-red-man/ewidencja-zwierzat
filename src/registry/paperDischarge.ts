import { invoke } from '@tauri-apps/api/core'

export interface PaperScan {
  id: string
  name: string
  format: 'pdf' | 'jpeg' | 'png'
}

export interface PaperDischarge {
  id: string
  recordedOn: string
  handedOn: string | null
  note: string | null
  scans: PaperScan[]
}

export function listPaperDischarges(stayId: string) {
  return invoke<PaperDischarge[]>('list_paper_discharges', { stayId })
}

export function recordPaperDischarge(
  stayId: string,
  id: string,
  handedOn: string | null,
  note: string | null,
  chooseScans: boolean,
) {
  return invoke<boolean>('record_paper_discharge', {
    stayId,
    id,
    handedOn,
    note,
    chooseScans,
  })
}

export function attachPaperScans(stayId: string, id: string) {
  return invoke<boolean>('attach_paper_scans', { stayId, id })
}

export function setPaperDischargeDate(
  stayId: string,
  id: string,
  handedOn: string,
) {
  return invoke<void>('set_paper_discharge_date', { stayId, id, handedOn })
}

export function openPaperScan(stayId: string, id: string, scanId: string) {
  return invoke<void>('open_paper_scan', { stayId, id, scanId })
}

export function savePaperScan(stayId: string, id: string, scanId: string) {
  return invoke<boolean>('save_paper_scan', { stayId, id, scanId })
}
