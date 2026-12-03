// @vitest-environment node
import { expect, it } from 'vitest'
import { renderDischargePdf } from './dischargePdf'

it('tworzy offline plik PDF z długim polskim opisem na kilku stronach', async () => {
  const values = Array.from({ length: 60 }, (_, i) => ({
    label: 'Badanie ' + (i + 1),
    value: 'Zażółć gęślą jaźń. Żuchwa bez zmian. '.repeat(5),
  }))
  const pdf = Buffer.from(
    await renderDischargePdf(
      {
        formatVersion: 1,
        missing: [],
        sections: [{ title: 'Badania i zabiegi', rows: values }],
      },
      2,
    ),
    'base64',
  )
  const contents = pdf.toString('latin1')
  expect(contents.startsWith('%PDF-')).toBe(true)
  expect(contents.trimEnd().endsWith('%%EOF')).toBe(true)
  expect(contents.match(/\/Type \/Page\b/g)!.length).toBeGreaterThan(1)
})
