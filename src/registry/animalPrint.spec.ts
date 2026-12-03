// @vitest-environment node
import { expect, it, vi } from 'vitest'
import { invoke } from '@tauri-apps/api/core'
import { emptyHandover, type Card } from './api'
import {
  animalPrintDocument,
  renderAnimalPrint,
  saveAnimalPdf,
  type AnimalPrintData,
} from './animalPrint'
vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))

const intake = {
  ...emptyHandover(),
  id: 'old',
  admittedOn: '2025-01-03',
  endedOn: '2025-02-01',
  condition: 'Wychudzony',
  housing: 'K1',
  municipality: 'Gmina Próbna',
  senderName: 'Podmiot przekazujący Alfa',
  senderKind: 'organization' as const,
  senderAddress: 'Testowa 33',
}
const card: Card = {
  animal: {
    animalId: '1234',
    registryNumber: 'EW-15',
    name: 'Żuczek',
    species: 'dog',
    speciesLabel: 'Pies',
    chip: null,
    currentStayId: 'new',
    missingPhoto: null,
  },
  stays: [
    { ...intake, id: 'new', admittedOn: '2026-03-15', endedOn: null },
    intake,
  ],
  photoPreview: null,
  health: [
    {
      id: 'm',
      revision: 1,
      stayId: 'new',
      kind: 'weight',
      on: '2026-03-16',
      grams: 8125,
      note: null,
    },
  ],
  clinical: [
    {
      id: 'a',
      stayId: 'old',
      kind: 'deworming',
      on: '2025-01-06',
      note: 'Preparat A',
      external: false,
      dueOn: null,
      followUpOf: null,
      revision: 1,
    },
    {
      id: 'v',
      stayId: 'old',
      kind: 'checkup',
      on: '2025-01-10',
      note: 'Unieważniona czynność',
      external: false,
      dueOn: null,
      followUpOf: 'a',
      revision: 2,
      voided: true,
    },
  ],
  vaccinations: {
    entries: [
      {
        id: 'v1',
        revision: 1,
        stayId: null,
        kind: 'given',
        on: '2024-06-11',
        diseases: ['rabies'],
        dueOn: null,
        note: 'Z książeczki',
      },
    ],
    schedule: [],
  },
  exits: [
    {
      stayId: 'old',
      revision: 1,
      reason: 'release',
      endedOn: '2025-02-01',
      party: 'person',
      name: 'Odbiorca',
      surname: 'Poufny',
      location: 'Puck',
      address: 'Prywatna 4',
      destinationNumber: null,
    },
  ],
}
const data: AnimalPrintData = {
  card,
  issuer: { name: 'Schronisko Próbne' },
  printedOn: '2026-12-02',
  visits: card.stays
    .slice()
    .reverse()
    .map((s) => ({
      stayId: s.id,
      care: {
        input: {
          startedOn: s.admittedOn,
          endedOn: null,
          observations: [
            { on: s.admittedOn, note: 'Obserwacja przy przyjęciu' },
          ],
          chipStatus: null,
          admissionChip: null,
          bookedOn: null,
          awaitingVet: false,
          vetNote: null,
          vetDueOn: null,
          markedOn: null,
          markedNumber: null,
        },
        dueOn: null,
        plannedOn: null,
        standardDueOn: null,
      },
      housing: {
        baseline: s.housing,
        legacyBaseline: false,
        legacy: [],
        corrections: [],
        revisions: [],
        current: 'K5',
        entries: [
          {
            id: 'h',
            revision: 1,
            voided: false,
            kind: 'move' as const,
            vetApproved: false,
            approvedUntil: null,
            day: s.admittedOn,
            end: null,
            place: 'K5',
            reason: null,
          },
          {
            id: 'e',
            revision: 1,
            voided: false,
            kind: 'exception' as const,
            vetApproved: true,
            approvedUntil: s.admittedOn,
            day: s.admittedOn,
            end: s.admittedOn,
            place: 'K5',
            reason: 'Izolacja w rekonwalescencji',
          },
        ],
      },
    })),
}
it('pełna karta zawiera każdy pobyt z przekazaniem, zakwaterowaniem, kondycją, zakończeniem i brakującym zdjęciem', () => {
  const text = JSON.stringify(animalPrintDocument(data, 'full').content)
  for (const value of [
    'Żuczek',
    'EW-15',
    'Podmiot przekazujący Alfa',
    'Poufny',
    'Prywatna 4',
    'Wychudzony',
    'K5',
    'Izolacja w rekonwalescencji',
    'Brak fotografii',
    'Preparat A',
    '8,125 kg',
    'Z książeczki',
  ])
    expect(text).toContain(value)
  expect(text).not.toContain('Unieważniona czynność')
})

