import { invoke } from '@tauri-apps/api/core'
import type {
  Content,
  TableCell,
  TDocumentDefinitions,
} from 'pdfmake/interfaces'
import { dayLabel, senderLabels, type Card, type Stay } from './api'
import { sexLabels } from './description'
import { clinicalLabels } from './clinical'
import { diseaseNames, kindLabels } from './vaccination'
import { exitLabels, partyLabels } from './exitApi'
import { renderPdf } from './pdfRenderer'
import type { Care } from './careApi'
import type { HousingTimeline } from './housing'
import {
  reproductionLabels,
  maturityLabels,
  reproductiveStatusLabels,
} from './careDuties'

export type AnimalDocumentKind = 'full' | 'vet'
export interface PrintVisit {
  stayId: string
  housing: HousingTimeline
  care: Care
}
export interface AnimalPrintData {
  card: Card
  issuer: { name: string }
  printedOn: string
  visits: PrintVisit[]
}
export const readPrintData = (animalId: string) =>
  invoke<AnimalPrintData>('get_animal_print_data', { animalId })
export const openAnimalPdf = (pdfBase64: string) =>
  invoke<void>('open_animal_document_pdf', { pdfBase64 })
export function saveAnimalPdf(kind: AnimalDocumentKind, pdfBase64: string, snapshot: AnimalPrintData) {
  const { animalId, name, registryNumber } = snapshot.card.animal
  return invoke<boolean>('save_animal_document_pdf', {
    kind, pdfBase64, document: { printedOn: snapshot.printedOn, animalId, name, registryNumber },
  })
}

const titles = {
  full: 'Karta zwierzęcia',
  vet: 'Dokumentacja opieki weterynaryjnej',
}
const kg = new Intl.NumberFormat('pl-PL', { maximumFractionDigits: 3 })
type Field = [string, string | undefined | null]
interface MedicalEvent {
  day: string
  title: string
  value: string
  stayId: string | null
  external?: boolean
}

function join(...parts: (string | null | undefined)[]) {
  return parts.filter(Boolean).join(' · ')
}
function on(day?: string | null) {
  return day ? dayLabel(day) : undefined
}
function span(start: string | null, end: string | null, openEnd: string) {
  return (on(start) ?? 'Brak daty rozpoczęcia') + ' – ' + (on(end) ?? openEnd)
}
function stayLabel(stay: Stay, index: number) {
  return (
    'Pobyt ' +
    (index + 1) +
    ' · ' +
    span(stay.admittedOn, stay.endedOn, 'pobyt trwa')
  )
}
function cell(text: string): TableCell {
  return { text, wordBreak: /\S{22}/u.test(text) ? 'break-all' : 'normal' }
}
function fields(title: string, rows: Field[]): Content {
  return {
    table: {
      widths: [148, '*'],
      headerRows: 1,
      body: [
        [{ text: title, colSpan: 2, style: 'section' }, ''],
        ...rows.map(([label, value]) => [
          cell(label),
          value?.trim()
            ? cell(value)
            : { text: 'Brak danych', italics: true, color: '#53635a' },
        ]),
      ],
    },
    layout: 'lightHorizontalLines',
    margin: [0, 8, 0, 4],
  }
}

