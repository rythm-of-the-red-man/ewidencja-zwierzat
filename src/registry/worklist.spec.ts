import { mount, flushPromises } from '@vue/test-utils'
import { expect, it, vi } from 'vitest'
import { invoke } from '@tauri-apps/api/core'
import App from '../App.vue'
vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))
it('prowadzi z listy całej placówki do pola w konkretnym pobycie i usuwa uzupełniony brak', async () => {
  let housing: string | null = null
  const animal = {
    animalId: 'a',
    name: 'Ruda',
    species: 'cat',
    speciesLabel: 'Kot',
    registryNumber: 'K-12',
    currentStayId: 's2',
    missingPhoto: null,
    chip: null,
  }
  const stay = {
    senderKind: 'unknown',
    senderName: null,
    senderLocation: null,
    senderAddress: null,
    arrivalNote: null,
    condition: null,
    municipality: null,
  }
  vi.mocked(invoke).mockImplementation(async (cmd, args) => {
    if (cmd === 'list_animals')
      return [animal, { ...animal, animalId: 'b', registryNumber: 'K-13' }]
    if (cmd === 'get_worklist') {
      const oldStay = {
        animalId: 'a',
        stayId: 's1',
        admittedOn: '2024-11-01',
        target: 'housing',
        field: 'housing',
        label: 'Uzupełnij identyfikator kojca',
        source: '§ 11 pkt 8',
        kind: 'gap',
        dueOn: null,
      }
      return [
        ...(housing ? [] : [oldStay]),
        { ...oldStay, animalId: 'b', stayId: 's3' },
        {
          ...oldStay,
          stayId: 's2',
          admittedOn: '2025-02-01',
          label: 'Uzupełnij kondycję',
          target: 'condition',
          field: 'condition',
        },
      ]
    }
    if (cmd === 'get_card')
      return {
        animal,
        photoPreview: null,
        stays: [
          {
            ...stay,
            id: 's2',
            admittedOn: '2025-02-01',
            endedOn: null,
            housing: 'A-2',
          },
          {
            ...stay,
            id: 's1',
            admittedOn: '2024-11-01',
            endedOn: '2025-01-20',
            housing,
          },
        ],
      }
    if (cmd === 'get_care')
      return {
        input: {
          startedOn: null,
          endedOn: null,
          observations: [],
          chipStatus: null,
          admissionChip: null,
          vetNote: null,
          vetDueOn: null,
          markedOn: null,
          markedNumber: null,
          bookedOn: null,
          awaitingVet: false,
        },
        dueOn: null,
        standardDueOn: null,
        plannedOn: null,
      }
    if (cmd === 'save_stay_detail') {
      expect(args).toEqual({ stayId: 's1', field: 'housing', value: 'K-15' })
      housing = 'K-15'
      return
    }
    throw Error(cmd)
  })
  const view = mount(App)
  await flushPromises()
  await view.get('[data-test=open-work]').trigger('click')
  await view.get('[data-test="work-gaps"]').trigger('click')
  const groups = () => view.findAll('[data-test="animal-group"]')
  const firstGroup = () =>
    groups().find((group) => group.get('button').text().includes('K-12'))!
  const otherGroup = () =>
    groups().find((group) => group.get('button').text().includes('K-13'))!
  expect(groups()).toHaveLength(2)
  expect(firstGroup().get('button').text()).toContain('Ruda')
  expect(firstGroup().get('button').text()).toContain('2 sprawy')
  expect(otherGroup().get('button').text()).toContain('1 sprawa')
  expect(firstGroup().get('button').attributes('aria-expanded')).toBe('false')
  expect(view.find('[data-test="work-item"]').exists()).toBe(false)
  await firstGroup().get('button').trigger('click')
  expect(firstGroup().get('button').attributes('aria-expanded')).toBe('true')
  expect(firstGroup().findAll('[data-test="work-item"]')).toHaveLength(2)
  expect(firstGroup().text()).toContain('1.02.2025')
  expect(otherGroup().find('[data-test="work-item"]').exists()).toBe(false)
  const issue = firstGroup().get('[data-test="work-item"]')
  expect(issue.text()).toContain('§ 11 pkt 8')
  expect(issue.text()).toContain('1.11.2024')
  await issue.get('button').trigger('click')
  await flushPromises()
  const input = view.get('input[name="housing"]')
  await input.setValue('K-15')
  await input.element
    .closest('form')!
    .dispatchEvent(new Event('submit', { cancelable: true, bubbles: true }))
  await flushPromises()
  expect(housing).toBe('K-15')
  await view.get('[data-test="back"]').trigger('click')
  await flushPromises()
  expect(view.get('[data-test="work-gaps"]').text()).toContain('2')
  expect(firstGroup().get('button').text()).toContain('1 sprawa')
  expect(firstGroup().get('button').attributes('aria-expanded')).toBe('true')
  expect(firstGroup().text()).toContain('Uzupełnij kondycję')
  expect(firstGroup().text()).not.toContain('Uzupełnij identyfikator kojca')
  await firstGroup().get('button').trigger('click')
  expect(view.find('[data-test="work-item"]').exists()).toBe(false)
  view.unmount()
})

