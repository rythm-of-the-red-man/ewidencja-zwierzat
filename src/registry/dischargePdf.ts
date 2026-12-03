import type {
  Content,
  TableCell,
  TDocumentDefinitions,
} from 'pdfmake/interfaces'
import type { DischargeDocument } from './discharge'
import { renderPdf } from './pdfRenderer'

export async function renderDischargePdf(
  document: DischargeDocument,
  version: number,
) {
  if (document.formatVersion !== 1) throw 'Nieobsługiwany format wypisu.'
  const sections: Content[] = document.sections.map(
    ({ title, rows }, index) => ({
      table: {
        widths: [145, '*'],
        headerRows: 1,
        body: [
          [{ text: title, style: 'section', colSpan: 2 }, ''],
          ...rows.map(({ label, value }): TableCell[] => [
            { text: label, color: '#424d49' },
            {
              text: value,
              wordBreak: /\S{38}/u.test(value) ? 'break-all' : 'normal',
            },
          ]),
        ],
      },
      layout: {
        hLineWidth: () => 0.4,
        hLineColor: () => '#cbd2cf',
        vLineWidth: () => 0,
        paddingLeft: () => 5,
        paddingRight: () => 5,
        paddingTop: () => 5,
        paddingBottom: () => 5,
      },
      margin: [0, index === 0 ? 0 : 14, 0, 0],
    }),
  )
  const definition: TDocumentDefinitions = {
    info: { title: 'Wypis z dokumentacji zwierzęcia' },
    pageSize: 'A4',
    pageMargins: [44, 44, 44, 48],
    defaultStyle: {
      font: 'Roboto',
      fontSize: 10,
      lineHeight: 1.2,
      color: '#192a23',
    },
    styles: { section: { fontSize: 13, bold: true, fillColor: '#eef3ef' } },
    content: [
      { text: 'Wypis z dokumentacji zwierzęcia', fontSize: 20, bold: true },
      { text: 'Wersja ' + version, margin: [0, 4, 0, 16] },
      ...sections,
    ],
    footer: (page, pages) => ({
      text: 'Wypis · wersja ' + version + '    |    ' + page + ' / ' + pages,
      fontSize: 9,
      color: '#47554e',
      alignment: 'right',
      margin: [44, 12, 44, 0],
    }),
  }
  return renderPdf(definition)
}
