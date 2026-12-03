import { flushPromises, mount } from '@vue/test-utils'
import { afterEach, expect, it, vi } from 'vitest'
import { invoke } from '@tauri-apps/api/core'
import ClinicalPanel from './ClinicalPanel.vue'
import { emptyHandover, type Stay } from './api'
import type { ClinicalEntry } from './clinical'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))
afterEach(() => vi.mocked(invoke).mockReset())

const stay: Stay = {
  ...emptyHandover(),
  id: 'B',
  admittedOn: '2026-03-24',
  endedOn: null,
  condition: null,
  housing: null,
  municipality: null,
}
const currentDay = '2026-05-01'
const entry: ClinicalEntry = {
  id: 'exam',
  revision: 1,
  stayId: 'B',
  kind: 'exam',
  on: '2026-04-20',
  note: 'Badanie prawego ucha',
  external: false,
  dueOn: '2026-04-28',
  followUpOf: null,
}

it('zapisuje odrobaczenie z zaleconym terminem i zachowuje treść oraz identyfikator przy ponowieniu', async () => {
  const view = mount(ClinicalPanel, {
    props: { stay, currentDay, entries: [] },
  })
  await view.get('[data-test=add-clinical]').trigger('click')
  const form = view.get('form')
  expect(form.get<HTMLSelectElement>('[name=kind]').element.value).toBe('')
  await form.get('[name=kind]').setValue('deworming')
  await form.get('[name=on]').setValue('2026-05-01')
  await form.get('[name=note]').setValue('   ')
  await form.trigger('submit')
  expect(view.get('[role=alert]').text()).toMatch(/opisz|wpisz/i)
  expect(invoke).not.toHaveBeenCalled()
  await form
    .get('[name=note]')
    .setValue(' Podano preparat zgodnie z kartą leczenia. ')
  expect(form.find('[name=dueOn]').exists()).toBe(false)
  await form.get('[name=schedule]').setValue(true)
  expect(form.get<HTMLInputElement>('[name=dueOn]').element.value).toBe('')
  await form.get('[name=dueOn]').setValue('2026-05-01')
  await form.trigger('submit')
  expect(view.get('[role=alert]').text()).toMatch(/później|późniejsz/i)
  expect(invoke).not.toHaveBeenCalled()
  await form.get('[name=dueOn]').setValue('2026-09-10')
  vi.mocked(invoke)
    .mockRejectedValueOnce('Nie udało się zapisać.')
    .mockResolvedValueOnce(null)
  await form.trigger('submit')
  await flushPromises()
  expect(view.get('[role=alert]').text()).toMatch(/Nie udało się zapisać/)
  await view.setProps({ entries: [entry] })
  await form.trigger('submit')
  await flushPromises()
  const [first, retry] = vi.mocked(invoke).mock.calls
  expect(first).toEqual([
    'save_clinical_entry',
    {
      stayId: 'B',
      input: {
        id: expect.any(String),
        revision: 0,
        kind: 'deworming',
        on: '2026-05-01',
        note: 'Podano preparat zgodnie z kartą leczenia.',
        external: false,
        dueOn: '2026-09-10',
        followUpOf: null,
      },
    },
  ])
  expect(first).toEqual(retry)
  expect(view.emitted('saved')).toHaveLength(1)
  expect(view.find('form').exists()).toBe(false)
})

it('rozróżnia daty pobytu i dokumentacji sprzed przyjęcia oraz zapisuje potwierdzony zabieg bez uwag', async () => {
  const view = mount(ClinicalPanel, {
    props: {
      stay: { ...stay, endedOn: '2026-04-02' },
      currentDay,
      entries: [],
    },
  })
  await view.get('[data-test=add-clinical]').trigger('click')
  const form = view.get('form')
  await form.get('[name=kind]').setValue('sterilization')
  expect(form.get<HTMLInputElement>('[name=on]').element.value).toBe('')
  await form.get('[name=on]').setValue('2026-04-03')
  await form.trigger('submit')
  expect(invoke).not.toHaveBeenCalled()
  await form.get('[name=on]').setValue('2026-03-20')
  await form.trigger('submit')
  expect(invoke).not.toHaveBeenCalled()
  await form.get('[name=external]').setValue(true)
  expect(form.get('[name=on]').attributes('max')).toBe('2026-03-24')
  await form.get('[name=on]').setValue('2026-03-25')
  await form.trigger('submit')
  expect(invoke).not.toHaveBeenCalled()
  await form.get('[name=on]').setValue('2026-03-24')
  await form.trigger('submit')
  await flushPromises()
  expect(invoke).toHaveBeenLastCalledWith('save_clinical_entry', {
    stayId: 'B',
    input: expect.objectContaining({
      kind: 'sterilization',
      on: '2026-03-24',
      external: true,
      note: '',
      dueOn: null,
    }),
  })
})

