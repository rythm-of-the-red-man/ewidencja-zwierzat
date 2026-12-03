import { enableAutoUnmount, flushPromises, mount } from '@vue/test-utils'
import { invoke } from '@tauri-apps/api/core'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import PaperDischarge from './PaperDischarge.vue'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))
enableAutoUnmount(afterEach)
const rpc = vi.mocked(invoke)
beforeEach(() => vi.resetAllMocks())

const stay = { stayId: 'stary', endedOn: '2024-06-01' }
const first = {
  id: 'pierwszy',
  handedOn: null,
  recordedOn: '2024-06-03',
  note: 'Oryginał w teczce.',
  scans: [
    { id: 'str1', name: 'strona 1.jpg', format: 'jpeg' },
    { id: 'str2', name: 'strona 2.png', format: 'png' },
  ],
}
const second = {
  id: 'drugi',
  handedOn: '2024-06-05',
  recordedOn: '2024-06-07',
  note: null,
  scans: [{ id: 'pdf', name: 'podpisany.pdf', format: 'pdf' }],
}

it('pobiera historię dopiero po otwarciu, a datę przekazania podaje pracownik', async () => {
  rpc.mockResolvedValue([])
  const view = mount(PaperDischarge, { props: stay })
  expect(rpc).not.toHaveBeenCalled()
  await view.get('[data-test="toggle-paper-discharge"]').trigger('click')
  await flushPromises()
  expect(rpc).toHaveBeenCalledExactlyOnceWith('list_paper_discharges', {
    stayId: 'stary',
  })
  expect(view.text()).toContain('Brak wpisu o przekazaniu papierowego wypisu')
  expect(view.find('form').exists()).toBe(false)
  await view.get('[data-test=add-paper-discharge]').trigger('click')
  const day = view.get<HTMLInputElement>('[name="handedOn"]')
  expect(day.element.value).toBe('')
  expect(
    view.get<HTMLInputElement>('[name="unknownDate"]').element.checked,
  ).toBe(false)
  await view.get('form').trigger('submit')
  expect(view.get('[role="alert"]').text()).toContain('dat')
  await day.setValue('2024-05-30')
  await view.get('form').trigger('submit')
  expect(rpc).toHaveBeenCalledTimes(1)
})

it('zachowuje datę i identyfikator po anulowaniu wyboru plików; kolejny wypis dostaje nowy identyfikator', async ({ onTestFinished }) => {
  vi.stubGlobal('crypto', { getRandomValues: crypto.getRandomValues.bind(crypto) })
  onTestFinished(() => { vi.unstubAllGlobals() })
  let records: object[] = []
  let chooseCount = 0
  rpc.mockImplementation(async (command, args) => {
    if (command === 'list_paper_discharges') return records
    if (command === 'record_paper_discharge' && args && 'id' in args) {
      if (++chooseCount === 1) return false
      records = [{ ...second, id: args.id }]
      return true
    }
    throw Error(command)
  })
  const view = mount(PaperDischarge, { props: { ...stay, open: true } })
  await flushPromises()
  await view.get('[data-test=add-paper-discharge]').trigger('click')
  await view.get('[name="handedOn"]').setValue('2024-06-05')
  await view.get('form').trigger('submit')
  await flushPromises()
  expect(view.get<HTMLInputElement>('[name="handedOn"]').element.value).toBe(
    '2024-06-05',
  )
  expect(view.emitted('saved')).toBeUndefined()
  const recordCalls = () =>
    rpc.mock.calls
      .filter(([cmd]) => cmd === 'record_paper_discharge')
      .map(([, args]) => args)
  const previous = recordCalls()[0]
  expect(previous).toEqual({
    stayId: 'stary',
    id: expect.any(String),
    handedOn: '2024-06-05',
    chooseScans: true,
    note: null,
  })
  await view.get('form').trigger('submit')
  await flushPromises()
  expect(recordCalls()[1]).toEqual(previous)
  expect(view.text()).toContain('podpisany.pdf')
  expect(view.emitted('saved')).toHaveLength(1)

  await view.get('[data-test="add-paper-discharge"]').trigger('click')
  expect(view.get<HTMLInputElement>('[name="handedOn"]').element.value).toBe('')
  await view.get('[name="unknownDate"]').setValue(true)
  await view.get('[name="scanLater"]').setValue(true)
  await view
    .get('[name="paperNote"]')
    .setValue('  Do zeskanowania w archiwum.  ')
  await view.get('form').trigger('submit')
  await flushPromises()
  expect(recordCalls()[2]).toEqual({
    stayId: 'stary',
    id: expect.any(String),
    handedOn: null,
    chooseScans: false,
    note: 'Do zeskanowania w archiwum.',
  })
  expect(recordCalls()[2]).not.toMatchObject({
    id: (previous as { id: string }).id,
  })
  expect(view.emitted('saved')).toHaveLength(2)
})

