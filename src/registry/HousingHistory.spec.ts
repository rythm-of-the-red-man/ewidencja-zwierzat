import { mount, flushPromises, type VueWrapper } from '@vue/test-utils'
import { ref } from 'vue'
import { beforeEach, expect, it, vi } from 'vitest'
import { invoke } from '@tauri-apps/api/core'
import { emptyHandover, type Species, type Stay } from './api'
import { helpSpecies } from './fieldHelp'
import type { HousingTimeline, HousingEntry } from './housing'
import HousingHistory from './HousingHistory.vue'
import StayDetails from './StayDetails.vue'
import AnimalCard from './AnimalCard.vue'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))
const stay: Stay = {
  ...emptyHandover(),
  id: 'old',
  admittedOn: '2024-01-03',
  endedOn: '2024-01-20',
  baselineHousing: 'B1',
  housing: 'B2',
  municipality: null,
  condition: null,
}
const move: HousingEntry = {
  id: 'r1',
  revision: 1,
  kind: 'move',
  day: '2024-01-09',
  place: 'B2',
  end: null,
  approvedUntil: null,
  reason: null,
  vetApproved: false,
  voided: false,
}
let history: HousingTimeline
beforeEach(() => {
  history = {
    baseline: 'B1',
    legacyBaseline: false,
    current: 'B2',
    entries: [{ ...move }],
    corrections: [],
    revisions: [],
    legacy: [],
  }
  vi.mocked(invoke)
    .mockReset()
    .mockImplementation(async (cmd, args) => {
      if (cmd === 'get_stay_housing') return history
      if (cmd === 'save_housing_entry') {
        const { input, stayId } = args as {
          input: HousingEntry
          stayId: string
        }
        expect(stayId).toBe('old')
        history = {
          ...history,
          entries: [
            ...history.entries.filter((e) => e.id !== input.id),
            { ...input, revision: input.revision + 1 },
          ].filter((e) => !e.voided),
        }
        return
      }
      if (cmd === 'save_stay_detail') return
      throw new Error('Nieoczekiwane polecenie ' + cmd)
    })
})
function button(view: VueWrapper, caption: string) {
  const result = view.findAll('button').find((b) => b.text() === caption)
  expect(result).toBeDefined()
  return result!
}
async function open(species: Species = 'dog') {
  const view = mount(HousingHistory, {
    props: { stay },
    global: { provide: { [helpSpecies as symbol]: ref(species) } },
  })
  const details = view.get('details')
  ;(details.element as HTMLDetailsElement).open = true
  await details.trigger('toggle')
  await flushPromises()
  return view
}
it('koryguje datę i oznaczenie istniejącego przeniesienia, nie nadpisując innego pobytu', async () => {
  const view = await open()
  await button(view, 'Popraw przeniesienie').trigger('click')
  await view.get('[name=day]').setValue('2024-01-08')
  await view.get('[name=place]').setValue(' B3 ')
  await view.get('form').trigger('submit')
  await flushPromises()
  expect(invoke).toHaveBeenCalledWith('save_housing_entry', {
    stayId: 'old',
    input: { ...move, day: '2024-01-08', place: 'B3' },
  })
  expect(view.text()).toContain('B3')
  expect(view.emitted('saved')).toHaveLength(1)
  await button(view, 'Dodaj przeniesienie').trigger('click')
  expect(view.get<HTMLInputElement>('[name=place]').element.value).toBe('')
  expect(view.get('[name=day]').attributes('max')).toBe('2024-01-20')
})
it('odróżnia koniec zgody od rzeczywistego końca odstępstwa i zachowuje formularz po błędzie', async () => {
  const view = await open('cat')
  await button(view, 'Dodaj odstępstwo').trigger('click')
  await view.get('[name=day]').setValue('2024-01-17')
  await view.get('[name=approvedUntil]').setValue('2024-01-24')
  await view.get('[name=reason]').setValue('Izolacja w trakcie leczenia')
  await view.get('[name=vetApproved]').setValue(true)
  vi.mocked(invoke).mockRejectedValueOnce('Nie udało się zapisać')
  await view.get('form').trigger('submit')
  await flushPromises()
  expect(view.get('[role=alert]').text()).toContain('Nie udało się zapisać')
  expect(view.get<HTMLTextAreaElement>('[name=reason]').element.value).toBe(
    'Izolacja w trakcie leczenia',
  )
  await view.get('form').trigger('submit')
  await flushPromises()
  expect(invoke).toHaveBeenCalledWith('save_housing_entry', {
    stayId: 'old',
    input: expect.objectContaining({
      kind: 'exception',
      day: '2024-01-17',
      end: null,
      approvedUntil: '2024-01-24',
      vetApproved: true,
    }),
  })
  expect(view.text()).toContain('koniec nieodnotowany, pobyt zakończony')
  expect(view.text()).toContain('Zgoda udzielona do')
})
it('udostępnia przeniesienia innego gatunku i odróżnia dawny zapis od daty przeniesienia', async () => {
  history.legacy = [
    {
      previous: 'Dawny kojec',
      replacement: 'Nowy kojec',
      recordedAt: '2024-02-01T10:00:00Z',
    },
  ]
  const view = await open('other')
  expect(view.text()).toContain('Dawny kojec → Nowy kojec')
  expect(view.text()).not.toContain('Dodaj odstępstwo')
  expect(view.text()).toContain('Dodaj przeniesienie')
})
it('edytuje oznaczenie miejsca początkowego mimo późniejszego przeniesienia', async () => {
  const view = mount(StayDetails, { props: { stay } })
  expect(view.get('[data-test=edit-housing]').text()).toBe('Popraw miejsce przy przyjęciu')
  await view.get('[data-test=edit-housing]').trigger('click')
  expect(view.get<HTMLInputElement>('[name=housing]').element.value).toBe('B1')
  await view.get('[name=housing]').setValue('B0')
  await view.get('form').trigger('submit')
  await flushPromises()
  expect(invoke).toHaveBeenCalledWith('save_stay_detail', {
    stayId: 'old',
    field: 'housing',
    value: 'B0',
  })
})