it('przelicza terminy o północy w otwartej aplikacji', async () => {
  vi.useFakeTimers({ toFake: ['Date', 'setTimeout', 'clearTimeout'] })
  vi.setSystemTime(new Date(2026, 10, 29, 23, 59, 59))
  vi.mocked(invoke).mockImplementation(async (cmd) => {
    if (cmd === 'list_animals') return []
    if (cmd === 'get_worklist') {
      return [
        {
          animalId: 'a',
          stayId: 's',
          admittedOn: '2026-10-01',
          field: 'markedOn',
          target: 'chip',
          label: 'Oznakuj zwierzę zgodnym transponderem',
          source: 'Koniec kwarantanny 22 listopada · § 10 ust. 2',
          dueOn: '2026-11-29',
          kind: new Date().getDate() === 29 ? 'upcoming' : 'overdue',
        },
      ]
    }
    throw Error(cmd)
  })
  const view = mount(App)
  try {
    await flushPromises()
    await view.get('[data-test=open-work]').trigger('click')
    await view.get('[data-test="work-deadlines"]').trigger('click')
    expect(view.get('[data-test="work-item"]').text()).not.toContain(
      'Po terminie',
    )
    await vi.advanceTimersByTimeAsync(1100)
    await flushPromises()
    expect(view.get('[data-test="work-item"]').text()).toContain('Po terminie')
  } finally {
    view.unmount()
    vi.useRealTimers()
  }
})

it('odróżnia przekroczenie ręcznie ustawionej daty od przekroczenia terminu czipowania', async () => {
  const { default: WorkList } = await import('./WorkList.vue')
  const item = {
    animalId: 'a',
    stayId: 's',
    admittedOn: '2026-08-01',
    target: 'chip' as const,
    field: 'bookedOn',
    label: 'Zaplanowana wizyta',
    source: 'Plan schroniska',
    kind: 'overdue' as const,
    dueOn: '2026-09-02',
  }
  const view = mount(WorkList, { props: { items: [item], animals: [] } })
  const date = view.get('strong.overdue')
  expect(date.text()).toContain('Minął planowany termin')
  expect(date.text()).not.toContain('Po terminie')
  await view.setProps({ items: [{ ...item, field: 'markedOn' }] })
  expect(view.get('strong.overdue').text()).toContain('Po terminie')
})

it('usuwa grupę po zniknięciu ostatniej sprawy i rozróżnia karty bez imion', async () => {
  const unknown = { name: null, speciesLabel: 'Kot', registryNumber: null }
  const animals = [
    { ...unknown, animalId: '11111111-0001' },
    { ...unknown, animalId: '22222222-0002' },
  ]
  let pending = animals.map((animal) => ({
    animalId: animal.animalId,
    stayId: animal.animalId + '-s',
    admittedOn: '2024-11-01',
    kind: 'gap',
    field: 'name',
    target: 'identity',
    label: 'Uzupełnij imię',
    source: 'Dane karty',
    dueOn: null,
  }))
  const initial = pending
  vi.mocked(invoke).mockImplementation(async (cmd) => {
    if (cmd === 'list_animals') return animals
    if (cmd === 'get_worklist') return pending
    throw Error(cmd)
  })
  const view = mount(App)
  await flushPromises()
  await view.get('[data-test=open-work]').trigger('click')
  await view.get('[data-test="work-gaps"]').trigger('click')
  const groups = () => view.findAll('[data-test="animal-group"]')
  expect(groups().map((g) => g.get('strong').text())).toEqual([
    'Kot · karta 11111111',
    'Kot · karta 22222222',
  ])
  await groups()[0].get('button').trigger('click')
  pending = [initial[1]]
  window.dispatchEvent(new Event('focus'))
  await flushPromises()
  expect(groups()).toHaveLength(1)
  expect(groups()[0].get('strong').text()).toContain('22222222')
  pending = []
  window.dispatchEvent(new Event('focus'))
  await flushPromises()
  expect(view.text()).toContain('Brak spraw do uzupełnienia.')
  expect(view.get('[data-test="work-gaps"]').text()).toContain('0')
  pending = initial
  window.dispatchEvent(new Event('focus'))
  await flushPromises()
  expect(groups()[0].get('button').attributes('aria-expanded')).toBe('false')
  view.unmount()
})
