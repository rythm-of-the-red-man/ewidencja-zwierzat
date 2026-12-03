import { flushPromises, mount } from '@vue/test-utils'
import { beforeEach, expect, it, vi } from 'vitest'
import AdmissionForm from './AdmissionForm.vue'
import HelpField from './HelpField.vue'
import { readFileSync } from 'node:fs'
import { invoke } from '@tauri-apps/api/core'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))
const call = vi.mocked(invoke)
beforeEach(() => {
  call.mockReset()
})

it('zapewnia cel 44 × 44 px i oddaje fokus po zamknięciu pomocy', async () => {
  const styles = document.createElement('style')
  styles.textContent = readFileSync('src/style.css', 'utf8')
  document.head.appendChild(styles)
  const view = mount(HelpField, {
    props: { label: 'Gatunek', topic: 'species' },
    attachTo: document.body,
  })
  try {
    const trigger = view.get<HTMLButtonElement>('button')
    const size = getComputedStyle(trigger.element)
    expect(parseFloat(size.width)).toBeGreaterThanOrEqual(44)
    expect(parseFloat(size.height)).toBeGreaterThanOrEqual(44)
    const symbol = getComputedStyle(trigger.get('.help-symbol').element)
    expect(parseFloat(symbol.width)).toBe(18)
    expect(parseFloat(symbol.height)).toBe(18)
    expect(size.borderTopWidth).toBe('0px')
    for (const closeWith of ['click', 'Escape']) {
      await trigger.trigger('click')
      const link = view.get<HTMLAnchorElement>('a')
      link.element.focus()
      if (closeWith === 'click') await trigger.trigger('click')
      else await link.trigger('keydown', { key: 'Escape' })
      expect(trigger.attributes('aria-expanded')).toBe('false')
      expect(document.activeElement).toBe(trigger.element)
    }
  } finally {
    view.unmount()
    styles.remove()
  }
})

it('przypisuje przyciski pomocy do właściwych pól i przepisów', async () => {
  const view = mount(AdmissionForm)
  for (const summary of view.findAll('details.intake-section:not([open]) > summary'))
    await summary.trigger('click')
  await view.get('[name=species]').setValue('cat')
  await view.get('[name=senderKind]').setValue('organization')
  const required = {
    age: '§ 11 pkt 1 lit. c',
    sex: '§ 11 pkt 1 lit. e',
    breed: '§ 11 pkt 1 lit. f',
    coat: '§ 11 pkt 1 lit. g',
    marks: '§ 11 pkt 1 lit. h',
    registryNumber: '§ 11 pkt 1 lit. i',
    chip: '§ 11 pkt 1 lit. j',
    housing: '§ 11 pkt 8',
    condition: '§ 11 pkt 2',
    senderKind: '§ 11 pkt 3',
    senderName: '§ 11 pkt 3',
    senderLocation: '§ 11 pkt 3',
    senderAddress: '§ 11 pkt 3',
  }
  for (const label of ['Gatunek', 'Imię', 'Data przyjęcia']) {
    expect(view.find('button[aria-label="Pomoc: ' + label + '"]').exists()).toBe(false)
  }
  const date = view.get('[name=admittedOn]')
  const hint = date.attributes('aria-describedby')
  expect(view.get('[id="' + hint + '"]').text()).toBe('Wpisz dzień, w którym zwierzę trafiło do schroniska.')
  const dateHelp = view.findAll('button').find((b) => b.text() === 'Jak ustalić datę przyjęcia?')!
  await dateHelp.trigger('click')
  const panel = view.get('[id="' + dateHelp.attributes('aria-controls') + '"]')
  expect(panel.text()).toContain('§ 11 pkt 3')
  expect(date.attributes('aria-describedby')?.split(' ')).toEqual([hint, panel.attributes('id')])
  await panel.get('a').trigger('keydown', { key: 'Escape' })
  expect(dateHelp.attributes('aria-expanded')).toBe('false')
  for (const [name, cite] of Object.entries(required)) {
    const input = view.get('[name="' + name + '"]')
    const label = view.get('label[for="' + input.attributes('id') + '"]')
    const toggle = view.get('button[aria-label="Pomoc: ' + label.text() + '"]')
    expect(toggle.attributes('aria-expanded')).toBe('false')
    await toggle.trigger('click')
    const panel = view.get('[id="' + toggle.attributes('aria-controls') + '"]')
    expect(panel.isVisible()).toBe(true)
    expect(panel.text()).toContain(cite)
    expect(panel.text()).toContain('Dz.U. 2026 poz. 154')
    expect(input.attributes('aria-describedby')).toBe(panel.attributes('id'))
    await toggle.trigger('keydown', { key: 'Escape' })
    expect(toggle.attributes('aria-expanded')).toBe('false')
  }
  expect(call).not.toHaveBeenCalled()
})

