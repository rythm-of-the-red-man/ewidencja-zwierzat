import { invoke } from '@tauri-apps/api/core'
import { enableAutoUnmount, flushPromises, mount } from '@vue/test-utils'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import App from '../App.vue'
import AnimalCard from './AnimalCard.vue'
import RetentionControl from './RetentionControl.vue'
import { emptyHandover } from './api'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))
enableAutoUnmount(afterEach)
const rpc = vi.mocked(invoke)
beforeEach(() => {
  rpc.mockReset().mockResolvedValue([])
})
const stay = {
  ...emptyHandover(),
  id: 'new',
  admittedOn: '2026-03-05',
  endedOn: null,
  housing: 'B-1',
  municipality: null,
  condition: null,
}
const oldStay = {
  ...stay,
  id: 'old',
  admittedOn: '2025-03-01',
  endedOn: '2025-03-31',
}
const row = {
  animalId: 'pako',
  name: 'Pako',
  species: 'other' as const,
  speciesLabel: 'Królik',
  registryNumber: 'I-4',
  chip: null,
  missingPhoto: null,
  currentStayId: 'new',
  inFosterCare: true,
}
const current = {
  id: 'placement',
  revision: 1,
  stayId: 'new',
  startedOn: '2026-03-16',
  returnedOn: null,
  caregiverName: 'Ola',
  caregiverSurname: 'Testowa',
  caregiverAddress: 'Testowo, Próbna 8',
}
const historical = {
  ...current,
  id: 'previous',
  stayId: 'old',
  startedOn: '2025-03-10',
  caregiverName: 'Iwo',
  caregiverSurname: 'Próbny',
  caregiverAddress: 'Testowo, Łąkowa 4',
}
const card = {
  animal: row,
  photoPreview: null,
  stays: [stay, oldStay],
  fosterPlacements: [current, historical],
}
const selected = '[role=tabpanel]:not([hidden]) .stay:not([hidden]) '
function openCard(value = card) {
  return mount(AnimalCard, {
    props: { card: value, currentDay: '2026-03-20' },
    attachTo: document.body,
  })
}

it('pokazuje faktyczne miejsce przy wybranym pobycie, a zakończenie pobytu nie tworzy powrotu', async () => {
  const view = openCard()
  expect(view.get('.card-context').text()).toContain('W domu tymczasowym')
  const info = view.get(selected + '[data-test=foster]')
  expect(info.text()).toContain('16.03.2026')
  expect(info.text()).toContain('Ola Testowa')
  expect(info.text()).toContain(current.caregiverAddress)
  expect(info.text()).not.toContain(historical.caregiverAddress)
  expect(view.get(selected + 'dl').text()).toMatch(/miejsce w schronisku/i)
  await view.get('[data-stay-choice=old]').trigger('click')
  const past = view.get(selected + '[data-test=foster]')
  expect(past.text()).not.toContain(current.caregiverAddress)
  expect(past.text()).not.toContain(historical.caregiverAddress)
  await past.get('[data-test=foster-history]').trigger('click')
  expect(past.text()).toContain(historical.caregiverAddress)
  expect(past.text()).toMatch(/31\.03\.2025.*bez odnotowanego powrotu/i)
  expect(past.find('[data-test=foster-return]').exists()).toBe(false)
  await view.get('[data-tab=vet]').trigger('click')
  expect(view.get('[role=tabpanel]:not([hidden])').text()).not.toContain(
    'Testowo',
  )
})

