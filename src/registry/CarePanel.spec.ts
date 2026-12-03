import { flushPromises, mount } from '@vue/test-utils'
import { beforeEach, expect, it, vi } from 'vitest'
import { invoke } from '@tauri-apps/api/core'
import CarePanel from './CarePanel.vue'
import { dayLabel, emptyHandover, type Stay } from './api'
import type { Care, CareInput } from './careApi'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))
const call = vi.mocked(invoke)
const stay: Stay = {
  ...emptyHandover(),
  id: 'pobyt-2',
  admittedOn: '2024-02-01',
  endedOn: null,
  condition: null,
  housing: null,
  municipality: null,
}
const empty: CareInput = {
  startedOn: null,
  endedOn: null,
  observations: [],
  chipStatus: null,
  admissionChip: null,
  bookedOn: null,
  awaitingVet: false,
  vetNote: null,
  vetDueOn: null,
  markedOn: null,
  markedNumber: null,
}
let care: Care
beforeEach(() => {
  care = {
    input: { ...empty, observations: [] },
    standardDueOn: null,
    dueOn: null,
    plannedOn: null,
  }
  call.mockReset().mockImplementation(async (command, args) => {
    if (command === 'get_care') return structuredClone(care)
    if (command === 'save_care') {
      care.input = JSON.parse(
        JSON.stringify((args as { input: CareInput }).input),
      )
      if (care.input.endedOn) {
        const due = new Date(care.input.endedOn + 'T00:00:00Z')
        due.setUTCDate(due.getUTCDate() + 7)
        care.standardDueOn = due.toISOString().slice(0, 10)
      } else {
        care.standardDueOn = null
      }
      care.dueOn = care.input.vetNote ? care.input.vetDueOn : care.standardDueOn
      care.plannedOn = care.input.bookedOn || care.dueOn
      return
    }
    if (command !== 'open_shelter_regulation') throw Error(command)
  })
})
function panel(focusTarget?: 'quarantine' | 'chip', focusField?: string) {
  return mount(CarePanel, {
    props: { stay, animalChip: '616000000000010', focusTarget, focusField },
    attachTo: document.body,
  })
}

it('ponawia odczyt wskazanego pobytu i otwiera właściwy formularz z listy pracy', async () => {
  call.mockRejectedValueOnce('Błąd odczytu')
  const view = panel('quarantine')
  await flushPromises()
  expect(view.get('[role="alert"]').text()).toContain('Błąd odczytu')
  expect(view.find('form').exists()).toBe(false)
  await view.get('[role="alert"] button').trigger('click')
  await flushPromises()
  expect(call).toHaveBeenCalledWith('get_care', { stayId: 'pobyt-2' })
  expect(document.activeElement).toBe(view.get('[name="startedOn"]').element)
  await view.setProps({ focusTarget: 'chip' })
  await flushPromises()
  expect(document.activeElement).toBe(view.get('[name="chipStatus"]').element)
  view.unmount()
})

it('zachowuje korektę i dodatkową obserwację po błędzie zapisu bez powielania wpisów', async () => {
  care.input = {
    ...empty,
    startedOn: '2024-02-01',
    chipStatus: 'missing',
    observations: [{ on: '2024-02-02', note: 'Pije wodę' }],
  }
  const view = panel('quarantine')
  await flushPromises()
  await view.get('[name="observationNote"]').setValue('Samodzielnie pije wodę')
  await view.get('[data-test="add-observation"]').trigger('click')
  await view.findAll('[name="observationOn"]')[1].setValue('2024-02-04')
  await view
    .findAll('[name="observationNote"]')[1]
    .setValue('Zjadł całą porcję')
  call.mockRejectedValueOnce('Błąd zapisu')
  await view.get('form').trigger('submit')
  await flushPromises()
  expect(view.get('[role="alert"]').text()).toContain('Błąd zapisu')
  expect(view.findAll('[name="observationNote"]')).toHaveLength(2)
  await view.get('form').trigger('submit')
  await flushPromises()
  expect(care.input).toEqual({
    ...empty,
    startedOn: '2024-02-01',
    chipStatus: 'missing',
    observations: [
      { on: '2024-02-02', note: 'Samodzielnie pije wodę' },
      { on: '2024-02-04', note: 'Zjadł całą porcję' },
    ],
  })
  expect(view.text()).toContain('Zjadł całą porcję')
  expect(view.emitted('saved')).toHaveLength(1)
  view.unmount()
})