function medicalEvents(
  data: AnimalPrintData,
  kind: AnimalDocumentKind,
): MedicalEvent[] {
  const { card } = data
  const events: MedicalEvent[] = []
  for (const entry of card.vaccinations?.entries ?? []) {
    events.push({
      day: entry.on,
      stayId: entry.stayId,
      external: entry.stayId === null,
      title: kindLabels[entry.kind],
      value: join(
        diseaseNames(entry.diseases),
        entry.note,
        entry.dueOn ? 'Termin kolejnego szczepienia: ' + on(entry.dueOn) : null,
      ),
    })
  }
  const clinicalById = new Map(
    (card.clinical ?? []).map((entry) => [entry.id, entry]),
  )
  for (const entry of clinicalById.values()) {
    if (entry.voided) continue
    const parent = entry.followUpOf
      ? clinicalById.get(entry.followUpOf)
      : undefined
    const reference = parent
      ? 'Kontrola do wpisu: ' +
        clinicalLabels[parent.kind] +
        ' z ' +
        on(parent.on) +
        ' · ' +
        parent.note
      : null
    events.push({
      day: entry.on,
      stayId: entry.stayId,
      external: entry.external,
      title: clinicalLabels[entry.kind],
      value: join(
        entry.note,
        reference,
        entry.dueOn ? 'Zalecona kontrola: ' + on(entry.dueOn) : null,
      ),
    })
  }
  for (const entry of card.health ?? []) {
    events.push({
      day: entry.on,
      stayId: entry.stayId,
      title: entry.kind === 'weight' ? 'Ważenie' : 'Ocena kondycji i zdrowia',
      value:
        entry.kind === 'weight' && entry.grams !== null
          ? kg.format(entry.grams / 1000) + ' kg'
          : (entry.note ?? ''),
    })
  }
  for (const { stayId, care, housing } of data.visits) {
    if (kind === 'vet') {
      for (const entry of housing.entries) {
        if (entry.kind !== 'exception' || entry.voided) continue
        events.push({
          day: entry.day,
          stayId,
          title:
            'Początek odstępstwa od warunków zakwaterowania za zgodą lekarza',
          value: join(
            entry.reason,
            entry.approvedUntil
              ? 'Zgoda do ' + on(entry.approvedUntil)
              : 'Koniec okresu zgody nieustalony',
          ),
        })
        if (entry.end)
          events.push({
            day: entry.end,
            stayId,
            title: 'Zakończenie odstępstwa od warunków zakwaterowania',
            value: entry.reason ?? '',
          })
      }
    }
    const input = care.input
    for (const obs of input.observations)
      events.push({
        day: obs.on,
        stayId,
        title: 'Obserwacja w kwarantannie',
        value: obs.note,
      })
    if (input.markedOn)
      events.push({
        day: input.markedOn,
        stayId,
        title: 'Wszczepienie transpondera',
        value: input.markedNumber ?? 'Brak numeru',
      })
    const assessment = card.duties?.find((d) => d.stayId === stayId)?.assessment
    if (assessment)
      events.push({
        day: assessment.assessedOn,
        stayId,
        title: 'Ocena dojrzałości i stanu rozrodczego',
        value: join(
          'Dojrzałość: ' + maturityLabels[assessment.maturity],
          'Stan rozrodczy: ' + reproductiveStatusLabels[assessment.status],
        ),
      })
  }
  return events.sort((a, b) => a.day.localeCompare(b.day))
}

function historyTable(
  events: MedicalEvent[],
  visitNames: Map<string, string>,
  withStay: boolean,
): Content {
  if (!events.length)
    return {
      text: 'Brak zapisanych czynności.',
      italics: true,
      margin: [0, 4, 0, 8],
    }
  const body: TableCell[][] = [
    [
      { text: 'Data', bold: true },
      { text: 'Czynność i ustalenia', bold: true },
    ],
  ]
  for (const e of events) {
    const context = join(
      withStay && e.stayId ? visitNames.get(e.stayId) : null,
      e.external ? 'Dokumentacja spoza tego pobytu' : null,
    )
    body.push([
      dayLabel(e.day),
      cell([e.title, e.value, context].filter(Boolean).join('\n')),
    ])
  }
  return {
    table: { widths: [76, '*'], headerRows: 1, body },
    layout: 'lightHorizontalLines',
    margin: [0, 4, 0, 10],
  }
}