it.each(['approvedUntil', 'end'])(
  'skrót braku okresu otwiera właściwy wpis i pole %s w archiwalnym pobycie',
  async (field) => {
    const exception: HousingEntry = {
      ...move,
      id: 'odstepstwo',
      kind: 'exception',
      vetApproved: true,
      reason: 'Leczenie',
      approvedUntil: field === 'end' ? '2024-01-21' : null,
    }
    history.entries.push(
      { ...exception, id: 'inne', reason: 'Inny wpis' },
      exception,
    )
    const animal = {
      animalId: 'a',
      species: 'cat' as const,
      speciesLabel: 'Kot',
      registryNumber: 'K1',
      name: 'Pestka',
      chip: null,
      currentStayId: 'nowy',
      missingPhoto: null,
    }
    const view = mount(AnimalCard, {
      attachTo: document.body,
      props: {
        card: {
          animal,
          photoPreview: null,
          stays: [
            { ...stay, id: 'nowy', admittedOn: '2025-01-01', endedOn: null },
            stay,
          ],
        },
        focusSerial: 1,
        focus: {
          target: 'housingException',
          stayId: stay.id,
          field: exception.id,
        },
      },
    })
    try {
      await flushPromises()
      expect(
        view.get('[data-stay-choice=old]').attributes('aria-pressed'),
      ).toBe('true')
      expect(view.get<HTMLTextAreaElement>('[name=reason]').element.value).toBe(
        'Leczenie',
      )
      expect(document.activeElement?.getAttribute('name')).toBe(field)
    } finally {
      view.unmount()
    }
  },
)

it('po końcu zgody w otwartym pobycie otwiera wpis i pozwala odnotować przedłużenie', async () => {
  const exception: HousingEntry = {
    ...move,
    id: 'odstepstwo',
    kind: 'exception',
    vetApproved: true,
    reason: 'Leczenie',
    approvedUntil: '2024-01-18',
  }
  history.entries.push(exception)
  const view = mount(HousingHistory, {
    attachTo: document.body,
    props: {
      stay: { ...stay, endedOn: null },
      currentDay: '2024-01-19',
      initialExceptionId: exception.id,
    },
    global: { provide: { [helpSpecies as symbol]: ref('cat') } },
  })
  try {
    await flushPromises()
    expect(document.activeElement?.getAttribute('name')).toBe('end')
    expect(view.text()).toContain('przedłużył zgodę')
    await view.get('[name=approvedUntil]').setValue('2024-01-25')
    await view.get('form').trigger('submit')
    await flushPromises()
    expect(invoke).toHaveBeenCalledWith('save_housing_entry', {
      stayId: stay.id,
      input: { ...exception, approvedUntil: '2024-01-25' },
    })
  } finally {
    view.unmount()
  }
})

it('rejestruje dzisiejsze przeniesienie przy aktualnym kojcu i zachowuje miejsce przy przyjęciu', async () => {
  const current = { ...stay, endedOn: null, baselineHousing: 'A-1', housing: 'B-4' }
  const view = mount(HousingHistory, {
    props: { stay: current, currentDay: '2026-12-02' }, attachTo: document.body,
  })
  try {
    vi.stubGlobal('crypto', { getRandomValues: crypto.getRandomValues.bind(crypto) })
    const action = view.get('[data-test=register-move]')
    expect(action.element.closest('dd')?.textContent).toContain('B-4')
    await action.trigger('click')
    await flushPromises()
    const day = view.get<HTMLInputElement>('[name=day]')
    expect(day.element.value).toBe('2026-12-02')
    expect(document.activeElement).toBe(day.element)
    expect(view.findAll('button').some((button) => button.text() === 'Dodaj przeniesienie')).toBe(false)
    await view.get('[name=place]').setValue('C-2')
    await view.get('form').trigger('submit')
    await flushPromises()
    expect(invoke).toHaveBeenCalledWith('save_housing_entry', {
      stayId: current.id, input: expect.objectContaining({ kind: 'move', day: '2026-12-02', place: 'C-2' }),
    })
    expect(vi.mocked(invoke).mock.calls.map(([cmd]) => cmd)).not.toContain('save_stay_detail')
    expect(current.baselineHousing).toBe('A-1')
  } finally { view.unmount(); vi.unstubAllGlobals() }
})