it('poprawia udokumentowane przeciwwskazanie z właściwą rewizją i wymaga opisu lekarza', async () => {
  const record: ClinicalEntry = {
    ...entry,
    id: 'opinion',
    revision: 4,
    kind: 'contraindication',
    note: 'Opinia lekarza',
    dueOn: null,
  }
  const view = mount(ClinicalPanel, {
    props: { stay, currentDay, entries: [record] },
  })
  await view.get('[data-test=edit-clinical]').trigger('click')
  const form = view.get('form')
  expect(form.get<HTMLTextAreaElement>('[name=note]').element.value).toBe(
    'Opinia lekarza',
  )
  await form.get('[name=note]').setValue(' ')
  await form.trigger('submit')
  expect(view.get('[role=alert]').text()).toMatch(/przeciwwskazani/i)
  expect(invoke).not.toHaveBeenCalled()
  await form
    .get('[name=note]')
    .setValue('Lekarz stwierdził przeciwwskazanie ze względu na stan serca.')
  await form.trigger('submit')
  await flushPromises()
  expect(invoke).toHaveBeenLastCalledWith('save_clinical_entry', {
    stayId: 'B',
    input: expect.objectContaining({
      id: 'opinion',
      revision: 4,
      kind: 'contraindication',
      note: 'Lekarz stwierdził przeciwwskazanie ze względu na stan serca.',
    }),
  })
})

it('z listy terminów otwiera wykonanie właściwej kontroli i pozwala zapisać kolejny termin', async () => {
  const elsewhere: ClinicalEntry = {
    ...entry,
    id: 'other-stay',
    stayId: 'A',
    followUpOf: 'exam',
    note: 'Wpis z poprzedniego pobytu',
  }
  const view = mount(ClinicalPanel, {
    props: { stay, currentDay, entries: [elsewhere], focusEntry: 'exam' },
    attachTo: document.body,
  })
  try {
    expect(view.find('form').exists()).toBe(false)
    await view.setProps({ entries: [elsewhere, entry] })
    await flushPromises()
    expect(view.text()).not.toContain('Wpis z poprzedniego pobytu')
    const form = view.get('form')
    expect(form.text()).toContain('Badanie prawego ucha')
    expect(document.activeElement).toBe(form.get('[name=note]').element)
    expect(invoke).not.toHaveBeenCalled()
    await form.get('[name=note]').setValue('Ucho wygojone.')
    await form.get('[name=on]').setValue('2026-04-19')
    await form.trigger('submit')
    expect(invoke).not.toHaveBeenCalled()
    await form.get('[name=on]').setValue('2026-05-02')
    await form.trigger('submit')
    expect(invoke).not.toHaveBeenCalled()
    await form.get('[name=on]').setValue('2026-04-20')
    await form.get('[name=schedule]').setValue(true)
    await form.get('[name=dueOn]').setValue('2026-05-30')
    await form.trigger('submit')
    await flushPromises()
    expect(invoke).toHaveBeenCalledWith('save_clinical_entry', {
      stayId: 'B',
      input: {
        id: expect.not.stringMatching(/^exam$/),
        revision: 0,
        kind: 'checkup',
        on: '2026-04-20',
        followUpOf: 'exam',
        note: 'Ucho wygojone.',
        dueOn: '2026-05-30',
        external: false,
      },
    })
    expect(view.emitted('saved')).toHaveLength(1)
  } finally {
    view.unmount()
  }
})