it('uzupełnia brakującą datę i dołącza pliki do wskazanego wypisu', async () => {
  let rows: object[] = [second, { ...first, scans: [] }]
  let attachCount = 0
  rpc.mockImplementation(async (command) => {
    if (command === 'list_paper_discharges') return rows
    if (command === 'set_paper_discharge_date') {
      rows = [second, { ...first, handedOn: '2024-06-02', scans: [] }]
      return
    }
    if (command === 'attach_paper_scans') {
      if (++attachCount === 1) return false
      rows = [second, { ...first, handedOn: '2024-06-02' }]
      return true
    }
    throw Error(command)
  })
  const view = mount(PaperDischarge, {
    props: { ...stay, open: true, focusId: first.id },
  })
  await flushPromises()
  expect(view.text()).toContain('Oryginał w teczce.')
  const date = view.get<HTMLInputElement>('[name="missingHandedOn"]')
  expect(date.element.value).toBe('')
  expect(date.attributes('max')).toBe('2024-06-03')
  await date.setValue('2024-06-04')
  await view.get('form').trigger('submit')
  expect(rpc).not.toHaveBeenCalledWith(
    'set_paper_discharge_date',
    expect.anything(),
  )
  await date.setValue('2024-06-02')
  await view.get('form').trigger('submit')
  await flushPromises()
  expect(rpc).toHaveBeenCalledWith('set_paper_discharge_date', {
    stayId: 'stary',
    id: 'pierwszy',
    handedOn: '2024-06-02',
  })
  expect(view.find('[name="missingHandedOn"]').exists()).toBe(false)
  await view.get('[data-test="attach-paper-scans"]').trigger('click')
  await flushPromises()
  expect(view.emitted('saved')).toHaveLength(1)
  await view.get('[data-test="attach-paper-scans"]').trigger('click')
  await flushPromises()
  expect(rpc).toHaveBeenCalledWith('attach_paper_scans', {
    stayId: 'stary',
    id: 'pierwszy',
  })
  expect(view.text()).toContain('strona 2.png')
  expect(view.emitted('saved')).toHaveLength(2)
})

it('otwiera i eksportuje wybrany oryginalny plik także w archiwum, a pustą sekcję ukrywa', async () => {
  rpc.mockImplementation(async (command, args) => {
    if (command === 'list_paper_discharges')
      return args && 'stayId' in args && args.stayId === 'stary'
        ? [second, first]
        : []
    if (command === 'open_paper_scan')
      throw 'Brak programu do otwierania pliku.'
    if (command === 'save_paper_scan') return false
    throw Error(command)
  })
  const view = mount(PaperDischarge, {
    props: { ...stay, open: true, archivedOnly: true },
  })
  await flushPromises()
  expect(view.find('form').exists()).toBe(false)
  expect(view.find('[data-test="add-paper-discharge"]').exists()).toBe(false)
  await view.get('select').setValue(first.id)
  expect(view.find('form').exists()).toBe(false)
  expect(view.find('[data-test="attach-paper-scans"]').exists()).toBe(false)
  await view.get('[aria-label="Otwórz skan strona 2.png"]').trigger('click')
  await flushPromises()
  expect(view.get('[role="alert"]').text()).toContain('Brak programu')
  await view
    .get('[aria-label="Zapisz kopię skanu strona 2.png"]')
    .trigger('click')
  await flushPromises()
  const file = { stayId: 'stary', id: 'pierwszy', scanId: 'str2' }
  expect(rpc).toHaveBeenCalledWith('open_paper_scan', file)
  expect(rpc).toHaveBeenCalledWith('save_paper_scan', file)
  expect(view.find('[role="status"]').exists()).toBe(false)
  expect(view.emitted('saved')).toBeUndefined()
  await view.setProps({ stayId: 'inny' })
  await flushPromises()
  expect(view.find('[data-test="paper-discharge"]').exists()).toBe(false)
})