it('wyjaśnia pola pomocnicze oraz zakres przepisów po zmianie gatunku', async () => {
  const view = mount(AdmissionForm)
  for (const summary of view.findAll('details.intake-section:not([open]) > summary'))
    await summary.trigger('click')
  const toggle = view.get('button[aria-label="Pomoc: Numer ewidencyjny"]')
  await toggle.trigger('click')
  const panel = view.get('[id="' + toggle.attributes('aria-controls') + '"]')
  expect(panel.text()).toContain('psów i kotów')
  await view.get('[name=species]').setValue('other')
  expect(panel.text()).not.toContain('§ 11')
  expect(panel.text()).toContain('innego gatunku')
  for (const name of ['municipality', 'arrivalNote', 'speciesName']) {
    const input = view.get('[name="' + name + '"]')
    const label = view.get('label[for="' + input.attributes('id') + '"]')
    const button = view.get('button[aria-label="Pomoc: ' + label.text() + '"]')
    await button.trigger('click')
    const help = view.get('[id="' + button.attributes('aria-controls') + '"]')
    expect(help.text()).toContain('Pole pomocnicze')
    expect(help.text()).not.toContain('§ 11')
  }
  expect(view.find('[name=captureConfirmed]').exists()).toBe(false)
})

it('odróżnia dane osoby prywatnej i otwiera oficjalny tekst dopiero na żądanie', async () => {
  const view = mount(AdmissionForm)
  for (const summary of view.findAll('details.intake-section:not([open]) > summary'))
    await summary.trigger('click')
  await view.get('[name=species]').setValue('dog')
  await view.get('[name=senderKind]').setValue('person')
  const toggle = view.get('button[aria-label="Pomoc: Imię i nazwisko"]')
  await toggle.trigger('click')
  const panel = view.get('[id="' + toggle.attributes('aria-controls') + '"]')
  expect(panel.text()).toContain('osoby prywatnej')
  expect(call).not.toHaveBeenCalled()
  call.mockRejectedValueOnce('Nie udało się otworzyć źródła.')
  await panel.get('a').trigger('click')
  await flushPromises()
  expect(call).toHaveBeenCalledWith('open_shelter_regulation')
  expect(panel.get('[role=alert]').text()).toContain('Nie udało się')
})

it('podaje podstawę unijną przy obu polach zakładu pochodzenia także dla innego gatunku', async () => {
  const view = mount(AdmissionForm)
  await view.get('[name=species]').setValue('other')
  await view.get('[name=originEstablishment]').setValue(true)
  for (const [field, regulation, article] of [
    ['originPlace', '2016/429', 'art. 102 ust. 1 lit. b'],
    ['originNumber', '2019/2035', 'art. 22 lit. b'],
  ]) {
    const input = view.get('[name=' + field + ']')
    const label = view.get('label[for="' + input.attributes('id') + '"]')
    await view.get('button[aria-label="Pomoc: ' + label.text() + '"]').trigger('click')
    const panel = view.get('[id="' + input.attributes('aria-describedby') + '"]')
    expect(panel.text()).toContain(article)
    expect(panel.text()).toContain(regulation)
    expect(panel.text()).not.toContain('Dla psów i kotów')
    expect(panel.get('a').attributes('href')).toContain('eur-lex.europa.eu')
    await panel.get('a').trigger('click')
    expect(call).toHaveBeenLastCalledWith('open_shelter_regulation', {
      regulation,
    })
  }
})

it('zachowuje zakres gatunkowy także przy uzupełnianiu istniejącej karty', async () => {
  const { default: AnimalCard } = await import('./AnimalCard.vue')
  const view = mount(AnimalCard, {
    props: {
      card: {
        animal: {
          animalId: 'r1',
          name: null,
          species: 'other',
          speciesLabel: 'królik',
          chip: null,
          registryNumber: null,
          currentStayId: 's1',
          missingPhoto: null,
        },
        photoPreview: null,
        stays: [
          {
            id: 's1',
            admittedOn: '2024-08-02',
            endedOn: null,
            housing: null,
            condition: null,
            senderName: null,
            senderKind: 'unknown',
            senderAddress: null,
            senderLocation: null,
            arrivalNote: null,
            municipality: null,
          },
        ],
      },
    },
  })
  await view
    .findAll('button')
    .find((button) => button.text() === 'Uzupełnij imię i numer')!
    .trigger('click')
  await view.get('[data-test=edit-handover]').trigger('click')
  for (const label of [
    'Numer ewidencyjny',
    'Kto przekazał zwierzę do schroniska?',
    'Fotografia zwierzęcia',
  ]) {
    const button = view.get('button[aria-label="Pomoc: ' + label + '"]')
    await button.trigger('click')
    const panel = view.get('[id="' + button.attributes('aria-controls') + '"]')
    expect(panel.text()).toContain('innego gatunku')
    expect(panel.find('a').exists()).toBe(false)
  }
})
