import { enableAutoUnmount, flushPromises, mount } from '@vue/test-utils'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { invoke } from '@tauri-apps/api/core'
import App from '../App.vue'
import OutingsView from './OutingsView.vue'
import { dayLabel } from './api'
import type { OutingDog, OutingEntry } from './outings'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))
const renderOutingsPdf = vi.hoisted(() => vi.fn())
vi.mock('./outingsPdf', () => ({ renderOutingsPdf }))
enableAutoUnmount(afterEach)
const rpc = vi.mocked(invoke)
const props = { currentDay: '2026-12-02' }
const first: OutingDog = {
  animalId: 'pies1',
  stayId: 'zamkniety',
  name: 'Figa',
  registryNumber: 'E/157',
  admittedOn: '2026-06-01',
  endedOn: '2026-12-02',
  housing: 'B2',
  inFosterCare: false,
  inQuarantine: false,
  weeklyCount: 1,
}
const second: OutingDog = {
  ...first,
  stayId: 'biezacy',
  admittedOn: '2026-12-02',
  endedOn: null,
  inQuarantine: true,
}
const third: OutingDog = {
  ...second,
  stayId: 'osobny',
  animalId: 'pies3',
  name: 'Supeł',
  registryNumber: null,
}
const row: OutingEntry = {
  id: 'wpis',
  stayId: first.stayId,
  animalId: first.animalId,
  name: first.name,
  registryNumber: null,
  day: '2026-12-01',
  kind: 'walk',
  revision: 3,
}

beforeEach(() => {
  vi.resetAllMocks()
  vi.mocked(renderOutingsPdf).mockResolvedValue('plik-pdf')
})

function openView() {
  return mount(OutingsView, { props })
}
function commandCalls(command: string) {
  return rpc.mock.calls
    .filter(([name]) => name === command)
    .map(([, args]) => args)
}
function confirmDayChange(view: ReturnType<typeof openView>) {
  return view
    .get('dialog')
    .findAll('button')
    .find((button) => button.text() === 'Zmień datę i wyczyść wybór')!
    .trigger('click')
}

it('zapisuje zaznaczone psy mimo filtrowania i odróżnia ich pobyty w dniu zmiany', async ({ onTestFinished }) => {
  vi.stubGlobal('crypto', { getRandomValues: crypto.getRandomValues.bind(crypto) })
  onTestFinished(() => { vi.unstubAllGlobals() })
  let saved = false
  rpc.mockImplementation(async (command) => {
    if (command === 'list_outing_dogs') return [first, second, third]
    if (command === 'save_outing_group' && !saved) {
      saved = true
      return
    }
    throw command
  })
  const view = openView()
  await flushPromises()
  expect(commandCalls('list_outing_dogs')).toEqual([{ day: '2026-12-02' }])
  expect(
    view.get('[data-test="save-group"]').element.matches(':disabled'),
  ).toBe(true)
  expect(view.get('label:has([value="zamkniety"])').text()).toContain(
    dayLabel(first.admittedOn),
  )
  expect(view.get('label:has([value="biezacy"])').text()).toContain(
    dayLabel(second.admittedOn),
  )
  expect(view.get('label:has([value="biezacy"])').text()).toContain(
    'Kwarantanna',
  )
  expect(view.get('label:has([value="osobny"])').text()).toContain(
    'Brak numeru',
  )
  await view.get('input[value="osobny"]').setValue(true)
  await view.get('[name="dogSearch"]').setValue('e/157')
  expect(view.find('input[value="osobny"]').exists()).toBe(false)
  expect(view.get('[data-test="selected-dogs"]').text()).toContain('Supeł')
  await view.get('input[value="biezacy"]').setValue(true)
  expect(
    view.get('input[value="zamkniety"]').element.matches(':disabled'),
  ).toBe(true)
  await view.get('[name="outingKind"]').setValue('run')
  await view.get('[data-test="group-form"]').trigger('submit')
  await flushPromises()
  expect(commandCalls('save_outing_group')).toEqual([
    {
      requestId: expect.any(String),
      day: '2026-12-02',
      kind: 'run',
      stayIds: ['biezacy', 'osobny'],
    },
  ])
  expect(
    view.get('[data-test="save-group"]').element.matches(':disabled'),
  ).toBe(true)
  expect(view.text()).toContain('Zapisano')
})

