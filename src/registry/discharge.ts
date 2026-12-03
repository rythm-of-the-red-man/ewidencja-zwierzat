import { invoke } from '@tauri-apps/api/core'

export interface DischargeDocument {
  formatVersion: number
  sections: { title: string; rows: { label: string; value: string }[] }[]
  missing: string[]
}

export interface DischargeVersion {
  version: number
  createdOn: string
  handedOn: string | null
  document: DischargeDocument
}

export function listDischargeVersions(stayId: string) {
  return invoke<DischargeVersion[]>('list_discharge_versions', { stayId })
}
export function previewDischarge(stayId: string) {
  return invoke<DischargeDocument>('preview_discharge', { stayId })
}
export function issueDischarge(
  stayId: string,
  expectedVersion: number,
  expectedDocument: DischargeDocument,
  pdfBase64: string,
) {
  return invoke<DischargeVersion>('issue_discharge', {
    stayId,
    expectedVersion,
    expectedDocument,
    pdfBase64,
  })
}
export function confirmDischarge(
  stayId: string,
  version: number,
  handedOn: string,
) {
  return invoke<void>('confirm_discharge', { stayId, version, handedOn })
}
export function openDischargePreview(pdfBase64: string) {
  return invoke<void>('preview_discharge_pdf', { pdfBase64 })
}
export function saveDischargePreview(pdfBase64: string) {
  return invoke<boolean>('save_discharge_preview_pdf', { pdfBase64 })
}
export function openDischargePdf(stayId: string, version: number) {
  return invoke<void>('open_discharge_pdf', { stayId, version })
}
export function saveDischargePdf(stayId: string, version: number) {
  return invoke<boolean>('save_discharge_pdf', { stayId, version })
}