it('w historii pokazuje datę wykonania i następny termin oraz wyłącza zadanie po zakończeniu pobytu', async () => {
  const done: ClinicalEntry = {
    ...entry,
    id: 'return',
    kind: 'checkup',
    on: '2026-04-26',
    note: 'Ucho wygojone.',
    dueOn: '2026-07-30',
    followUpOf: 'exam',
  }
  const view = mount(ClinicalPanel, {
    props: { stay, currentDay, entries: [entry, done], focusEntry: 'exam' },
  })
  const history = view.get('[data-test=clinical-history]')
  expect(view.find('form').exists()).toBe(false)
  const rows = history.findAll('li')
  expect(rows[0].text()).toContain('Ucho wygojone.')
  expect(rows[0].text()).toContain('30.07.2026')
  expect(rows[1].text()).toMatch(/wykonan.*26.04.2026/i)
  expect(rows[1].find('[data-test=complete-clinical]').exists()).toBe(false)
  await rows[0].get('[data-test=complete-clinical]').trigger('click')
  expect(view.get('form').text()).toContain('Ucho wygojone.')
  await view.get('[data-test=cancel-clinical]').trigger('click')
  await view.setProps({
    stay: { ...stay, endedOn: '2026-04-30' },
    focusEntry: 'return',
  })
  expect(view.find('form').exists()).toBe(false)
  expect(history.text()).toMatch(/pobyt zakończony/i)
})

it('przy wyborze dokumentacji sprzed przyjęcia prosi o datę dokumentu', async () => {
  const view = mount(ClinicalPanel, {
    props: { stay, currentDay, entries: [] },
  })
  await view.get('[data-test=add-clinical]').trigger('click')
  await view.get('[name=external]').setValue(true)
  expect(view.get<HTMLInputElement>('[name=on]').element.value).toBe('')
  await view.get('[name=on]').setValue('2026-03-24')
  await view.get('[name=external]').setValue(false)
  expect(view.get<HTMLInputElement>('[name=on]').element.value).toBe(
    '2026-03-24',
  )
})

it('zachowuje przygotowany opis i powiadamia o kontroli zapisanej już w innej sesji', async () => {
  const view = mount(ClinicalPanel, {
    props: { stay, currentDay, entries: [entry], focusEntry: 'exam' },
  })
  await view.get('[name=note]').setValue('Wynik z dokumentacji')
  await view.setProps({
    entries: [
      entry,
      {
        ...entry,
        id: 'done',
        kind: 'checkup',
        followUpOf: 'exam',
        dueOn: null,
      },
    ],
  })
  await view.get('form').trigger('submit')
  expect(invoke).not.toHaveBeenCalled()
  expect(view.get('[role=alert]').text()).toMatch(/już zapisano|już zapisana/i)
  expect(view.get<HTMLTextAreaElement>('[name=note]').element.value).toBe(
    'Wynik z dokumentacji',
  )
})

it.each([
  {
    parentOn: '2026-03-20',
    external: true,
    first: '2026-03-24',
    tooEarly: '2026-03-23',
  },
  {
    parentOn: '2026-04-20',
    external: false,
    first: '2026-04-20',
    tooEarly: '2026-04-19',
  },
])(
  'uzupełnia kontrolę z dokumentacji zamkniętego pobytu dla czynności z $parentOn',
  async ({ parentOn, external, first, tooEarly }) => {
    const view = mount(ClinicalPanel, {
      props: {
        stay: { ...stay, endedOn: '2026-04-24' },
        currentDay,
        entries: [{ ...entry, on: parentOn, external }],
        focusEntry: 'exam',
      },
    })
    expect(view.find('form').exists()).toBe(false)
    const action = view
      .get('[data-test=clinical-history]')
      .findAll('button')
      .find((button) => /kontrol.*dokumentacji/i.test(button.text()))
    expect(action).toBeDefined()
    await action!.trigger('click')
    const form = view.get('form')
    const day = form.get<HTMLInputElement>('[name=on]')
    expect(day.element.value).toBe('')
    expect(day.attributes('min')).toBe(first)
    expect(day.attributes('max')).toBe('2026-04-24')
    await form.get('[name=note]').setValue('Wynik z karty leczenia.')
    for (const invalid of [tooEarly, '2026-04-25']) {
      await day.setValue(invalid)
      await form.trigger('submit')
      expect(view.get('[role=alert]').text()).toMatch(/pobytu/i)
      expect(invoke).not.toHaveBeenCalled()
    }
    await day.setValue('2026-04-24')
    await form.trigger('submit')
    await flushPromises()
    expect(view.emitted('saved')).toHaveLength(1)
    expect(invoke).toHaveBeenLastCalledWith('save_clinical_entry', {
      stayId: 'B',
      input: {
        id: expect.any(String),
        revision: 0,
        on: '2026-04-24',
        kind: 'checkup',
        followUpOf: 'exam',
        note: 'Wynik z karty leczenia.',
        external: false,
        dueOn: null,
      },
    })
  },
)