it('po zmianie pobytu pomija spóźnioną historię poprzedniego zwierzęcia', async () => {
  let finish!: (records: object[]) => void
  rpc.mockImplementation(async (command, args) => {
    if (command !== 'list_paper_discharges') throw Error(command)
    return args && 'stayId' in args && args.stayId === 'stary'
      ? new Promise((resolve) => {
          finish = resolve
        })
      : [second]
  })
  const view = mount(PaperDischarge, { props: { ...stay, open: true } })
  await view.setProps({ stayId: 'nowy' })
  await flushPromises()
  finish([first])
  await flushPromises()
  expect(view.text()).toContain('podpisany.pdf')
  expect(view.text()).not.toContain('strona 1.jpg')
})

it('zachowuje szkic po błędzie pliku i pomija uwagę schowaną po zmianie decyzji o skanie', async () => {
  rpc.mockImplementation(async (command) => {
    if (command === 'list_paper_discharges') return []
    if (command === 'record_paper_discharge') throw 'Wybrany plik jest pusty.'
    throw Error(command)
  })
  const view = mount(PaperDischarge, { props: { ...stay, open: true } })
  await flushPromises()
  await view.get('[data-test=add-paper-discharge]').trigger('click')
  await view.get('[name="handedOn"]').setValue('2024-06-01')
  await view.get('[name="scanLater"]').setValue(true)
  await view.get('[name="paperNote"]').setValue('Poproszę o kopię.')
  await view.get('[name="scanLater"]').setValue(false)
  await view.get('form').trigger('submit')
  await flushPromises()
  expect(view.get('[role="alert"]').text()).toContain('plik jest pusty')
  expect(view.get<HTMLInputElement>('[name="handedOn"]').element.value).toBe(
    '2024-06-01',
  )
  expect(rpc).toHaveBeenLastCalledWith('record_paper_discharge', {
    id: expect.any(String),
    stayId: 'stary',
    handedOn: '2024-06-01',
    chooseScans: true,
    note: null,
  })
  expect(view.emitted('saved')).toBeUndefined()
})

it('po powrocie do zakładki pokazuje zapisany wypis mimo spóźnionego odświeżenia po zapisie', async () => {
  let listCalls = 0
  let finish!: (records: object[]) => void
  rpc.mockImplementation(async (command) => {
    if (command === 'record_paper_discharge') return true
    if (command === 'list_paper_discharges') {
      listCalls++
      if (listCalls === 1) return []
      if (listCalls === 2)
        return new Promise((resolve) => {
          finish = resolve
        })
      return [second]
    }
    throw Error(command)
  })
  const view = mount(PaperDischarge, { props: { ...stay, open: true } })
  await flushPromises()
  await view.get('[data-test=add-paper-discharge]').trigger('click')
  await view.get('[name="handedOn"]').setValue('2024-06-05')
  await view.get('form').trigger('submit')
  await flushPromises()
  await view.setProps({ active: false })
  await view.setProps({ active: true })
  finish([first])
  await flushPromises()
  expect(view.text()).toContain('podpisany.pdf')
  expect(view.text()).not.toContain('strona 1.jpg')
})
