import { mount, flushPromises } from '@vue/test-utils'
import { expect, it, vi } from 'vitest'
import { invoke } from '@tauri-apps/api/core'
import Vaccinations from './Vaccinations.vue'
vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))
const props = {
  animalId: 'cat1',
  species: 'cat' as const,
  stays: [{ id: 's', admittedOn: '2026-03-19', endedOn: null }],
  currentDay: '2026-06-02',
  data: { entries: [], schedule: [] },
}
it('pozwala wpisać wcześniejsze szczepienie z książeczki i ponowić ten sam zapis', async () => {
  const v = mount(Vaccinations, { props: { ...props, focusField: 'rabies' } })
  await flushPromises()
  await v.get('[name=origin]').setValue('')
  await v.get('[name=occurredOn]').setValue('2025-06-01')
  vi.mocked(invoke)
    .mockRejectedValueOnce('Błąd zapisu')
    .mockResolvedValueOnce(null)
  await v.get('form').trigger('submit')
  await flushPromises()
  expect(v.get('[role=alert]').text()).toContain('Błąd zapisu')
  await v.get('form').trigger('submit')
  await flushPromises()
  const attempts = vi.mocked(invoke).mock.calls
  expect(attempts.at(-2)).toEqual(attempts.at(-1))
  expect(invoke).toHaveBeenLastCalledWith('save_vaccination', {
    animalId: 'cat1',
    input: expect.objectContaining({
      kind: 'given',
      stayId: null,
      on: '2025-06-01',
      diseases: ['rabies'],
      dueOn: null,
    }),
  })
  expect(v.emitted('saved')).toHaveLength(1)
})
it('jedno zalecenie może obejmować kilka chorób i nie jest wykonaniem szczepienia', async () => {
  const v = mount(Vaccinations, {
    props: { ...props, focusField: 'panleukopenia' },
  })
  await flushPromises()
  await v.get('[name=entryKind]').setValue('plan')
  await v.get('[value=herpesvirus]').setValue(true)
  const recommendedOn = v.get<HTMLInputElement>('[name=occurredOn]')
  const scheduledFor = v.get<HTMLInputElement>('[name=dueOn]')
  expect(recommendedOn.element.labels?.[0].textContent).toContain(
    'Kiedy lekarz zalecił szczepienie?',
  )
  expect(scheduledFor.element.labels?.[0].textContent).toContain(
    'Na kiedy lekarz zalecił szczepienie?',
  )
  await recommendedOn.setValue('2026-06-01')
  await scheduledFor.setValue('2026-06-15')
  await v.get('form').trigger('submit')
  await flushPromises()
  expect(invoke).toHaveBeenLastCalledWith('save_vaccination', {
    animalId: 'cat1',
    input: expect.objectContaining({
      kind: 'plan',
      on: '2026-06-01',
      dueOn: '2026-06-15',
      diseases: expect.arrayContaining(['herpesvirus', 'panleukopenia']),
    }),
  })
  expect(v.find('[value=distemper]').exists()).toBe(false)
})
it('prowadzi od braku w kartotece do źródła i daty dawki sprzed przyjęcia', async () => {
  const { default: App } = await import('../App.vue')
  const animal = {
    animalId: 'cat1',
    name: 'Figa',
    species: 'cat',
    speciesLabel: 'Kot',
    registryNumber: 'C1',
    currentStayId: 's',
    chip: null,
    missingPhoto: null,
  }
  const issue = {
    animalId: 'cat1',
    stayId: 's',
    admittedOn: '2026-03-19',
    target: 'vaccination',
    field: 'rabies',
    kind: 'gap',
    label: 'Sprawdź historię szczepienia · wścieklizna',
    source: '§ 9',
    dueOn: null,
  }
  let saved = false
  vi.mocked(invoke).mockImplementation(async (cmd, args) => {
    if (cmd === 'list_animals') return [animal]
    if (cmd === 'get_worklist') return saved ? [] : [issue]
    if (cmd === 'get_card')
      return {
        animal,
        stays: props.stays,
        photoPreview: null,
        vaccinations: { entries: [], schedule: [] },
      }
    if (cmd === 'save_vaccination') {
      expect(args).toMatchObject({
        animalId: 'cat1',
        input: { diseases: ['rabies'], on: '2025-11-30', stayId: null },
      })
      saved = true
    }
  })
  const v = mount(App, { attachTo: document.body })
  try {
    await flushPromises()
    await v.get('[data-test=open-work]').trigger('click')
    await v.get('[data-test=work-gaps]').trigger('click')
    await v.get('[data-test=animal-group] button').trigger('click')
    await v.get('[data-test=work-item] button').trigger('click')
    await flushPromises()
    expect(document.activeElement).toBe(v.get('[name=entryKind]').element)
    expect((v.get('[name=occurredOn]').element as HTMLInputElement).value).toBe(
      '',
    )
    await v.get('[name=occurredOn]').setValue('2025-11-30')
    await v.get('form:has([name=entryKind])').trigger('submit')
    await flushPromises()
    await v.get('[data-test=back]').trigger('click')
    await flushPromises()
    expect(v.text()).toContain('Brak spraw do uzupełnienia')
  } finally {
    v.unmount()
  }
})

it('pokazuje pustą historię psa mimo dwóch automatycznych spraw do ustalenia', () => {
  const view = mount(Vaccinations, {
    props: {
      ...props,
      species: 'dog',
      data: {
        entries: [],
        schedule: [
          {
            diseases: ['rabies'],
            label: 'Sprawdź historię szczepienia',
            source: 'art. 44',
            dueOn: null,
          },
          {
            diseases: ['parvovirus', 'parainfluenza', 'distemper'],
            label: 'Sprawdź historię lub zalecenia lekarza',
            source: '§ 9',
            dueOn: null,
          },
        ],
      },
    },
  })
  expect(view.text()).not.toContain('Sprawdź historię')
  expect(view.findAll('li')).toHaveLength(0)
  expect(view.get('button').text()).toContain('Dodaj wpis')
  expect(view.text()).toMatch(/nie dodano|brak wpisów/i)
})

it('zachowuje zapisaną dawkę w historii, a termin kolejnej dawki pokazuje pod osobnym nagłówkiem', () => {
  const view = mount(Vaccinations, {
    props: {
      ...props,
      data: {
        entries: [
          {
            id: 'v1',
            revision: 1,
            stayId: null,
            kind: 'given',
            on: '2026-03-01',
            diseases: ['rabies'],
            dueOn: null,
            note: 'Z książeczki Figi',
          },
        ],
        schedule: [
          {
            diseases: ['rabies'],
            label: 'Kolejne szczepienie',
            source: '§ 9',
            dueOn: '2027-03-01',
          },
          {
            diseases: ['panleukopenia'],
            label: 'Sprawdź historię lub zalecenia lekarza',
            source: '§ 9',
            dueOn: null,
          },
        ],
      },
    },
  })
  const history = view.get('ul[aria-label="Historia szczepień"]')
  expect(history.findAll('li')).toHaveLength(1)
  expect(history.text()).toContain('Z książeczki Figi')
  const deadlines = view
    .findAll('details')
    .find((section) =>
      section.get('summary').text().startsWith('Terminy szczepień'),
    )
  expect(deadlines?.text()).toContain('2027')
  expect(deadlines?.text()).not.toContain('Sprawdź historię')
  expect(history.text()).not.toContain('2027')
})