it('chroni szkic powierzenia, przywraca fokus, zachowuje dane po błędzie i blokuje drugie wysłanie', async () => {
  const view = openCard({
    ...card,
    animal: { ...row, inFosterCare: false },
    fosterPlacements: [],
  })
  await view.get('[data-test=foster-add]').trigger('click')
  const form = view.get('[data-card-editor="foster/new"] form')
  const field = (name: string) => form.get<HTMLInputElement>(`[name=${name}]`)
  expect(document.activeElement).toBe(field('startedOn').element)
  expect(field('startedOn').attributes('min')).toBe('2026-03-05')
  expect(field('startedOn').attributes('max')).toBe('2026-03-20')
  await field('caregiverName').setValue(' Ola ')
  await field('caregiverSurname').setValue('Testowa')
  await field('caregiverAddress').setValue('Testowo, Próbna 8')
  await view.get('[data-tab=vet]').trigger('click')
  await view.get('[data-tab=general]').trigger('click')
  expect(field('caregiverName').element.value).toBe(' Ola ')
  const leave = vi.fn()
  view.vm.requestLeave(field('caregiverName').element, leave)
  await flushPromises()
  await view.get('dialog button').trigger('click')
  expect(leave).not.toHaveBeenCalled()
  expect(document.activeElement).toBe(field('caregiverName').element)
  rpc.mockRejectedValueOnce('Nie udało się zapisać powierzenia.')
  await form.trigger('submit')
  await flushPromises()
  expect(form.get('[role=alert]').text()).toContain('Nie udało się zapisać')
  expect(field('caregiverAddress').element.value).toBe('Testowo, Próbna 8')
  let finish!: (value: number) => void
  rpc.mockImplementation(
    () =>
      new Promise((resolve) => {
        finish = resolve
      }),
  )
  await form.trigger('submit')
  await form.trigger('submit')
  expect(view.get('[data-tab=documents]').attributes('disabled')).toBeDefined()
  expect(
    rpc.mock.calls.filter(([name]) => name === 'save_foster_placement'),
  ).toHaveLength(2)
  const args = {
    stayId: 'new',
    input: {
      id: expect.any(String),
      revision: 0,
      startedOn: '2026-03-20',
      returnedOn: null,
      caregiverName: 'Ola',
      caregiverSurname: 'Testowa',
      caregiverAddress: 'Testowo, Próbna 8',
    },
  }
  expect(rpc).toHaveBeenLastCalledWith('save_foster_placement', args)
  expect(rpc.mock.calls.at(-1)?.[1]).toEqual(rpc.mock.calls[0][1])
  finish(1)
  await flushPromises()
  expect(view.get('[data-test=foster] [role=status]').text()).toContain(
    'Zapisano',
  )
  expect(
    view.get('[data-tab=documents]').attributes('disabled'),
  ).toBeUndefined()
})

it('rejestruje faktyczny powrót z datą i rewizją, bez zmian danych opiekuna', async () => {
  const view = openCard()
  await view.get('[data-test=foster-return]').trigger('click')
  const form = view.get('[data-card-editor="foster/new"] form')
  const day = form.get('[name=returnedOn]')
  expect(document.activeElement).toBe(day.element)
  expect(day.attributes('min')).toBe(current.startedOn)
  expect(form.find('[name=caregiverAddress]').exists()).toBe(false)
  await day.setValue('2026-03-19')
  await form.trigger('submit')
  const { stayId, ...input } = current
  expect(rpc).toHaveBeenCalledWith('save_foster_placement', {
    stayId,
    input: { ...input, returnedOn: '2026-03-19' },
  })
})

it('od razu usuwa adres i prywatny szkic po retencji; historię dat można nadal poprawić', async () => {
  const view = openCard()
  await view.get('[data-stay-choice=old]').trigger('click')
  const panel = view.get(selected + '[data-test=foster]')
  await panel.get('[data-test=foster-history]').trigger('click')
  await panel.get('[data-test=foster-correct]').trigger('click')
  expect(panel.get('[name=caregiverAddress]').element).toHaveProperty(
    'value',
    historical.caregiverAddress,
  )
  const retention = view.getComponent(RetentionControl)
  retention.vm.$emit('retired', 'foster')
  await flushPromises()
  expect(view.html()).not.toContain(historical.caregiverAddress)
  const refreshed = view.get(selected + '[data-test=foster]')
  await refreshed.get('[data-test=foster-history]').trigger('click')
  expect(refreshed.text()).toContain('10.03.2025')
  await refreshed.get('[data-test=foster-correct]').trigger('click')
  expect(refreshed.find('[name=caregiverAddress]').exists()).toBe(false)
  await refreshed.get('[name=startedOn]').setValue('2025-03-11')
  await refreshed.get('form').trigger('submit')
  expect(rpc).toHaveBeenCalledWith('save_foster_placement', {
    stayId: 'old',
    input: {
      id: 'previous',
      revision: 1,
      startedOn: '2025-03-11',
      returnedOn: null,
      caregiverName: null,
      caregiverSurname: null,
      caregiverAddress: null,
    },
  })
})

it('w filtrze bieżących pobytów pokazuje dom tymczasowy bez danych opiekuna', async () => {
  rpc.mockImplementation(async (command) =>
    command === 'list_animals' ? [row] : [],
  )
  const view = mount(App)
  await flushPromises()
  await view.get('[data-test=stay-status]').setValue('present')
  expect(view.get('tbody').text()).toContain('W domu tymczasowym')
  expect(view.get('tbody').text()).not.toContain('Testowa')
  expect(view.get('option[value=present]').text()).not.toContain('w schronisku')
})