it('zachowuje identyfikator ponowionego zapisu i nadaje nowy po zatwierdzonej zmianie daty', async () => {
  let attempts = 0
  rpc.mockImplementation(async (command) => {
    if (command === 'list_outing_dogs') return [first]
    if (command === 'save_outing_group' && ++attempts === 1)
      throw 'Przerwano połączenie.'
    return
  })
  const view = openView()
  await flushPromises()
  await view.get('input[value="zamkniety"]').setValue(true)
  await view.get('[data-test="group-form"]').trigger('submit')
  await flushPromises()
  expect(view.get('[role="alert"]').text()).toContain('Przerwano')
  await view.get('[data-test="group-form"]').trigger('submit')
  await flushPromises()
  const attemptsMade = commandCalls('save_outing_group')
  expect(attemptsMade).toHaveLength(2)
  expect(attemptsMade[0]).toEqual(attemptsMade[1])
  await view.get('input[value="zamkniety"]').setValue(true)
  await view.get('[name="outingDay"]').setValue('2026-12-01')
  await confirmDayChange(view)
  await flushPromises()
  expect(
    view.get('[data-test="save-group"]').element.matches(':disabled'),
  ).toBe(true)
  await view.get('input[value="zamkniety"]').setValue(true)
  await view.get('[data-test="group-form"]').trigger('submit')
  expect(commandCalls('save_outing_group')[2]).not.toEqual(attemptsMade[0])
})

it('chroni zaznaczenia i filtr do czasu potwierdzenia zmiany daty', async () => {
  rpc.mockImplementation(async (command, args) => {
    if (command === 'list_outing_dogs')
      return args && 'day' in args && args.day === '2026-12-02' ? [first, third] : [first]
    throw command
  })
  const view = mount(OutingsView, { props, attachTo: document.body })
  await flushPromises()
  const day = view.get<HTMLInputElement>('[name="outingDay"]')
  const search = view.get<HTMLInputElement>('[name="dogSearch"]')
  await view.get('input[value="osobny"]').setValue(true)
  await view.get('input[value="zamkniety"]').setValue(true)
  await search.setValue('Figa')
  await day.setValue('2026-12-01')
  expect(commandCalls('list_outing_dogs')).toEqual([{ day: '2026-12-02' }])
  const dialog = view.get('dialog')
  expect(dialog.text()).toContain('2 psów')
  expect(dialog.text()).toContain(dayLabel('2026-12-01'))
  const keep = dialog
    .findAll('button')
    .find((button) => button.text() === 'Zachowaj datę i wybór')!
  expect(document.activeElement).toBe(keep.element)
  await view.get('[data-test="group-form"]').trigger('submit')
  expect(commandCalls('save_outing_group')).toEqual([])
  await keep.trigger('click')
  expect(day.element.value).toBe('2026-12-02')
  expect(document.activeElement).toBe(day.element)
  expect(search.element.value).toBe('Figa')
  expect(view.get('[data-test="selected-dogs"]').text()).toContain('Wybrane psy (2)')
  expect(view.get('[data-test="selected-dogs"]').text()).toContain('Supeł')
  expect(view.find('dialog').exists()).toBe(false)
  await day.setValue('2026-12-01')
  await view.get('dialog').trigger('keydown', { key: 'Escape' })
  expect(view.find('dialog').exists()).toBe(false)
  expect(view.get('[data-test="selected-dogs"]').text()).toContain('Wybrane psy (2)')
  await day.setValue('2026-12-01')
  await confirmDayChange(view)
  await flushPromises()
  expect(commandCalls('list_outing_dogs')).toEqual([{ day: '2026-12-02' }, { day: '2026-12-01' }])
  expect(view.find('[data-test="selected-dogs"]').exists()).toBe(false)
  expect(view.find('input[value="osobny"]').exists()).toBe(false)
  expect(day.element.value).toBe('2026-12-01')
  expect(search.element.value).toBe('')
  expect(view.get('[data-test="save-group"]').element.matches(':disabled')).toBe(true)
  expect(commandCalls('save_outing_group')).toEqual([])
})

it('zachowuje przygotowany spacer podczas poprawiania pustej lub przyszłej daty', async () => {
  rpc.mockResolvedValue([first])
  const view = openView()
  await flushPromises()
  await view.get('input[value="zamkniety"]').setValue(true)
  const day = view.get('[name="outingDay"]')
  for (const invalid of ['', '2026-12-03']) {
    await day.setValue(invalid)
    expect(view.get('[role="alert"]').text()).toContain('najpóźniej dziś')
    expect(view.find('dialog').exists()).toBe(false)
    await view.get('[data-test="group-form"]').trigger('submit')
    expect(commandCalls('save_outing_group')).toEqual([])
  }
  await day.setValue('2026-12-02')
  expect(commandCalls('list_outing_dogs')).toEqual([{ day: '2026-12-02' }])
  expect(view.get<HTMLInputElement>('input[value="zamkniety"]').element.checked).toBe(true)
})