function quarantineFields(
  input: Care['input'],
  stay: Stay,
  printedOn: string,
): Field[] {
  const closed = stay.endedOn && stay.endedOn <= printedOn ? stay.endedOn : null
  const cutoff = closed ?? printedOn
  const start =
    input.startedOn && input.startedOn <= cutoff ? input.startedOn : null
  const end = input.endedOn && input.endedOn <= cutoff ? input.endedOn : null
  const missingEnd = closed
    ? 'zakończenie nieodnotowane przed końcem pobytu'
    : 'koniec nieustalony'
  const rows: Field[] = [
    [
      'Okres kwarantanny w kartotece',
      start || end ? span(start, end, missingEnd) : null,
    ],
  ]
  if (input.startedOn && !start)
    rows.push(['Planowane rozpoczęcie kwarantanny', on(input.startedOn)])
  if (input.endedOn && !end)
    rows.push(['Planowane zakończenie kwarantanny', on(input.endedOn)])
  return rows
}

function careFields(data: AnimalPrintData, visit: PrintVisit, stay: Stay): Field[] {
  const { input, plannedOn } = visit.care
  const rows: Field[] = []
  if (
    data.card.animal.species !== 'other' ||
    input.startedOn ||
    input.endedOn ||
    input.chipStatus
  ) {
    rows.push(
      ...quarantineFields(input, stay, data.printedOn),
      [
        'Oznakowanie przy przyjęciu',
        join(
          input.chipStatus &&
            {
              compliant: 'Zgodny transponder',
              missing: 'Brak transpondera',
              noncompliant: 'Niezgodny transponder',
            }[input.chipStatus],
          input.admissionChip,
        ),
      ],
    )
  }
  if (plannedOn) rows.push(['Planowany termin oznakowania', on(plannedOn)])
  if (input.vetNote || input.vetDueOn)
    rows.push([
      'Zalecenie dotyczące oznakowania',
      join(input.vetNote, on(input.vetDueOn)),
    ])
  if (input.markedNumber && !input.markedOn)
    rows.push([
      'Zapisany numer transpondera (brak daty zabiegu)',
      input.markedNumber,
    ])
  const duties = data.card.duties?.find((d) => d.stayId === visit.stayId)
  if (duties) {
    rows.push([
      'Ocena potrzeby kastracji lub sterylizacji',
      join(reproductionLabels[duties.reproductionState], on(duties.evidenceOn)),
    ])
    if (duties.windowStart && duties.reproductionState !== 'quarantineConflict')
      rows.push(['Początek okresu na zabieg', on(duties.windowStart)])
    if (duties.dueOn)
      rows.push(['Upływ 8 miesięcy od przyjęcia', on(duties.dueOn)])
    if (duties.chipSubmission)
      rows.push([
        'Przekazanie danych czipa do bazy',
        join(
          on(duties.chipSubmission.submittedOn),
          duties.chipSubmission.databaseName,
        ),
      ])
    else if (input.markedNumber && input.markedOn)
      rows.push(['Przekazanie danych czipa do bazy', 'Brak potwierdzenia'])
  }
  return rows
}