it('wycofuje błędne powierzenie po osobnym potwierdzeniu i pozostawia bieżący pobyt otwarty', async () => {
  let reads = 0
  rpc.mockImplementation(async (command) => {
    if (command === 'list_animals') return [row]
    if (command === 'get_card') {
      if (++reads > 1) throw 'Błąd ponownego odczytu'
      return card
    }
    if (command === 'save_foster_placement') return 2
    return []
  })
  const view = mount(App, { attachTo: document.body })
  await flushPromises()
  await view.get('tbody button').trigger('click')
  await flushPromises()
  const info = view.get(selected + '[data-test=foster]')
  expect(info.find('[data-test=foster-withdraw]').exists()).toBe(false)
  await info.get('[data-test=foster-correct]').trigger('click')
  await info.get('[name=caregiverAddress]').setValue('Niezapisana poprawka')
  const withdraw = info.get('[data-test=foster-withdraw]')
  await withdraw.trigger('click')
  expect(info.get('dialog').text()).toContain('16.03.2026')
  await info.get('dialog button').trigger('click')
  expect(document.activeElement).toBe(withdraw.element)
  expect(info.get('[name=caregiverAddress]').element).toHaveProperty(
    'value',
    'Niezapisana poprawka',
  )
  expect(
    rpc.mock.calls.filter(([cmd]) => cmd === 'save_foster_placement'),
  ).toHaveLength(0)
  await withdraw.trigger('click')
  await info.findAll('dialog button')[1].trigger('click')
  await flushPromises()
  const { stayId, ...input } = current
  expect(rpc).toHaveBeenCalledWith('save_foster_placement', {
    stayId,
    input: { ...input, voided: true },
  })
  expect(view.get('.card-context').text()).toContain('W schronisku')
  expect(view.getComponent(AnimalCard).props('card').animal.currentStayId).toBe(
    'new',
  )
  expect(info.text()).not.toContain('Testowa')
  expect(info.get('[role=status]').text()).toContain('Wycofano')
})

it('usuwa dane opiekuna z podręcznej karty również gdy ponowny odczyt zawiedzie', async () => {
  let reads = 0
  rpc.mockImplementation(async (command) => {
    if (command === 'list_animals') return [row]
    if (command === 'get_card') {
      if (++reads > 1) throw 'Błąd ponownego odczytu'
      return card
    }
    return []
  })
  const view = mount(App)
  await flushPromises()
  await view.get('tbody button').trigger('click')
  await flushPromises()
  await view.get('[data-stay-choice=old]').trigger('click')
  view.getComponent(RetentionControl).vm.$emit('retired', 'foster')
  await flushPromises()
  const cached = view.getComponent(AnimalCard).props('card')
  expect(
    cached.fosterPlacements?.find((item) => item.stayId === 'old'),
  ).toMatchObject({
    startedOn: '2025-03-10',
    caregiverAddress: null,
    caregiverName: null,
    caregiverSurname: null,
  })
  expect(
    cached.fosterPlacements?.find((item) => item.stayId === 'new'),
  ).toEqual(current)
})

it('po konflikcie pozwala zachować szkic albo odczytać bieżącą wersję przed kolejną korektą', async () => {
  let reads = 0
  rpc.mockImplementation(async (command) => {
    if (command === 'list_animals') return [row]
    if (command === 'get_card')
      return ++reads === 1
        ? card
        : {
            ...card,
            fosterPlacements: [
              { ...current, revision: 2, caregiverAddress: 'Testowo, Nowa 3' },
            ],
          }
    if (command === 'save_foster_placement')
      throw 'Wpis został już zmieniony. Odśwież kartę przed korektą.'
    return []
  })
  const view = mount(App, { attachTo: document.body })
  await flushPromises()
  await view.get('tbody button').trigger('click')
  await flushPromises()
  const info = view.get(selected + '[data-test=foster]')
  await info.get('[data-test=foster-correct]').trigger('click')
  await info.get('[name=caregiverAddress]').setValue('Testowo, Poprawiona 7')
  await info.get('form').trigger('submit')
  await flushPromises()
  const reload = info.get('[role=alert] button')
  await reload.trigger('click')
  await info.get('dialog button').trigger('click')
  expect(info.get('[name=caregiverAddress]').element).toHaveProperty(
    'value',
    'Testowo, Poprawiona 7',
  )
  expect(reads).toBe(1)
  await reload.trigger('click')
  await info.findAll('dialog button')[1].trigger('click')
  await flushPromises()
  expect(info.text()).toContain('Testowo, Nowa 3')
  expect(info.find('form').exists()).toBe(false)
})

it('ogranicza wpis wcześniejszego powierzenia do dnia rozpoczęcia aktualnego', async () => {
  const view = openCard()
  const info = view.get(selected + '[data-test=foster]')
  await info.get('[data-test=foster-history]').trigger('click')
  await info.get('[data-test=foster-earlier]').trigger('click')
  expect(info.get('[name=startedOn]').attributes('max')).toBe('2026-03-16')
  expect(info.get('[name=returnedOn]').attributes('max')).toBe('2026-03-16')
  expect(info.get('[name=returnedOn]').attributes('required')).toBeDefined()
})