it('wymaga potwierdzenia numeru po sprawdzeniu zgodności, również dla numeru z kartoteki', async () => {
  care.input.admissionChip = '616000000000010'
  const view = panel('chip')
  await flushPromises()
  expect(
    (view.get('select').element as HTMLSelectElement).selectedOptions[0].text,
  ).toMatch(/ustalono|sprawdzen/i)
  await view.get('select').setValue('compliant')
  expect(
    (view.get('[name="admissionChip"]').element as HTMLInputElement).value,
  ).toBe('')
  await view.get('form').trigger('submit')
  expect(
    call.mock.calls.filter(([command]) => command === 'save_care'),
  ).toHaveLength(0)
  await view.get('[data-test="use-known-chip"]').trigger('click')
  await view.get('form').trigger('submit')
  await flushPromises()
  expect(care.input.chipStatus).toBe('compliant')
  expect(care.input.admissionChip).toBe('616000000000010')
  view.unmount()
})

it('pokazuje termin i wykonanie osobno, a zalecenie bez daty można zapisać', async () => {
  care = {
    input: {
      ...empty,
      chipStatus: 'noncompliant',
      startedOn: '2024-02-01',
      endedOn: '2024-02-24',
    },
    standardDueOn: '2024-03-02',
    dueOn: '2024-03-02',
    plannedOn: '2024-03-02',
  }
  const view = panel()
  await flushPromises()
  expect(view.get('[data-test="marking-due"]').text()).toContain(
    dayLabel('2024-03-02'),
  )
  expect(view.get('[data-test="marking-due"]').text()).toContain(
    dayLabel('2024-02-24'),
  )
  expect(view.get('[data-test="marking-due"]').text()).toContain('7 dni')
  expect(view.get('[data-test="marking-result"]').text()).toMatch(/brak/i)
  await view.get('[data-test="edit-chip"]').trigger('click')
  await view.get('details.consultation summary').trigger('click')
  await view.get('[name="vetNote"]').setValue('Odroczyć do kontroli')
  care.dueOn = null
  await view.get('form').trigger('submit')
  await flushPromises()
  expect(view.get('[data-test="marking-due"]').text()).toMatch(/bez daty/i)
  expect(view.text()).toContain('Odroczyć do kontroli')
  await view.get('[data-test="record-marking"]').trigger('click')
  await view.get('[name="markedOn"]').setValue('2024-03-04')
  await view.get('[name="markedNumber"]').setValue('616000000000050')
  await view.get('form').trigger('submit')
  await flushPromises()
  expect(view.get('[data-test="marking-result"]').text()).toContain(
    dayLabel('2024-03-04'),
  )
  expect(view.get('[data-test="marking-result"]').text()).toContain(
    '616000000000050',
  )
  view.unmount()
})

it('po utracie odczytu po zapisie ponawia tylko odczyt', async () => {
  const view = panel('quarantine')
  await flushPromises()
  await view.get('[name="startedOn"]').setValue('2024-02-01')
  call
    .mockResolvedValueOnce(undefined)
    .mockRejectedValueOnce('Błąd ponownego odczytu')
  await view.get('form').trigger('submit')
  await flushPromises()
  expect(view.emitted('saved')).toHaveLength(1)
  expect(view.get('[role="alert"]').text()).toContain('Błąd ponownego odczytu')
  await view.get('[role="alert"] button').trigger('click')
  await flushPromises()
  expect(
    call.mock.calls.filter(([command]) => command === 'save_care'),
  ).toHaveLength(1)
  expect(view.find('[role="alert"]').exists()).toBe(false)
  view.unmount()
})