it('przekazuje do okna zapisu datę i identyfikację z danych wydruku', async () => {
  vi.mocked(invoke).mockResolvedValueOnce(true)
  expect(await saveAnimalPdf('full', 'pdf', data)).toBe(true)
  expect(invoke).toHaveBeenCalledWith('save_animal_document_pdf', {
    kind: 'full', pdfBase64: 'pdf',
    document: {
      printedOn: '2026-12-02', animalId: '1234', name: 'Żuczek', registryNumber: 'EW-15',
    },
  })
})

it('drukuje adres przy zwrocie właścicielowi tylko gdy wpisano go i nadal jest przechowywany', () => {
  const sample = structuredClone(data)
  const owner = sample.card.exits![0]
  owner.party = 'owner'
  const full = () => JSON.stringify(animalPrintDocument(sample, 'full').content)
  expect(full()).toContain('Adres przy zwrocie właścicielowi')
  expect(full()).toContain('Prywatna 4')
  expect(JSON.stringify(animalPrintDocument(sample, 'vet').content)).not.toContain('Prywatna 4')

  const stay = sample.card.stays.find(s => s.id === owner.stayId)!
  stay.retention = { recipient: true }
  expect(full()).not.toContain('Prywatna 4')
  stay.retention = {}
  owner.address = null
  owner.location = null
  expect(full()).not.toContain('Adres przy zwrocie właścicielowi')
})

it('drukuje powierzenie przy właściwym pobycie i chroni dane prowadzącego dom', () => {
  const sample = structuredClone(data)
  const placement = {
    id: 'p1', revision: 1, stayId: 'old', startedOn: '2025-01-17', returnedOn: null,
    caregiverName: 'Maria', caregiverSurname: 'Testowa', caregiverAddress: 'Fikcyjna 8, Gdynia',
  }
  sample.card.fosterPlacements = [placement]
  const content = (kind: 'full' | 'vet') => JSON.stringify(animalPrintDocument(sample, kind).content)
  const full = content('full')
  expect(full).toContain('Maria Testowa')
  expect(full).toContain('Fikcyjna 8, Gdynia')
  expect(full).toContain('Pobyt zakończony 1.02.2025')
  expect(full.indexOf('Fikcyjna 8')).toBeLessThan(full.indexOf('Pobyt 2'))
  expect(content('vet')).not.toContain('Fikcyjna 8')
  sample.card.stays.find(s => s.id === 'old')!.retention = { foster: true }
  expect(content('full')).not.toContain('Maria Testowa')
  expect(content('full')).toContain('Usunięto dane osoby prowadzącej dom')
  sample.card.fosterPlacements = [{ ...placement, returnedOn: '2025-01-28' }]
  expect(content('full')).toContain('Powrót 28.01.2025')
  sample.card.fosterPlacements = [{ ...placement, stayId: 'new', startedOn: '2026-03-26' }]
  expect(content('full')).toContain('Zwierzę w domu tymczasowym')
  expect(content('full')).toContain('15.03.2026 – pobyt trwa')
})
it('dokument weterynaryjny układa czynności chronologicznie i pomija dane nabywcy, przekazującego i gminy', () => {
  const text = JSON.stringify(animalPrintDocument(data, 'vet').content)
  const entries = ['Z książeczki', 'Preparat A', '8,125 kg']
  expect(text).toContain('Izolacja w rekonwalescencji')
  for (const value of entries) expect(text).toContain(value)
  expect(text.indexOf(entries[0])).toBeLessThan(text.indexOf(entries[1]))
  expect(text.indexOf(entries[1])).toBeLessThan(text.indexOf(entries[2]))
  for (const value of [
    'Poufny',
    'Prywatna 4',
    'Podmiot przekazujący Alfa',
    'Gmina Próbna',
    'Unieważniona czynność',
  ])
    expect(text).not.toContain(value)
})