it('odrzuca spóźnioną listę psów i nie pozwala zapisać wyjścia z przyszłości', async () => {
  let release!: (dogs: OutingDog[]) => void
  rpc.mockImplementation(async (command, args) => {
    if (
      command === 'list_outing_dogs' &&
      args &&
      'day' in args &&
      args.day === props.currentDay
    )
      return new Promise<OutingDog[]>((resolve) => {
        release = resolve
      })
    return [third]
  })
  const view = openView()
  await view.get('[name="outingDay"]').setValue('2026-12-01')
  await flushPromises()
  release([first])
  await flushPromises()
  expect(view.find('input[value="zamkniety"]').exists()).toBe(false)
  expect(view.find('input[value="osobny"]').exists()).toBe(true)
  await view.get('[name="outingDay"]').setValue('2026-12-03')
  await view.get('[data-test="group-form"]').trigger('submit')
  expect(view.find('input[value="osobny"]').exists()).toBe(false)
  expect(commandCalls('save_outing_group')).toEqual([])
})

it('drukuje i zapisuje pustą ewidencję dla wybranego okresu oraz blokuje odwrócone daty', async () => {
  rpc.mockImplementation(async (command) =>
    command === 'save_outings_pdf' ? true : [],
  )
  const view = openView()
  await view.get('[data-test="show-report"]').trigger('click')
  await flushPromises()
  expect(commandCalls('list_outings')).toEqual([
    { from: '2026-12-01', to: '2026-12-02' },
  ])
  await view.get('[name="periodFrom"]').setValue('2026-12-03')
  expect(view.find('[data-test="print-outings"]').exists()).toBe(false)
  await view.get('[name="periodTo"]').setValue('2026-12-03')
  await flushPromises()
  expect(view.text()).toContain('Brak wyjść')
  await view.get('[data-test="print-outings"]').trigger('click')
  await flushPromises()
  expect(renderOutingsPdf).toHaveBeenCalledWith('2026-12-03', '2026-12-03', [])
  expect(commandCalls('preview_outings_pdf')).toEqual([
    { pdfBase64: 'plik-pdf' },
  ])
  await view.get('[data-test="save-outings-pdf"]').trigger('click')
  await flushPromises()
  expect(commandCalls('save_outings_pdf')).toEqual([
    { pdfBase64: 'plik-pdf', from: '2026-12-03', to: '2026-12-03' },
  ])
})

it('koryguje właściwą wersję i unieważnia wyłącznie po potwierdzeniu', async () => {
  let current: OutingEntry | null = { ...row }
  rpc.mockImplementation(async (command, args) => {
    if (command === 'list_outings') return current ? [current] : []
    if (command === 'correct_outing' && args && 'voided' in args)
      current = args.voided
        ? null
        : { ...row, revision: 4, day: '2026-12-02', kind: 'run' }
    return []
  })
  const view = openView()
  await view.get('[data-test="show-report"]').trigger('click')
  await flushPromises()
  expect(view.get('tbody').text()).toContain('Brak numeru')
  await view.get('[data-test="edit-outing"]').trigger('click')
  await view.get('[name="correctedDay"]').setValue('2026-12-02')
  await view.get('[name="correctedKind"]').setValue('run')
  await view.get('[data-test="correction-form"]').trigger('submit')
  await flushPromises()
  expect(commandCalls('correct_outing')).toEqual([
    {
      id: 'wpis',
      expectedRevision: 3,
      day: '2026-12-02',
      kind: 'run',
      voided: false,
    },
  ])
  expect(view.get('tbody').text()).toContain('Wybieg')
  await view.get('[data-test="edit-outing"]').trigger('click')
  await view.get('[data-test="request-void"]').trigger('click')
  expect(commandCalls('correct_outing')).toHaveLength(1)
  await view.get('[data-test="confirm-void"]').trigger('click')
  await flushPromises()
  expect(commandCalls('correct_outing')[1]).toEqual({
    id: 'wpis',
    expectedRevision: 4,
    day: '2026-12-02',
    kind: 'run',
    voided: true,
  })
  expect(view.text()).toContain('Brak wyjść')
})

