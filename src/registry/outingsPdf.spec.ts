// @vitest-environment node
import { expect, it } from 'vitest'
import type { OutingEntry } from './outings'
import { outingsDocument, renderOutingsPdf } from './outingsPdf'

const first: OutingEntry = {
  id: 'private-entry',
  stayId: 'private-stay',
  animalId: 'private-animal',
  registryNumber: 'P/009/2026',
  name: 'Łapka',
  day: '2026-03-01',
  kind: 'walk',
  revision: 1,
}

it('drukuje obie daty zakresu, rzeczywiste daty wyjść i numer z ewidencji psa', () => {
  const second: OutingEntry = {
    ...first,
    id: 'second-entry',
    animalId: '51eded66-f5b7-40f3-b73f-c03c0ad7b66a',
    day: '2026-03-31',
    kind: 'run',
    registryNumber: null,
    name: null,
  }
  const doc = outingsDocument('2026-03-01', '2026-03-31', [first, second])
  expect(JSON.stringify(doc.content)).toContain(
    'od 01.03.2026 do 31.03.2026 włącznie',
  )
  expect(doc.content).toMatchObject([
    expect.anything(),
    expect.anything(),
    {
      table: {
        headerRows: 1,
        body: [
          expect.any(Array),
          ['01.03.2026', { text: 'P/009/2026' }, { text: 'Łapka' }, 'Spacer'],
          [
            '31.03.2026',
            { text: 'Brak numeru\nKarta 51eded66' },
            { text: 'Brak imienia' },
            'Wybieg',
          ],
        ],
      },
    },
  ])
})

it('drukuje pusty okres na jednej stronie z informacją o braku wpisów', async () => {
  const from = '2026-03-01'
  const doc = outingsDocument(from, from, [])
  expect(JSON.stringify(doc.content)).toContain(
    'Brak wyjść w wybranym okresie.',
  )
  const pdf = Buffer.from(await renderOutingsPdf(from, from, []), 'base64')
  expect(pdf.toString('latin1').match(/\/Type \/Page\b/g)).toHaveLength(1)
})

it('drukuje długą listę z długimi numerami na kolejnych stronach A4', async () => {
  const entries = Array.from({ length: 95 }, (_, i) => ({
    ...first,
    id: 'entry-' + i,
    registryNumber: 'P/' + '1234567890'.repeat(7) + i,
  }))
  const pdf = Buffer.from(
    await renderOutingsPdf(first.day, first.day, entries),
    'base64',
  )
  const contents = pdf.toString('latin1')
  expect(contents.startsWith('%PDF-')).toBe(true)
  expect(contents.trimEnd().endsWith('%%EOF')).toBe(true)
  expect(contents.match(/\/Type \/Page\b/g)!.length).toBeGreaterThan(1)
})