it('pokazuje zapisany termin przy edycji przypomnienia, także przy częściowym wpisie o wykonaniu', async () => {
  care = {
    input: {
      ...empty,
      chipStatus: 'missing',
      startedOn: '2024-02-01',
      endedOn: '2024-02-18',
      vetNote: 'Termin przy kontroli',
      vetDueOn: '2024-03-01',
      markedOn: '2024-03-03',
    },
    standardDueOn: '2024-02-25',
    dueOn: null,
    plannedOn: '2024-03-01',
  }
  const view = panel('chip', 'markedNumber')
  await flushPromises()
  expect(document.activeElement).toBe(view.get('[name="markedNumber"]').element)
  expect(view.get('form').text()).toContain(dayLabel('2024-03-01'))
  await view.get('[data-test="cancel-care"]').trigger('click')
  expect(view.get('[data-test="quarantine-status"]').text()).toContain(
    'Upłynął zapisany okres',
  )
  expect(view.get('[data-test="marking-result"]').text()).toContain(
    dayLabel('2024-03-03'),
  )
  expect(view.get('[data-test="marking-result"]').text()).toContain(
    'numer czipa do uzupełnienia',
  )
  await view.get('details a').trigger('click')
  expect(call).toHaveBeenCalledWith('open_shelter_regulation')
  view.unmount()
})

it('pomija obecny czip zwierzęcia przy wpisie historycznym i podpowiada numer z konkretnego pobytu', async () => {
  const view = panel('chip')
  await view.setProps({ stay: { ...stay, endedOn: '2024-03-12' } })
  await flushPromises()
  await view.get('select').setValue('compliant')
  expect(view.find('[data-test="use-known-chip"]').exists()).toBe(false)
  care.input.admissionChip = 'NUMER-Z-HISTORII'
  await view.setProps({
    stay: { ...stay, id: 'starszy', endedOn: '2024-03-12' },
  })
  await flushPromises()
  await view.get('select').setValue('compliant')
  expect(view.get('[data-test="use-known-chip"]').text()).toContain(
    'NUMER-Z-HISTORII',
  )
  view.unmount()
})

it('przechowuje odczytany numer niezgodnego czipa i oddziela go od wszczepionego', async () => {
  const view = panel('chip')
  await flushPromises()
  await view.get('select').setValue('noncompliant')
  await view.get('[name="admissionChip"]').setValue('STARY-NUMER')
  await view.get('[name="markedOn"]').setValue('2024-04-09')
  await view.get('[name="markedNumber"]').setValue('NOWY-NUMER')
  await view.get('form').trigger('submit')
  await flushPromises()
  expect(care.input.admissionChip).toBe('STARY-NUMER')
  expect(view.text()).toContain('STARY-NUMER')
  expect(view.get('[data-test="marking-result"]').text()).toContain(
    'NOWY-NUMER',
  )
  expect(view.get('[data-test="marking-result"]').text()).toContain(
    dayLabel('2024-04-09'),
  )
  view.unmount()
})

it('prowadzi z braku obserwacji do nowego wpisu, a przy sprawdzeniu czipa do przypisanego pola', async () => {
  care.input = { ...empty, startedOn: '2024-02-01', chipStatus: 'missing' }
  const view = mount(CarePanel, {
    props: {
      stay,
      animalChip: null,
      focusTarget: 'quarantine',
      focusField: 'observations',
    },
    attachTo: document.body,
  })
  await flushPromises()
  expect(document.activeElement).toBe(
    view.get('[name="observationOn"]').element,
  )
  expect(view.findAll('[name="observationNote"]')).toHaveLength(1)
  await view.setProps({ focusTarget: 'chip', focusField: 'vetNote' })
  await flushPromises()
  expect(document.activeElement).toBe(view.get('[name="vetNote"]').element)
  await view.setProps({ focusField: 'chipStatus' })
  await flushPromises()
  expect(document.activeElement).toBe(view.get('[name="chipStatus"]').element)
  view.unmount()
})

