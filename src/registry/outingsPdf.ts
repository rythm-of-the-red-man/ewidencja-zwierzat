import type { TableCell, TDocumentDefinitions } from 'pdfmake/interfaces'
import { outingKindLabel, type OutingEntry } from './outings'
import { renderPdf } from './pdfRenderer'

function day(iso: string) {
  const [year, month, date] = iso.split('-')
  return [date, month, year].join('.')
}

function identityCell(value: string | null, missing: string): TableCell {
  if (!value?.trim()) return { text: missing, italics: true, color: '#47554e' }
  return {
    text: value,
    wordBreak: /\S{12}/u.test(value) ? 'break-all' : 'normal',
  }
}

export function outingsDocument(
  from: string,
  to: string,
  rows: OutingEntry[],
): TDocumentDefinitions {
  const title = 'Rejestr wyjść psów'
  const range = 'od ' + day(from) + ' do ' + day(to) + ' włącznie'
  const headers = [
    'Data wyjścia',
    'Numer ewidencyjny psa',
    'Imię psa',
    'Rodzaj wyjścia',
  ]
  const body: TableCell[][] = [headers.map((text) => ({ text, bold: true }))]
  for (const row of rows) {
    body.push([
      day(row.day),
      identityCell(
        row.registryNumber,
        'Brak numeru\nKarta ' + row.animalId.slice(0, 8),
      ),
      identityCell(row.name, 'Brak imienia'),
      outingKindLabel[row.kind],
    ])
  }
  if (!rows.length) {
    body.push([
      { text: 'Brak wyjść w wybranym okresie.', colSpan: 4 },
      '',
      '',
      '',
    ])
  }
  return {
    info: { title },
    pageSize: 'A4',
    pageMargins: [40, 40, 40, 44],
    defaultStyle: {
      font: 'Roboto',
      fontSize: 10,
      lineHeight: 1.15,
      color: '#192a23',
    },
    content: [
      { text: title, bold: true, fontSize: 21, margin: [0, 0, 0, 5] },
      {
        columns: [
          { text: 'Okres ' + range },
          {
            text: 'Liczba wyjść: ' + rows.length,
            width: 'auto',
            alignment: 'right',
          },
        ],
        margin: [0, 0, 0, 16],
      },
      {
        table: {
          widths: [74, 128, '*', 76],
          headerRows: 1,
          dontBreakRows: true,
          body,
        },
        layout: {
          fillColor: (index) => (index === 0 ? '#e5ece8' : null),
          hLineWidth: () => 0.5,
          hLineColor: () => '#c3cdc7',
          vLineWidth: () => 0,
          paddingLeft: () => 6,
          paddingRight: () => 6,
          paddingTop: () => 5,
          paddingBottom: () => 5,
        },
      },
    ],
    footer: (page, pages) => ({
      columns: [
        { text: title + '  ·  ' + day(from) + ' - ' + day(to) },
        {
          text: 'Strona ' + page + ' z ' + pages,
          width: 'auto',
          alignment: 'right',
        },
      ],
      margin: [40, 12, 40, 0],
      fontSize: 9,
      color: '#47554e',
    }),
  }
}

export function renderOutingsPdf(
  from: string,
  to: string,
  rows: OutingEntry[],
): Promise<string> {
  return renderPdf(outingsDocument(from, to, rows))
}