it('blokuje nawigację i podwójny zapis grupy do chwili otrzymania odpowiedzi', async () => {
  let complete!: () => void
  rpc.mockImplementation(async (command) => {
    if (command === 'list_outing_dogs')
      return [{ ...third, exceptionReasons: ['vet'] }]
    if (command === 'save_outing_group')
      return new Promise<void>((resolve) => {
        complete = resolve
      })
    throw command
  })
  const view = openView()
  await flushPromises()
  const label = view.get('label:has([value="osobny"])')
  expect(label.text()).toContain('Wyjścia w tygodniu · 1')
  expect(label.text()).toContain('zalecone przez lekarza')
  await view.get('input[value="osobny"]').setValue(true)
  await view.get('[data-test="group-form"]').trigger('submit')
  await view.get('[data-test="group-form"]').trigger('submit')
  expect(view.emitted('busy')).toEqual([[true]])
  expect(
    view.get('[data-test="show-report"]').element.matches(':disabled'),
  ).toBe(true)
  expect(view.get('[name="outingDay"]').element.matches(':disabled')).toBe(true)
  expect(commandCalls('save_outing_group')).toHaveLength(1)
  complete()
  await flushPromises()
  expect(view.emitted('busy')).toEqual([[true], [false]])
})

it('blokuje wydruk po błędzie odczytu i ignoruje spóźnione wpisy ze starego okresu', async () => {
  let release!: (entries: OutingEntry[]) => void
  let offline = true
  rpc.mockImplementation(async (command, args) => {
    if (command !== 'list_outings') return []
    if (args && 'from' in args && args.from === '2026-12-01')
      return new Promise<OutingEntry[]>((resolve) => {
        release = resolve
      })
    if (offline) throw 'Brak dostępu do bazy.'
    return []
  })
  const view = openView()
  await view.get('[data-test="show-report"]').trigger('click')
  await view.get('[name="periodFrom"]').setValue('2026-12-02')
  await flushPromises()
  release([row])
  await flushPromises()
  expect(view.get('[role="alert"]').text()).toContain('Brak dostępu')
  expect(view.find('tbody').exists()).toBe(false)
  expect(view.find('[data-test="print-outings"]').exists()).toBe(false)
  expect(renderOutingsPdf).not.toHaveBeenCalled()
  offline = false
  await view
    .get('.report-tools')
    .findAll('button')
    .find((button) => button.text().includes('Ponów'))!
    .trigger('click')
  await flushPromises()
  expect(
    view.get('[data-test="print-outings"]').element.matches(':disabled'),
  ).toBe(false)
})

it('po północy aktualizuje domyślną datę i zachowuje datę przygotowanej grupy', async () => {
  rpc.mockImplementation(async () => [third])
  const view = openView()
  await flushPromises()
  await view.setProps({ currentDay: '2026-12-03' })
  await flushPromises()
  const date = view.get<HTMLInputElement>('[name="outingDay"]')
  expect(date.element.value).toBe('2026-12-03')
  await view.get('input[value="osobny"]').setValue(true)
  await view.setProps({ currentDay: '2026-12-04' })
  await flushPromises()
  expect(date.element.value).toBe('2026-12-03')
  expect(
    view.get<HTMLInputElement>('input[value="osobny"]').element.checked,
  ).toBe(true)
  expect(view.get('label:has([value="osobny"])').text()).toContain(
    'z karty pobytu',
  )
  await date.setValue('2026-12-01')
  await confirmDayChange(view)
  await view.setProps({ currentDay: '2026-12-05' })
  await flushPromises()
  expect(date.element.value).toBe('2026-12-01')
})