it('pozwala zapisać przyszły początek i koniec kwarantanny', async () => {
  const view = panel('quarantine')
  await view.setProps({ currentDay: '2024-02-03' })
  await flushPromises()
  await view.get('[name="startedOn"]').setValue('2024-02-05')
  await view.get('[name="endedOn"]').setValue('2024-02-20')
  await view.get('form').trigger('submit')
  await flushPromises()
  expect(view.get('[data-test="quarantine-status"]').text()).toBe('Zaplanowana')
  expect(view.text()).toContain(dayLabel('2024-02-20'))
  view.unmount()
})

it('odróżnia plan, trwającą kwarantannę i upływ jej terminu na otwartej karcie', async () => {
  care.input = { ...empty, startedOn: '2024-02-03', endedOn: '2024-02-18' }
  const view = panel()
  await view.setProps({ currentDay: '2024-02-02' })
  await flushPromises()
  const status = view.get('[data-test="quarantine-status"]')
  expect(status.text()).toBe('Zaplanowana')
  await view.setProps({ currentDay: '2024-02-03' })
  expect(status.text()).toBe('W toku')
  await view.setProps({ currentDay: '2024-02-17' })
  expect(status.text()).toBe('W toku')
  await view.setProps({ currentDay: '2024-02-18' })
  expect(status.text()).toBe('Upłynął zapisany okres')
  view.unmount()
})

it('po wcześniejszym wypisie pozwala dopisać obserwację z pobytu i zachować pierwotny koniec planu', async () => {
  care.input = { ...empty, startedOn: '2024-02-01', endedOn: '2024-02-16' }
  const view = panel()
  await view.setProps({
    stay: { ...stay, endedOn: '2024-02-07' },
    currentDay: '2024-02-08',
  })
  await flushPromises()
  expect(view.get('[data-test="quarantine-status"]').text()).toBe(
    'Sprawdź datę zakończenia',
  )
  await view.get('[data-test="edit-quarantine"]').trigger('click')
  const end = view.get<HTMLInputElement>('[name="endedOn"]')
  await end.setValue('2024-02-15')
  expect(end.element.validity.rangeOverflow).toBe(true)
  await end.setValue('2024-02-16')
  expect(end.element.checkValidity()).toBe(true)
  await view.get('[data-test="add-observation"]').trigger('click')
  const observation = view.get<HTMLInputElement>('[name="observationOn"]')
  await observation.setValue('2024-02-08')
  expect(observation.element.validity.rangeOverflow).toBe(true)
  await observation.setValue('2024-02-06')
  await view.get('[name="observationNote"]').setValue('Zjadł posiłek.')
  await view.get('form').trigger('submit')
  await flushPromises()
  expect(view.text()).toContain('Zjadł posiłek.')
  expect(care.input.endedOn).toBe('2024-02-16')
  view.unmount()
})

it('ukrywa ostrzeżenie po poprawieniu dowolnej granicy kwarantanny i pozwala zapisać przebieg', async () => {
  care.input = { ...empty, startedOn: '2024-03-22', endedOn: '2024-04-06' }
  const view = panel('quarantine')
  await view.setProps({ stay: { ...stay, admittedOn: '2024-03-22' } })
  await flushPromises()
  const form = view.get('form')
  const notice = /co najmniej 15 dni od dnia przyjęcia/i
  expect(form.text()).not.toMatch(notice)
  await view.get('[name="startedOn"]').setValue('2024-03-24')
  expect(form.text()).toMatch(notice)
  await view.get('[name="endedOn"]').setValue('2024-04-08')
  expect(form.text()).not.toMatch(notice)
  await view.get('[name="startedOn"]').setValue('2024-03-25')
  expect(form.text()).toMatch(notice)
  await view.get('[name="startedOn"]').setValue('2024-03-24')
  expect(form.text()).not.toMatch(notice)
  await view.get('[name="startedOn"]').setValue('2024-03-22')
  await view.get('[name="endedOn"]').setValue('2024-04-05')
  expect(form.text()).toMatch(notice)
  await form.trigger('submit')
  await flushPromises()
  expect(view.find('form').exists()).toBe(false)
  expect(care.input.endedOn).toBe('2024-04-05')
  view.unmount()
})