function housingFields(housing: HousingTimeline, stay: Stay): Field[] {
  const rows: Field[] = [
    [
      housing.legacyBaseline
        ? 'Miejsce w starszej ewidencji'
        : 'Miejsce przy przyjęciu',
      housing.baseline,
    ],
    ['Ostatnie miejsce w schronisku', housing.current],
  ]
  for (const old of housing.legacy)
    rows.push([
      'Zmiana w starszej ewidencji',
      join(
        old.previous,
        old.replacement ? '→ ' + old.replacement : null,
        'Zapis zmiany: ' +
          old.recordedAt +
          ' (brak potwierdzonej daty przeniesienia)',
      ),
    ])
  for (const e of housing.entries.filter((e) => !e.voided)) {
    rows.push(
      e.kind === 'move'
        ? ['Przeniesienie', join(on(e.day), e.place)]
        : [
            'Odstępstwo dopuszczone przez lekarza',
            join(
              'Początek: ' + on(e.day),
              e.approvedUntil
                ? 'Zgoda do: ' + on(e.approvedUntil)
                : 'Koniec zgody nieustalony',
              e.end
                ? 'Faktyczny koniec: ' + on(e.end)
                : stay.endedOn
                  ? 'Koniec nieodnotowany przed zakończeniem pobytu'
                  : 'Brak wpisu o zakończeniu',
              e.place,
              e.reason,
            ),
          ],
    )
  }
  return rows
}
function exitFields(card: Card, stay: Stay): Field[] {
  if (!stay.endedOn) return []
  const exit = card.exits?.find((e) => e.stayId === stay.id)
  const rows: Field[] = [
    [
      'Zakończenie pobytu',
      join(
        on(stay.endedOn),
        exit ? exitLabels[exit.reason] : 'Brak rodzaju zdarzenia',
      ),
    ],
  ]
  if (!exit || exit.reason === 'missing') return rows
  if (exit.reason === 'release')
    rows.push([
      'Kto odebrał zwierzę',
      exit.party ? partyLabels[exit.party] : null,
    ])
  const recipientRemoved = exit.reason === 'release' && stay.retention?.recipient
  rows.push([
    exit.reason === 'death'
      ? 'Zakład, któremu przekazano zwłoki'
      : 'Dane odbiorcy',
    recipientRemoved ? 'Usunięto dane odbiorcy po zakończeniu przechowywania' : [exit.name, exit.surname].filter(Boolean).join(' '),
  ])
  if (!recipientRemoved && (exit.party !== 'owner' || exit.address || exit.location))
    rows.push([
      exit.party === 'owner' ? 'Adres przy zwrocie właścicielowi' : 'Miejscowość lub siedziba i adres',
      join(exit.location, exit.address),
    ])
  if (exit.destinationNumber)
    rows.push(['Numer zakładu przeznaczenia', exit.destinationNumber])
  return rows
}
export function animalPrintDocument(
  data: AnimalPrintData,
  kind: AnimalDocumentKind,
): TDocumentDefinitions {
  const { card } = data,
    { animal, description } = card
  const full = kind === 'full'
  const reference =
    animal.registryNumber || 'Karta ' + animal.animalId.slice(0, 8)
  const title = titles[kind]
  const content: Content[] = [
    { text: title, fontSize: 21, bold: true, margin: [0, 0, 0, 5] },
    {
      text: join(
        data.issuer.name,
        'Stan ewidencji na ' + dayLabel(data.printedOn),
      ),
      margin: [0, 0, 0, 10],
    },
    {
      text: join(animal.name, animal.speciesLabel, reference),
      fontSize: 14,
      bold: true,
    },
  ]
  const identification: Field[] = [
    ['Gatunek', animal.speciesLabel],
    ['Imię', animal.name],
    ['Numer ewidencyjny schroniska', animal.registryNumber],
    ['Aktualny numer czipa', animal.chip || 'Brak numeru w ewidencji'],
    ['Płeć', description?.sex ? sexLabels[description.sex] : undefined],
  ]
  if (description?.bornOn)
    identification.push(['Data urodzenia', on(description.bornOn)])
  else
    identification.push([
      'Wiek oszacowany przez lekarza lub technika',
      join(description?.estimatedAge, on(description?.estimatedOn)),
    ])
  if (full)
    identification.push(
      ['Rasa lub typ rasy', description?.breed],
      ['Umaszczenie', description?.coat],
      ['Znaki szczególne', description?.marks],
    )
  content.push(fields('Identyfikacja zwierzęcia', identification))
  if (full)
    content.push(
      card.photoPreview
        ? { image: card.photoPreview, fit: [250, 175], margin: [0, 7, 0, 8] }
        : {
            text: 'Brak fotografii w ewidencji',
            italics: true,
            margin: [0, 6, 0, 4],
          },
    )
  const events = medicalEvents(data, kind)
  const visitsById = new Map(card.stays.map((s) => [s.id, s]))
  const names = new Map<string, string>()
  for (const [index, visit] of data.visits.entries()) {
    const s = visitsById.get(visit.stayId)!
    const label = stayLabel(s, index)
    names.set(s.id, label)
    const rows: Field[] = [['Kondycja przy przyjęciu', s.condition]]
    if (full) {
      if (s.municipality) rows.push(['Gmina', s.municipality])
      if (s.retention?.sender) {
        rows.push(['Przekazujący', 'Usunięto dane przekazującego po zakończeniu przechowywania'])
      } else {
        rows.push(
          [
            'Przekazujący',
            join(s.senderKind && senderLabels[s.senderKind], s.senderName),
          ],
          [
            'Siedziba i adres przekazującego',
            join(s.senderLocation, s.senderAddress),
          ],
        )
        if (s.arrivalNote) rows.push(['Okoliczności przyjęcia', s.arrivalNote])
      }
      if (s.originEstablishment)
        rows.push(
          ['Miejsce pochodzenia zwierzęcia z innego zakładu', s.originPlace],
          [
            'Numer rejestracyjny lub numer zatwierdzenia zakładu pochodzenia',
            s.originNumber,
          ],
        )
      rows.push(...housingFields(visit.housing, s))
      for (const placement of card.fosterPlacements ?? []) {
        if (placement.stayId !== s.id) continue
        const end = placement.returnedOn
          ? 'Powrót ' + dayLabel(placement.returnedOn)
          : s.endedOn
            ? 'Pobyt zakończony ' + dayLabel(s.endedOn)
            : 'Zwierzę w domu tymczasowym'
        rows.push(['Dom tymczasowy', join('Od ' + dayLabel(placement.startedOn), end)])
        if (s.retention?.foster) {
          rows.push(['Osoba prowadząca dom', 'Usunięto dane osoby prowadzącej dom'])
        } else {
          rows.push(
            ['Osoba prowadząca dom', [placement.caregiverName, placement.caregiverSurname].filter(Boolean).join(' ')],
            ['Adres domu tymczasowego', placement.caregiverAddress],
          )
        }
      }
    }
    rows.push(...careFields(data, visit, s))
    if (full) rows.push(...exitFields(card, s))
    content.push(fields(label, rows))
    if (full) {
      content.push({
        text: 'Opieka podczas pobytu i dokumentacja powiązana z pobytem',
        bold: true,
        margin: [0, 6, 0, 0],
      })
      content.push(
        historyTable(
          events.filter((e) => e.stayId === s.id),
          names,
          false,
        ),
      )
    }
  }
  const additional = full ? events.filter((e) => e.stayId === null) : events
  if (!full || additional.length) {
    content.push({
      text: full
        ? 'Dokumentacja zewnętrzna bez przypisanego pobytu'
        : 'Chronologiczna historia opieki',
      fontSize: 14,
      bold: true,
      margin: [0, 10, 0, 3],
    })
    content.push(historyTable(additional, names, !full))
  }
  return {
    info: { title },
    pageSize: 'A4',
    pageMargins: [40, 40, 40, 46],
    defaultStyle: {
      font: 'Roboto',
      fontSize: 10,
      lineHeight: 1.15,
      color: '#1e3026',
    },
    styles: { section: { fontSize: 13, bold: true, fillColor: '#e9efe9' } },
    content,
    footer: (page, pages) => ({
      columns: [
        { text: title },
        { text: page + ' / ' + pages, width: 'auto', alignment: 'right' },
      ],
      fontSize: 9,
      color: '#526257',
      margin: [40, 12, 40, 0],
    }),
  }
}
export const renderAnimalPrint = (
  data: AnimalPrintData,
  kind: AnimalDocumentKind,
) => renderPdf(animalPrintDocument(data, kind))