it('wycofuje błędne wykonanie po potwierdzeniu, zachowuje opis i przywraca pierwotny termin', async () => {
  const followup: ClinicalEntry = {
    ...entry,
    id: 'check',
    revision: 3,
    kind: 'checkup',
    on: '2026-04-25',
    note: 'Wynik przypisany omyłkowo',
    dueOn: '2026-06-11',
    followUpOf: 'exam',
  }
  const view = mount(ClinicalPanel, {
    props: { stay, currentDay, entries: [entry, followup], focusEntry: 'exam' },
  })
  const history = view.get('[data-test=clinical-history]')
  expect(view.find('[data-test=void-followup]').exists()).toBe(false)
  const [child, original] = history.findAll('li')
  expect(original.find('[data-test=complete-clinical]').exists()).toBe(false)
  await child.get('[data-test=edit-clinical]').trigger('click')
  await view.get('[data-test=void-followup]').trigger('click')
  expect(invoke).not.toHaveBeenCalled()
  await view.get('[data-test=cancel-void]').trigger('click')
  expect(invoke).not.toHaveBeenCalled()
  await view.get('[data-test=void-followup]').trigger('click')
  const confirm = view.get('[data-test=confirm-void]')
  expect(confirm.text()).toBe('Wycofaj zapis wykonania')
  vi.mocked(invoke)
    .mockRejectedValueOnce('Nie udało się wycofać.')
    .mockResolvedValueOnce(null)
  await confirm.trigger('click')
  await flushPromises()
  expect(view.get('[role=alert]').text()).toContain('Nie udało się wycofać.')
  await confirm.trigger('click')
  await flushPromises()
  expect(invoke).toHaveBeenLastCalledWith('void_clinical_followup', {
    stayId: 'B',
    id: 'check',
    expectedRevision: 3,
  })
  expect(view.emitted('saved')).toHaveLength(1)
  await view.setProps({
    entries: [entry, { ...followup, voided: true, revision: 4 }],
  })
  expect(view.find('form').exists()).toBe(false)
  expect(child.text()).toContain('Wykonanie kontroli wycofane')
  expect(child.text()).toContain('Wynik przypisany omyłkowo')
  expect(child.find('button').exists()).toBe(false)
  expect(original.text()).toContain('Po terminie')
  await original.get('[data-test=complete-clinical]').trigger('click')
  expect(view.get('form').text()).toContain('Badanie prawego ucha')
})

it('chroni przed wycofaniem kontroli z aktywnym kolejnym wykonaniem', async () => {
  const followup: ClinicalEntry = {
    ...entry,
    id: 'check',
    kind: 'checkup',
    followUpOf: 'exam',
    on: '2026-04-24',
  }
  const later: ClinicalEntry = {
    ...followup,
    id: 'later',
    followUpOf: 'check',
    on: '2026-04-27',
    dueOn: null,
  }
  const view = mount(ClinicalPanel, {
    props: { stay, currentDay, entries: [entry, followup, later] },
  })
  await view
    .get('[data-test=clinical-history]')
    .findAll('li')[1]
    .get('[data-test=edit-clinical]')
    .trigger('click')
  expect(view.find('[data-test=void-followup]').exists()).toBe(false)
  await view.setProps({
    entries: [entry, followup, { ...later, voided: true }],
  })
  expect(view.find('[data-test=void-followup]').exists()).toBe(true)
})