it.each([
  [null, null, null, 'Brak wpisu o rozpoczęciu'],
  [null, '2024-02-16', null, 'Brak wpisu o rozpoczęciu'],
  ['2024-02-01', null, null, 'W toku'],
  ['2024-02-01', null, '2024-02-17', 'Brak daty zakończenia'],
] as const)(
  'pokazuje stan starszej karty z datami %s – %s i końcem pobytu %s',
  async (start, end, stayEnd, label) => {
    care.input = { ...empty, startedOn: start, endedOn: end }
    const view = panel()
    await view.setProps({
      currentDay: '2024-02-20',
      stay: { ...stay, endedOn: stayEnd },
    })
    await flushPromises()
    expect(view.get('[data-test="quarantine-status"]').text()).toBe(label)
    await view.get('[data-test="edit-quarantine"]').trigger('click')
    expect(view.get<HTMLInputElement>('[name="startedOn"]').element.value).toBe(
      start || '',
    )
    expect(view.get<HTMLInputElement>('[name="endedOn"]').element.value).toBe(
      end || '',
    )
    view.unmount()
  },
)

it.each([
  [null, null, '2024-03-01'],
  ['2024-02-22', null, '2024-02-22'],
  [null, '2024-03-05', '2024-03-05'],
] as const)(
  'zmiana końca kwarantanny odświeża plan czipowania z rezerwacją %s i terminem lekarza %s',
  async (bookedOn, vetDueOn, expectedPlan) => {
    const vetNote = vetDueOn ? 'Wizyta po kontroli.' : null
    const initialPlan = bookedOn || vetDueOn || '2024-02-23'
    care = {
      input: {
        ...empty,
        chipStatus: 'missing',
        startedOn: stay.admittedOn,
        endedOn: '2024-02-16',
        bookedOn,
        vetDueOn,
        vetNote,
      },
      standardDueOn: '2024-02-23',
      dueOn: vetDueOn || '2024-02-23',
      plannedOn: initialPlan,
    }
    const view = panel()
    await view.setProps({ currentDay: '2024-02-04' })
    await flushPromises()
    expect(view.findAll('dt').map((term) => term.text())).toContain(
      'Zakończenie kwarantanny',
    )
    expect(view.get('[data-test="planned-day"]').text()).toContain(
      dayLabel(initialPlan),
    )
    await view.get('[data-test="edit-quarantine"]').trigger('click')
    const start = view.get<HTMLInputElement>('[name="startedOn"]')
    const end = view.get<HTMLInputElement>('[name="endedOn"]')
    expect(end.element.labels?.[0].textContent?.trim()).toBe(
      'Zakończenie kwarantanny',
    )
    expect(start.element.value).toBe('2024-02-01')
    expect(end.element.value).toBe('2024-02-16')
    await start.setValue('2024-02-02')
    await end.setValue('2024-02-23')
    await view.get('form').trigger('submit')
    await flushPromises()
    expect(view.get('[data-test="quarantine-status"]').text()).toBe('W toku')
    expect(view.get('[data-test="planned-day"]').text()).toContain(
      dayLabel(expectedPlan),
    )
    expect(view.get('[data-test="marking-result"]').text()).toBe(
      'Brak wpisu o wykonaniu',
    )
    expect(care.input).toMatchObject({
      startedOn: '2024-02-02',
      endedOn: '2024-02-23',
      bookedOn,
      vetNote,
      vetDueOn,
      markedOn: null,
      markedNumber: null,
    })
    view.unmount()
  },
)