it('stronicuje widok i drukuje cały okres również po przejściu na drugą stronę', async () => {
  let records = Array.from({ length: 51 }, (_, index) => ({
    ...row,
    id: 'wpis-' + (index + 1),
    name: 'Pies numer ' + (index + 1),
  }))
  rpc.mockImplementation(async (command, args) => {
    if (command === 'list_outings') return records
    if (command === 'correct_outing' && args && 'voided' in args)
      records = args.voided
        ? records.filter((entry) => entry.id !== args.id)
        : records.map((entry) =>
            entry.id === args.id
              ? { ...entry, kind: 'run', revision: 4 }
              : entry,
          )
    return []
  })
  const view = openView()
  await view.get('[data-test="show-report"]').trigger('click')
  await flushPromises()
  expect(view.findAll('tbody tr')).toHaveLength(50)
  expect(
    view.get('[data-test="previous-page"]').element.matches(':disabled'),
  ).toBe(true)
  await view.get('[data-test="next-page"]').trigger('click')
  expect(view.findAll('tbody tr')).toHaveLength(1)
  const pdfScope = view.get('[data-test="pdf-scope"]')
  expect(pdfScope.text()).toContain(dayLabel('2026-12-01'))
  expect(pdfScope.text()).toContain(dayLabel('2026-12-02'))
  expect(pdfScope.text()).toContain('Liczba wpisów w dokumencie: 51')
  expect(view.get('tbody').text()).toContain('Pies numer 51')
  expect(view.get('[data-test="next-page"]').element.matches(':disabled')).toBe(
    true,
  )
  await view.get('[data-test="print-outings"]').trigger('click')
  await flushPromises()
  expect(renderOutingsPdf).toHaveBeenCalledWith(
    '2026-12-01',
    '2026-12-02',
    records,
  )
  await view.get('[data-test="edit-outing"]').trigger('click')
  await view.get('[name="correctedKind"]').setValue('run')
  await view.get('[data-test="correction-form"]').trigger('submit')
  await flushPromises()
  expect(view.get('tbody').text()).toContain('Wybieg')
  expect(view.findAll('tbody tr')).toHaveLength(1)
  await view.get('[name="periodTo"]').setValue('2026-12-01')
  await flushPromises()
  expect(
    view.get('[data-test="previous-page"]').element.matches(':disabled'),
  ).toBe(true)
  await view.get('[data-test="next-page"]').trigger('click')
  await view.get('[data-test="edit-outing"]').trigger('click')
  await view.get('[data-test="request-void"]').trigger('click')
  await view.get('[data-test="confirm-void"]').trigger('click')
  await flushPromises()
  expect(view.findAll('tbody tr')).toHaveLength(50)
  expect(view.find('[data-test="next-page"]').exists()).toBe(false)
})

it('po powrocie zachowuje datę szkicu i wybrane psy oraz wskazuje niedostępne już pobyty', async () => {
  let dogs = [first, third]
  rpc.mockImplementation(async (command) => command === 'list_outing_dogs' ? dogs : [])
  const view = openView()
  await flushPromises()
  await view.get('input[value="osobny"]').setValue(true)
  await view.get('input[value="zamkniety"]').setValue(true)
  await view.get('[name="outingKind"]').setValue('run')
  await view.setProps({ active: false, currentDay: '2026-12-03' })
  dogs = [third]
  await view.setProps({ active: true })
  await flushPromises()
  expect(view.get<HTMLInputElement>('[name="outingDay"]').element.value).toBe('2026-12-02')
  expect(view.get('[data-test="selected-dogs"]').text()).toContain('Supeł')
  expect(view.get('[name="outingKind"]').element).toHaveProperty('value', 'run')
  expect(view.get('[data-test="unavailable-dogs"]').text()).toContain('Figa')
  expect(view.get('[data-test="unavailable-dogs"]').text()).toContain(dayLabel('2026-12-02'))
  await view.get('[data-test="clear-draft"]').trigger('click')
  await flushPromises()
  expect(view.find('[data-test="selected-dogs"]').exists()).toBe(false)
  expect(view.get<HTMLInputElement>('[name="outingDay"]').element.value).toBe('2026-12-03')
})

it('zachowuje szkic po zmianie działu i zeruje go po zastąpieniu ewidencji', async () => {
  rpc.mockImplementation(async command => command === 'list_outing_dogs' ? [first, third] : [])
  const view = mount(App, { global: { stubs: { DataTransfer: true } } })
  await view.get('[data-test=open-outings]').trigger('click')
  await flushPromises()
  await view.get('input[value=osobny]').setValue(true)
  await view.get('[name=outingKind]').setValue('run')
  await view.get('[name=dogSearch]').setValue('Supeł')
  const day = view.get<HTMLInputElement>('[name=outingDay]').element.value
  await view.get('[data-test=open-list]').trigger('click')
  expect(view.get('h1').text()).toBe('Kartoteka')
  await view.get('[data-test=open-outings]').trigger('click')
  await flushPromises()
  expect(view.get<HTMLInputElement>('[name=outingDay]').element.value).toBe(day)
  expect(view.get<HTMLSelectElement>('[name=outingKind]').element.value).toBe('run')
  expect(view.get<HTMLInputElement>('[name=dogSearch]').element.value).toBe('Supeł')
  expect(view.get<HTMLInputElement>('input[value=osobny]').element.checked).toBe(true)
  await view.get('[data-test=open-settings]').trigger('click')
  await view.get('[data-test=open-transfer]').trigger('click')
  view.getComponent({ name: 'DataTransfer' }).vm.$emit('imported')
  await flushPromises()
  await view.get('[data-test=open-outings]').trigger('click')
  await flushPromises()
  expect(view.get<HTMLSelectElement>('[name=outingKind]').element.value).toBe('walk')
  expect(view.get<HTMLInputElement>('[name=dogSearch]').element.value).toBe('')
  expect(view.get<HTMLInputElement>('input[value=osobny]').element.checked).toBe(false)
  expect(view.find('[data-test=selected-dogs]').exists()).toBe(false)
})