it('na pełnej karcie wyjaśnia usunięcie danych stron pobytu', () => {
  const sample = structuredClone(data)
  const stay = sample.card.stays.find(s => s.id === 'old')!
  stay.retention = { sender: true, recipient: true, documents: false }
  const printed = JSON.stringify(animalPrintDocument(sample, 'full').content)
  expect(printed).toContain('Usunięto dane przekazującego po zakończeniu przechowywania')
  expect(printed).toContain('Usunięto dane odbiorcy po zakończeniu przechowywania')
  expect(printed).not.toContain('Poufny')
  expect(JSON.stringify(animalPrintDocument(sample, 'vet').content)).not.toContain('Usunięto dane')
})
it('drukuje zakład pochodzenia tylko przy zadeklarowanym pobycie na pełnej karcie', () => {
  const sample = structuredClone(data)
  sample.card.stays[1] = {
    ...sample.card.stays[1],
    originEstablishment: true,
    originPlace: 'Zakład w Wejherowie',
    originNumber: 'PL-X/12',
  }
  const full = JSON.stringify(animalPrintDocument(sample, 'full').content)
  const vet = JSON.stringify(animalPrintDocument(sample, 'vet').content)
  for (const value of ['Zakład w Wejherowie', 'PL-X/12']) {
    expect(full).toContain(value)
    expect(full.indexOf(value)).toBeLessThan(full.indexOf('Pobyt 2'))
    expect(vet).not.toContain(value)
  }
  expect(full.slice(full.indexOf('Pobyt 2'))).not.toContain(
    'zakładu pochodzenia',
  )
})
it('zachowuje powiązanie kontroli z zaleceniem i nie umieszcza wpisu zewnętrznego przed pobytami wbrew jego dacie', () => {
  const sample = structuredClone(data)
  sample.card.clinical!.push({
    id: 'c',
    stayId: 'new',
    kind: 'checkup',
    on: '2026-03-19',
    note: 'Kontrola po leczeniu',
    external: false,
    dueOn: null,
    followUpOf: 'a',
    revision: 1,
  })
  sample.card.vaccinations!.entries[0].on = '2025-11-01'
  for (const kind of ['full', 'vet'] as const) {
    const printed = JSON.stringify(animalPrintDocument(sample, kind).content)
    expect(printed).toContain('Kontrola do wpisu: Odrobaczenie')
    expect(printed).not.toContain('Dokumentacja sprzed pobytów')
  }
})
it('drukuje niepełną kartę oraz dokument weterynaryjny offline jako rzeczywiste pliki PDF', async () => {
  for (const mode of ['full', 'vet'] as const) {
    const pdf = Buffer.from(await renderAnimalPrint(data, mode), 'base64')
    expect(pdf.subarray(0, 5).toString()).toBe('%PDF-')
    expect(pdf.toString('latin1').trimEnd()).toMatch(/%%EOF$/)
  }
})

it.each(['full', 'vet'] as const)('odróżnia zapisany okres kwarantanny od planu na wydruku %s', (kind) => {
  const sample = structuredClone(data)
  const stay = sample.card.stays.find((s) => s.id === 'new')!
  const input = sample.visits.find((v) => v.stayId === stay.id)!.care.input
  stay.admittedOn = input.startedOn = '2026-03-20'
  input.endedOn = '2026-04-04'
  stay.endedOn = '2026-03-23'
  const table = () => {
    const section = JSON.parse(JSON.stringify(animalPrintDocument(sample, kind).content))
      .find((item: {table?: {body: {text?: string}[][]}}) => item.table?.body[0][0].text?.startsWith('Pobyt 2'))
    return Object.fromEntries(section.table.body.slice(1).map(([label, value]: {text: string}[]) => [label.text, value.text]))
  }
  expect(table()['Okres kwarantanny w kartotece']).toBe('20.03.2026 – zakończenie nieodnotowane przed końcem pobytu')
  expect(table()['Planowane zakończenie kwarantanny']).toBe('4.04.2026')
  stay.endedOn = null
  sample.printedOn = '2026-04-01'
  expect(table()['Okres kwarantanny w kartotece']).toBe('20.03.2026 – koniec nieustalony')
  expect(table()['Planowane zakończenie kwarantanny']).toBe('4.04.2026')
  sample.printedOn = '2026-03-19'
  expect(table()['Okres kwarantanny w kartotece']).toBe('Brak danych')
  expect(table()['Planowane rozpoczęcie kwarantanny']).toBe('20.03.2026')
  sample.printedOn = '2026-04-04'
  expect(table()['Okres kwarantanny w kartotece']).toBe('20.03.2026 – 4.04.2026')
  expect(table()['Planowane zakończenie kwarantanny']).toBeUndefined()
})

it('podaje datę i bazę potwierdzonego czipa oraz źródło oceny rozrodczości przy właściwym pobycie', () => {
  const sample = structuredClone(data)
  sample.card.duties = [
    {
      stayId: 'new',
      markedOn: '2026-04-04',
      markedNumber: '900000000000001',
      chipSubmission: {
        revision: 1,
        submittedOn: '2026-04-05',
        databaseName: 'Rejestr testowy',
      },
      submissionRevision: 1,
      assessment: {
        revision: 1,
        assessedOn: '2026-04-02',
        maturity: 'mature',
        status: 'intact',
      },
      reproductionState: 'window',
      windowStart: '2026-03-30',
      dueOn: '2026-11-15',
      evidenceOn: null,
    },
  ]
  for (const kind of ['full', 'vet'] as const) {
    const printed = JSON.stringify(animalPrintDocument(sample, kind).content)
    expect(printed).toContain('5.04.2026 · Rejestr testowy')
    expect(printed).toContain('15.11.2026')
    expect(printed).toContain('Ocena dojrzałości i stanu rozrodczego')
    expect(printed).toContain('Ustalono, że zabiegu nie wykonano')
  }
})