it('dopuszcza przyszły koniec kwarantanny, ale obserwację i wykonanie czipowania tylko do dzisiaj', async () => {
  care.input = {
    ...empty,
    startedOn: '2024-02-01',
    endedOn: '2024-02-16',
    chipStatus: 'missing',
  }
  const view = panel('quarantine', 'observations')
  await view.setProps({ currentDay: '2024-02-05' })
  await flushPromises()
  const observation = view.get<HTMLInputElement>('[name="observationOn"]')
  await observation.setValue('2024-02-06')
  await view.get('[name="observationNote"]').setValue('Pije wodę')
  expect(observation.element.validity.rangeOverflow).toBe(true)
  await view.get('form').trigger('submit')
  expect(call).not.toHaveBeenCalledWith('save_care', expect.anything())
  await view.setProps({ currentDay: '2024-02-06' })
  expect(observation.element.checkValidity()).toBe(true)
  await view.get('form').trigger('submit')
  await flushPromises()
  expect(view.text()).toContain('Pije wodę')
  await view.get('[data-test="record-marking"]').trigger('click')
  const markedOn = view.get<HTMLInputElement>('[name="markedOn"]')
  await markedOn.setValue('2024-02-07')
  expect(markedOn.element.validity.rangeOverflow).toBe(true)
  await view.get('form').trigger('submit')
  expect(care.input.markedOn).toBeNull()
  view.unmount()
})

it.each(['missing', 'noncompliant'])(
  'po pierwszym wyborze %s podstawia edytowalną datę czipowania i zapisuje zmianę w planie',
  async (status) => {
    care.input.endedOn = '2024-02-24'
    care.standardDueOn = '2024-03-02'
    const view = panel('chip')
    await flushPromises()
    await view.get('[name="chipStatus"]').setValue(status)
    expect(view.get('form').text()).toContain(dayLabel('2024-03-02'))
    expect(view.get('form').text()).toContain('7 dni')
    const planned = view.get<HTMLInputElement>('[name="bookedOn"]')
    expect(planned.element.labels?.[0].textContent?.trim()).toBe(
      'Planowany termin czipowania',
    )
    expect(planned.element.value).toBe('2024-03-02')
    expect(view.find('[data-test="choose-consultation"]').exists()).toBe(false)
    expect(view.find('[data-test="choose-booking"]').exists()).toBe(false)
    expect(
      (view.get('[name="markedOn"]').element as HTMLInputElement).value,
    ).toBe('')
    expect(
      (view.get('[name="markedNumber"]').element as HTMLInputElement).value,
    ).toBe('')
    await planned.setValue('2024-03-02')
    expect(view.find('[data-test="late-booking"]').exists()).toBe(false)
    await view.get('[name="bookedOn"]').setValue('2024-03-05')
    expect(view.get('[data-test="late-booking"]').text()).toContain(
      dayLabel('2024-03-02'),
    )
    care.plannedOn = '2024-03-05'
    await view.get('form').trigger('submit')
    await flushPromises()
    expect(care.input).toMatchObject({
      bookedOn: '2024-03-05',
      awaitingVet: false,
      vetNote: null,
      vetDueOn: null,
      markedOn: null,
      markedNumber: null,
    })
    expect(view.get('[data-test="marking-due"]').text()).toContain(
      dayLabel('2024-03-02'),
    )
    expect(view.get('[data-test="booked-day"]').text()).toContain(
      dayLabel('2024-03-05'),
    )
    expect(view.find('[data-test="late-booking"]').exists()).toBe(true)
    await view.get('[data-test="record-marking"]').trigger('click')
    expect(
      (view.get('[name="markedOn"]').element as HTMLInputElement).value,
    ).toBe('')
    expect(
      (view.get('[name="markedNumber"]').element as HTMLInputElement).value,
    ).toBe('')
    await view.get('[name="markedOn"]').setValue('2024-03-06')
    await view.get('[name="markedNumber"]').setValue('616000000000019')
    await view.get('form').trigger('submit')
    await flushPromises()
    expect(care.input).toMatchObject({
      bookedOn: '2024-03-05',
      markedOn: '2024-03-06',
      markedNumber: '616000000000019',
    })
    expect(view.find('[data-test="late-booking"]').exists()).toBe(false)
    view.unmount()
  },
)