it('pozwala odejść od rozpoczętej korekty i wrócić do wpisanych danych', async () => {
  rpc.mockImplementation(async command => command === 'list_outings' ? [row] : [])
  const view = mount(App)
  await view.get('[data-test=open-outings]').trigger('click')
  await view.get('[data-test=show-report]').trigger('click')
  await flushPromises()
  await view.get('[data-test=edit-outing]').trigger('click')
  await view.get('[name=correctedKind]').setValue('run')
  const list = view.get('[data-test=open-list]')
  expect(list.attributes('disabled')).toBeUndefined()
  await list.trigger('click')
  expect(view.get('h1').text()).toBe('Kartoteka')
  await view.get('[data-test=open-outings]').trigger('click')
  await flushPromises()
  expect(view.get('[data-test=correction-form]').isVisible()).toBe(true)
  expect(view.get<HTMLSelectElement>('[name=correctedKind]').element.value).toBe('run')
})

it('rozróżnia psy o tym samym imieniu bez numerów ewidencyjnych', async () => {
  rpc.mockImplementation(async (command) => {
    const dogs = [
      { ...third, animalId: 'aa001122-1234', stayId: 'a', name: 'Burek' },
      { ...third, animalId: 'bb112233-5678', stayId: 'b', name: 'Burek' },
    ]
    if (command === 'list_outing_dogs') return dogs
    return dogs.map((dog) => ({ ...row, ...dog, id: dog.stayId }))
  })
  const view = openView()
  await flushPromises()
  expect(view.get('label:has([value="a"])').text()).toContain(
    'Burek · karta aa001122',
  )
  expect(view.get('label:has([value="b"])').text()).toContain(
    'Burek · karta bb112233',
  )
  await view.get('input[value="b"]').setValue(true)
  expect(view.get('[data-test="selected-dogs"]').text()).toContain(
    'Burek · karta bb112233',
  )
  await view.get('[data-test="show-report"]').trigger('click')
  await flushPromises()
  expect(view.get('tbody').text()).toContain('Burek · karta aa001122')
  expect(view.get('tbody').text()).toContain('Burek · karta bb112233')
})

it('pokazuje miejsce psa w wybranym dniu i pozwala zapisać jego spacer podczas powierzenia', async () => {
  const dog = { ...first, endedOn: null, housing: 'K-12', inQuarantine: true }
  rpc.mockImplementation(async (command, args) => {
    if (command === 'list_outing_dogs' && args && 'day' in args) {
      return [{ ...dog, inFosterCare: args.day === '2026-12-01' }]
    }
  })
  const view = openView()
  await flushPromises()
  const choice = 'label:has([value="zamkniety"])'
  expect(view.get(choice).text()).toContain('Miejsce K-12')
  await view.get('[name=outingDay]').setValue('2026-12-01')
  await flushPromises()
  expect(view.get(choice).text()).toContain('W domu tymczasowym')
  expect(view.get(choice).text()).not.toContain('K-12')
  expect(view.get(choice).text()).toContain('Kwarantanna')
  expect(view.get(choice).text()).toContain('Wyjścia w tygodniu · 1')
  const search = view.get('[name=dogSearch]')
  await search.setValue('K-12')
  expect(view.find(choice).exists()).toBe(false)
  await search.setValue('tymczasow')
  await view.get('input[value=zamkniety]').setValue(true)
  await view.get('[data-test=group-form]').trigger('submit')
  await flushPromises()
  expect(commandCalls('save_outing_group')).toEqual([{ requestId: expect.any(String), day: '2026-12-01', kind: 'walk', stayIds: [first.stayId] }])
})