it('pozwala wpisać zalecenie lekarza bez wcześniejszego zlecania konsultacji', async () => {
  care.input = { ...empty, chipStatus: 'missing', endedOn: '2024-02-24' }
  care.standardDueOn = care.dueOn = '2024-03-02'
  const view = panel('chip')
  await flushPromises()
  const advice = view.get<HTMLDetailsElement>('details.consultation')
  expect(advice.element.open).toBe(false)
  await advice.get('summary').trigger('click')
  expect(advice.element.open).toBe(true)
  await view
    .get('[name="vetNote"]')
    .setValue('Zaczekać do badania kontrolnego.')
  await view.get('[name="vetDueOn"]').setValue('2024-03-16')
  expect(view.get<HTMLInputElement>('[name="bookedOn"]').element.value).toBe(
    '2024-03-16',
  )
  await view.get('[name="bookedOn"]').setValue('2024-03-15')
  expect(view.find('[data-test="late-booking"]').exists()).toBe(false)
  call.mockRejectedValueOnce('Błąd zapisu')
  await view.get('form').trigger('submit')
  await flushPromises()
  expect(view.get('[role="alert"]').text()).toContain('Błąd zapisu')
  await view.get('form').trigger('submit')
  await flushPromises()
  expect(care.input).toMatchObject({
    awaitingVet: false,
    vetDueOn: '2024-03-16',
    vetNote: 'Zaczekać do badania kontrolnego.',
    bookedOn: '2024-03-15',
  })
  expect(view.get('[data-test="marking-due"]').text()).toContain(
    dayLabel('2024-03-16'),
  )
  expect(view.get('[data-test="booked-day"]').text()).toContain(
    dayLabel('2024-03-15'),
  )
  expect(view.get('[data-test="marking-result"]').text()).toMatch(/brak/i)
  view.unmount()
})

it('po konsultacji można zachować zwykły termin bez dopisywania zalecenia', async () => {
  care.input = {
    ...empty,
    chipStatus: 'missing',
    awaitingVet: true,
    bookedOn: '2024-03-01',
    endedOn: '2024-02-24',
  }
  care.standardDueOn = care.dueOn = '2024-03-02'
  const view = panel('chip', 'vetNote')
  await flushPromises()
  await view.get('[data-test="keep-standard-deadline"]').trigger('click')
  await view.get('form').trigger('submit')
  await flushPromises()
  expect(care.input).toMatchObject({
    awaitingVet: false,
    vetNote: null,
    vetDueOn: null,
    bookedOn: '2024-03-01',
  })
  expect(view.get('[data-test="marking-due"]').text()).toContain(
    dayLabel('2024-03-02'),
  )
  expect(view.find('[data-test="consultation-status"]').exists()).toBe(false)
  view.unmount()
})

it('otwarcie planu zachowuje stare zalecenie i wykonanie, a rezygnacja z odmiennego zalecenia wymaga jawnego wyboru', async () => {
  care.input = {
    ...empty,
    chipStatus: 'missing',
    endedOn: '2024-02-24',
    vetNote: 'Odroczyć o 2 tygodnie.',
    vetDueOn: '2024-03-16',
    markedOn: '2024-03-15',
    markedNumber: '616000000000012',
  }
  care.standardDueOn = '2024-03-02'
  care.dueOn = '2024-03-16'
  const original = structuredClone(care.input)
  const view = panel('chip', 'bookedOn')
  await flushPromises()
  expect(document.activeElement).toBe(view.get('[name="bookedOn"]').element)
  expect(
    (view.get('[name="markedOn"]').element as HTMLInputElement).value,
  ).toBe('2024-03-15')
  expect(
    (view.get('[name="markedNumber"]').element as HTMLInputElement).value,
  ).toBe('616000000000012')
  expect(
    (view.get('[name="vetNote"]').element as HTMLTextAreaElement).value,
  ).toBe('Odroczyć o 2 tygodnie.')
  await view.get('form').trigger('submit')
  await flushPromises()
  expect(care.input).toEqual(original)
  await view.get('[data-test="edit-chip"]').trigger('click')
  await view.get('[data-test="keep-standard-deadline"]').trigger('click')
  await view.get('[data-test="cancel-care"]').trigger('click')
  expect(care.input).toEqual(original)
  await view.get('[data-test="edit-chip"]').trigger('click')
  await view.get('[data-test="keep-standard-deadline"]').trigger('click')
  await view.get('form').trigger('submit')
  await flushPromises()
  expect(care.input).toEqual({ ...original, vetNote: null, vetDueOn: null })
  view.unmount()
})

it('zapisuje automatyczny plan bez fikcyjnej rezerwacji, także przed zakończeniem kwarantanny', async () => {
  const view = panel('chip')
  await flushPromises()
  await view.get('[name="chipStatus"]').setValue('missing')
  expect(view.get<HTMLInputElement>('[name="bookedOn"]').element.value).toBe('')
  await view.get('form').trigger('submit')
  await flushPromises()
  expect(care.input).toMatchObject({
    bookedOn: null,
    awaitingVet: false,
    markedOn: null,
    markedNumber: null,
  })
  expect(view.get('[data-test="planned-day"]').text()).toMatch(
    /7 dni po zakończeniu kwarantanny/i,
  )
  care.input.endedOn = '2024-02-24'
  care.standardDueOn = care.dueOn = care.plannedOn = '2024-03-02'
  await view.setProps({ stay: { ...stay, id: 'po-kwarantannie' } })
  await flushPromises()
  const planned = view.get<HTMLInputElement>('[name="bookedOn"]')
  expect(planned.element.value).toBe('2024-03-02')
  await planned.setValue('2024-02-28')
  await planned.setValue('')
  expect(planned.element.value).toBe('2024-03-02')
  await view.get('form').trigger('submit')
  await flushPromises()
  expect(care.input.bookedOn).toBeNull()
  expect(view.find('[data-test="booked-day"]').exists()).toBe(false)
  view.unmount()
})

it('przywrócenie automatycznej daty zmienia tylko plan po zapisaniu', async () => {
  care.input = {
    ...empty,
    chipStatus: 'missing',
    vetNote: 'Wrócić po kontroli.',
    vetDueOn: '2024-04-10',
    bookedOn: '2024-04-05',
  }
  care.dueOn = '2024-04-10'
  care.plannedOn = '2024-04-05'
  const view = panel('chip', 'bookedOn')
  await flushPromises()
  await view.get('[data-test="restore-auto-plan"]').trigger('click')
  expect(view.get<HTMLInputElement>('[name="bookedOn"]').element.value).toBe(
    '2024-04-10',
  )
  await view.get('[data-test="cancel-care"]').trigger('click')
  expect(care.input.bookedOn).toBe('2024-04-05')
  await view.get('[data-test="edit-chip"]').trigger('click')
  await view.get('[data-test="restore-auto-plan"]').trigger('click')
  await view.get('form').trigger('submit')
  await flushPromises()
  expect(care.input).toMatchObject({
    bookedOn: null,
    vetDueOn: '2024-04-10',
    vetNote: 'Wrócić po kontroli.',
    markedOn: null,
    markedNumber: null,
  })
  view.unmount()
})
