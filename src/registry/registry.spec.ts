import { mount, flushPromises } from '@vue/test-utils'
import { beforeEach, expect, it, vi } from 'vitest'
import App from '../App.vue'
import { invoke } from '@tauri-apps/api/core'
vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))
const call = vi.mocked(invoke)
const missing = {
  label: 'Dodaj zdjęcie',
  source: '§ 11 pkt 7',
  animalId: 'a',
  stayId: 's',
}
const row = {
  animalId: 'a',
  species: 'cat',
  speciesLabel: 'Kot',
  name: 'Luna',
  registryNumber: 'K/001',
  chip: null,
  currentStayId: 's',
  missingPhoto: missing,
}
beforeEach(() => {
  call.mockReset().mockImplementation(async (cmd) => {
    if (cmd === 'get_worklist') return []
    if (cmd === 'list_animals') return []
    if (cmd === 'admit_animal') return { animalId: 'a', stayId: 's' }
    if (cmd === 'get_card')
      return { animal: row, stays: [], photoPreview: null }
    throw new Error('Nieoczekiwana komenda: ' + cmd)
  })
})
it('po błędzie otwarcia daje dostęp do pomocy bez kartoteki i ponawia też odczyt spraw', async () => {
  let blocked = true
  let workReads = 0
  call.mockImplementation(async (cmd) => {
    if (cmd === 'get_worklist') workReads++
    if (cmd === 'open_recovery_resource') return
    if (blocked) throw 'Struktura bazy jest niezgodna z tą wersją aplikacji.'
    return cmd === 'list_animals' ? [row] : []
  })
  const view = mount(App)
  await flushPromises()
  expect(view.get('[role=alert]').text()).toContain('Struktura bazy')
  expect(view.find('[data-test=new]').exists()).toBe(false)
  expect(view.find('[role=search]').exists()).toBe(false)
  expect(view.get('[data-test=open-work]').attributes('disabled')).toBeDefined()
  expect(view.text()).not.toContain('Kartoteka jest pusta')
  for (const target of ['releases', 'folder', 'issues']) {
    await view.get(`[data-test=recovery-${target}]`).trigger('click')
    await flushPromises()
    expect(call).toHaveBeenCalledWith('open_recovery_resource', { target })
  }
  expect(view.get('[data-test=recovery-details]').text()).toContain(
    'Struktura bazy',
  )
  expect(view.get('[data-test=recovery-details]').text()).not.toContain('Luna')
  const before = workReads
  blocked = false
  await view.get('[data-test=recovery-retry]').trigger('click')
  await flushPromises()
  expect(workReads).toBeGreaterThan(before)
  expect(view.text()).toContain('Luna')
  expect(view.find('[data-test=recovery-folder]').exists()).toBe(false)
  expect(
    view.get('[data-test=open-work]').attributes('disabled'),
  ).toBeUndefined()
  view.unmount()
})

it('gdy nie uda się otworzyć folderu, zachowuje pierwotny błąd i możliwość ponowienia', async () => {
  call.mockImplementation(async (cmd) => {
    if (cmd === 'open_recovery_resource') throw 'Nie można otworzyć folderu.'
    throw 'Nie można odczytać formatu bazy.'
  })
  const view = mount(App)
  await flushPromises()
  await view.get('[data-test=recovery-folder]').trigger('click')
  await flushPromises()
  expect(view.text()).toContain('Nie można otworzyć folderu.')
  expect(view.text()).toContain('Nie można odczytać formatu bazy.')
  expect(
    view.get('[data-test=recovery-retry]').attributes('disabled'),
  ).toBeUndefined()
  view.unmount()
})

it('błąd wyszukiwania po otwarciu bazy nie blokuje kartoteki', async () => {
  const view = mount(App)
  await flushPromises()
  call.mockRejectedValueOnce('Nie udało się wyszukać zwierzęcia.')
  await view.get('#search').setValue('Figa')
  await view.get('[role=search]').trigger('submit')
  await flushPromises()
  expect(view.get('[role=alert]').text()).toContain('Nie udało się wyszukać')
  expect(view.find('[data-test=recovery-retry]').exists()).toBe(false)
  expect(
    view.get('[data-test=open-settings]').attributes('disabled'),
  ).toBeUndefined()
  expect(view.get('#search').element).toHaveProperty('value', 'Figa')
  view.unmount()
})

it('po odmowie dostępu do schowka umożliwia ręczne skopiowanie opisu', async () => {
  call.mockRejectedValue('Brak historii migracji.')
  const view = mount(App, { attachTo: document.body })
  await flushPromises()
  await view.get('[data-test=recovery-copy]').trigger('click')
  await flushPromises()
  expect(view.get('[role=status]').text()).toContain('Ctrl+C')
  expect(window.getSelection()?.toString()).toContain('Brak historii migracji.')
  view.unmount()
})

it('wybiera gatunek i zachowuje formularz po błędzie zapisu', async () => {
  const view = mount(App)
  await view.get('[data-test="new"]').trigger('click')
  const species = view.get('select[name="species"]')
  expect(species.element.closest('fieldset')).toBe(
    view.get('[name="admittedOn"]').element.closest('fieldset'),
  )

  expect((species.element as HTMLSelectElement).value).toBe('')
  expect(species.findAll('option').map((o) => o.text())).toEqual([
    'Wybierz gatunek',
    'Pies',
    'Kot',
    'Inny gatunek',
  ])
  await species.setValue('other')
  expect(view.text()).not.toContain('15 dni kwarantanny')
  await view.get('[name="speciesName"]').setValue('   ')
  await view.get('form').trigger('submit')
  expect(call.mock.calls.some(([cmd]) => cmd === 'admit_animal')).toBe(false)
  await view.get('[name="speciesName"]').setValue('królik')
  call.mockRejectedValueOnce('Błąd zapisu')
  await view.get('form').trigger('submit')
  await flushPromises()
  expect(view.text()).toContain('Błąd zapisu')
  expect(
    (view.get('[name="speciesName"]').element as HTMLInputElement).value,
  ).toBe('królik')
  expect(call).toHaveBeenCalledWith('admit_animal', {
    input: expect.objectContaining({ species: 'other', speciesName: 'królik' }),
  })
  await species.setValue('cat')
  expect(view.text()).toContain('15 dni kwarantanny')
  await view.get('form').trigger('submit')
  await flushPromises()
  expect(call).toHaveBeenCalledWith('admit_animal', {
    input: expect.objectContaining({ species: 'cat', speciesName: null }),
  })
})
it('otwiera właściwą kartę z braku, anuluje i dodaje zdjęcie', async () => {
  let saved = false
  let cancelled = true
  call.mockImplementation(async (cmd) => {
    const animal = { ...row, missingPhoto: saved ? null : missing }
    if (cmd === 'get_worklist') return []
    if (cmd === 'list_animals') return [animal]
    if (cmd === 'get_card') return { animal, stays: [], photoPreview: null }
    if (cmd === 'choose_and_attach_photo') {
      if (cancelled) {
        cancelled = false
        return 'cancelled'
      }
      saved = true
      return 'saved'
    }
  })
  const view = mount(App)
  await flushPromises()
  await view.get('[data-test=missing-filter]').setValue(true)
  await view.get('[data-test="open-missing"]').trigger('click')
  await flushPromises()
  expect(call).toHaveBeenCalledWith('get_card', { animalId: 'a' })
  expect(view.get('[data-test="attach"]').attributes('aria-label')).toBe(
    'Dodaj zdjęcie',
  )
  const help = view.get('button[aria-label="Pomoc: Fotografia zwierzęcia"]')
  await help.trigger('click')
  expect(
    view.get('[id="' + help.attributes('aria-controls') + '"]').text(),
  ).toContain('§ 11 pkt 7')
  await view.get('[data-test="attach"]').trigger('click')
  await flushPromises()
  expect(view.text()).toContain('Dodaj zdjęcie')
  await view.get('[data-test="attach"]').trigger('click')
  await flushPromises()
  await view.get('[data-test="back"]').trigger('click')
  await flushPromises()
  expect(view.get<HTMLInputElement>('[data-test=missing-filter]').element.checked).toBe(true)
  expect(view.get('.result-count').text()).toContain('0 kart')
})

it('przyjmuje psa w systemowym WebView bez funkcji randomUUID', async () => {
  vi.stubGlobal('crypto', {
    getRandomValues: crypto.getRandomValues.bind(crypto),
  })
  try {
    const view = mount(App)
    await flushPromises()
    await view.get('[data-test="new"]').trigger('click')
    await view.get('select[name="species"]').setValue('dog')
    await view.get('form').trigger('submit')
    await flushPromises()
    expect(call).toHaveBeenCalledWith('admit_animal', {
      input: expect.objectContaining({
        species: 'dog',
        requestId: expect.stringMatching(/^[a-f0-9]{32}$/),
      }),
    })
  } finally {
    vi.unstubAllGlobals()
  }
})

it('podpowiada edytowalne imię i numer na życzenie', async () => {
  const view = mount(App)
  await view.get('[data-test="new"]').trigger('click')
  await view.get('select[name="species"]').setValue('cat')
  expect(view.text()).toContain('Identyfikator pomieszczenia, kojca lub klatki')
  await view.get('[data-test="generate-name"]').trigger('click')
  expect(view.get<HTMLInputElement>('[name="name"]').element.value.length).toBeGreaterThan(0)
  expect(view.find('[data-test="generate-name"]').exists()).toBe(false)
  await view.get('[name="name"]').setValue('Pestka')
  expect(view.find('[data-test="generate-name"]').exists()).toBe(false)
  call.mockResolvedValueOnce('EW-000001')
  await view.get('[data-test="generate-number"]').trigger('click')
  await flushPromises()
  expect(
    (view.get('[name="registryNumber"]').element as HTMLInputElement).value,
  ).toBe('EW-000001')
  await view.get('[name="registryNumber"]').setValue('K/27')
  await view.get('form').trigger('submit')
  await flushPromises()
  expect(call).toHaveBeenCalledWith('admit_animal', {
    input: expect.objectContaining({
      name: 'Pestka',
      registryNumber: 'K/27',
      generateNumber: false,
    }),
  })
})

it('zapisuje okoliczności przyjęcia bez odrębnego pola odłowienia', async () => {
  const view = mount(App)
  await view.get('[data-test="new"]').trigger('click')
  await view.get('[name="species"]').setValue('dog')
  expect(view.find('[name="captureConfirmed"]').exists()).toBe(false)
  await view.get('[name="senderKind"]').setValue('organization')
  await view.get('[name="senderName"]').setValue('Błędny wybór')
  await view.get('[name="senderKind"]').setValue('unknown')
  expect(view.find('[name="senderName"]').exists()).toBe(false)
  await view.get('[name="arrivalNote"]').setValue('Odłowienie przy dworcu')
  await view.get('[name="municipality"]').setValue('Gmina A')
  await view.get('form').trigger('submit')
  await flushPromises()
  expect(call).toHaveBeenCalledWith('admit_animal', {
    input: expect.objectContaining({
      senderKind: 'unknown',
      senderName: null,
      arrivalNote: 'Odłowienie przy dworcu',
      municipality: 'Gmina A',
    }),
  })
})

it('uzupełnia dane przekazania dla wskazanego pobytu', async () => {
  const stay = {
    id: 's1',
    admittedOn: '2024-11-29',
    endedOn: null,
    senderKind: 'unknown',
    captureConfirmed: true,
    arrivalNote: 'Przy stacji',
    municipality: 'Gmina A',
  }
  call.mockImplementation(async (cmd) => {
    if (cmd === 'get_worklist') return []
    if (cmd === 'list_animals') return [row]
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
    if (cmd === 'get_card')
      return { animal: row, photoPreview: null, stays: [stay] }
    if (cmd === 'save_handover') return
    throw Error(cmd)
  })
  const view = mount(App)
  await flushPromises()
  await view.get('[data-test="open-missing"]').trigger('click')
  await flushPromises()
  expect(view.text()).toContain('Dane przekazującego do uzupełnienia')
  expect(view.text()).not.toContain('Po odłowieniu')
  await view.get('[data-test="edit-handover"]').trigger('click')
  await view.get('[name="senderKind"]').setValue('person')
  expect(view.find('[name="senderLocation"]').exists()).toBe(false)
  await view.get('[name="senderName"]').setValue('Jan Nowak')
  await view.get('form').trigger('submit')
  expect(call).toHaveBeenCalledWith('save_handover', {
    stayId: 's1',
    input: expect.objectContaining({
      senderKind: 'person',
      senderName: 'Jan Nowak',
    }),
  })
})

it('zapisuje zakład pochodzenia obok danych przewoźnika przy przyjęciu', async () => {
  const view = mount(App)
  await view.get('[data-test="new"]').trigger('click')
  await view.get('[name=species]').setValue('dog')
  await view.get('[name=senderKind]').setValue('organization')
  await view.get('[name=senderName]').setValue('Przewoźnik testowy')
  expect(view.find('[name=originPlace]').exists()).toBe(false)
  expect(view.find('[name=originEstablishment]').exists()).toBe(true)
  await view.get('[name=originEstablishment]').setValue(true)
  await view.get('[name=originPlace]').setValue('Zakład w Pucku')
  await view.get('[name=originNumber]').setValue('PL-X/12')
  await view.get('form').trigger('submit')
  await flushPromises()
  expect(call).toHaveBeenCalledWith('admit_animal', {
    input: expect.objectContaining({
      senderName: 'Przewoźnik testowy',
      originEstablishment: true,
      originPlace: 'Zakład w Pucku',
      originNumber: 'PL-X/12',
    }),
  })
})

it('otwiera brak numeru zakładu w zakończonym pobycie nawet przy brakującym przekazującym', async () => {
  const { default: AnimalCard } = await import('./AnimalCard.vue')
  const { emptyHandover } = await import('./api')
  const stay = {
    ...emptyHandover(),
    id: 's',
    admittedOn: '2025-02-01',
    endedOn: null,
    condition: null,
    housing: null,
    municipality: null,
  }
  const view = mount(AnimalCard, {
    attachTo: document.body,
    props: {
      card: {
        animal: { ...row, species: 'other', speciesLabel: 'Królik' },
        photoPreview: null,
        stays: [
          stay,
          {
            ...stay,
            id: 'arch',
            admittedOn: '2024-12-01',
            endedOn: '2024-12-12',
            originEstablishment: true,
            originPlace: 'Zakład w Pucku',
          },
        ],
      },
      focus: { stayId: 'arch', target: 'handover', field: 'originNumber' },
    },
  })
  try {
    const number = view.get('[name=originNumber]')
    expect(document.activeElement).toBe(number.element)
    await number.setValue('PL-X/12')
    await view
      .getComponent({ name: 'StayHandover' })
      .get('form')
      .trigger('submit')
    expect(call).toHaveBeenCalledWith('save_handover', {
      stayId: 'arch',
      input: expect.objectContaining({
        originPlace: 'Zakład w Pucku',
        originNumber: 'PL-X/12',
      }),
    })
  } finally {
    view.unmount()
  }
})

it('odświeża gminę w wybranym pobycie na karcie zwierzęcia', async () => {
  const animal = { ...row, species: 'other', speciesLabel: 'Królik' }
  const visits = [
    { id: 's', admittedOn: '2025-01-03', endedOn: null, municipality: 'Puck' },
    {
      id: 'poprzedni',
      admittedOn: '2024-12-01',
      endedOn: '2024-12-15',
      municipality: 'Hel',
    },
  ]
  call.mockImplementation(async (cmd, args) => {
    if (cmd === 'list_animals') return [animal]
    if (cmd === 'get_worklist') return []
    if (cmd === 'get_card')
      return { animal, photoPreview: null, stays: structuredClone(visits) }
    if (cmd === 'save_stay_detail') {
      expect(args).toEqual({
        stayId: 'poprzedni',
        field: 'municipality',
        value: 'Rumia',
      })
      visits[1].municipality = 'Rumia'
      return
    }
    throw Error(cmd)
  })
  const view = mount(App)
  await flushPromises()
  await view.get('[data-test="open-missing"]').trigger('click')
  await flushPromises()
  const [current, previous] = view.findAll('.stay')
  expect(current.element.hasAttribute('hidden')).toBe(false)
  expect(previous.element.hasAttribute('hidden')).toBe(true)
  const archive = view.get('[data-stay-choice="poprzedni"]')
  await archive.trigger('click')
  expect(archive.attributes('aria-pressed')).toBe('true')
  expect(current.element.hasAttribute('hidden')).toBe(true)
  expect(previous.element.hasAttribute('hidden')).toBe(false)
  await previous.get('[data-test="edit-municipality"]').trigger('click')
  await previous.get('[name="municipality"]').setValue('Rumia')
  await previous.get('form').trigger('submit')
  await flushPromises()
  expect(previous.element.hasAttribute('hidden')).toBe(false)
  expect(previous.text()).toContain('Rumia')
  expect(current.text()).toContain('Puck')
  view.unmount()
})

it('nadaje wygenerowany numer starszej karcie bez nadpisywania imienia', async () => {
  let saved = false
  call.mockImplementation(async (cmd) => {
    const animal = { ...row, registryNumber: saved ? 'EW-000017' : null }
    if (cmd === 'get_worklist') return []
    if (cmd === 'list_animals') return [animal]
    if (cmd === 'get_card') return { animal, photoPreview: null, stays: [] }
    if (cmd === 'suggest_registry_number') return 'EW-000017'
    if (cmd === 'fill_identity') {
      saved = true
      return
    }
    throw Error(cmd)
  })
  const view = mount(App)
  await flushPromises()
  await view.get('[data-test="open-missing"]').trigger('click')
  await flushPromises()
  await view
    .getComponent({ name: 'MissingIdentity' })
    .get('button')
    .trigger('click')
  expect(view.find('[name="name"]').exists()).toBe(false)
  await view.get('[data-test="generate-number"]').trigger('click')
  await flushPromises()
  await view.get('form').trigger('submit')
  await flushPromises()
  expect(call).toHaveBeenCalledWith('fill_identity', {
    animalId: 'a',
    name: null,
    number: 'EW-000017',
    generateNumber: true,
  })
  expect(view.text()).toContain('EW-000017')
})

it('przypomina o brakującym adresie również dla osoby prywatnej', async () => {
  const { default: StayHandover } = await import('./StayHandover.vue')
  const view = mount(StayHandover, {
    props: {
      stay: {
        id: 's',
        admittedOn: '2024-11-29',
        endedOn: null,
        condition: null,
        housing: null,
        senderKind: 'person',
        senderName: 'Jan Nowak',
        senderLocation: null,
        senderAddress: null,
        arrivalNote: null,
        municipality: null,
      },
    },
  })
  expect(view.text()).toContain('Dane przekazującego do uzupełnienia')
  expect(view.text()).not.toContain('Po odłowieniu')
})

it('rozpoczyna uzupełnianie braków od świeżego formularza po anulowaniu lub zapisie', async () => {
  const { default: MissingIdentity } = await import('./MissingIdentity.vue')
  const view = mount(MissingIdentity, {
    props: {
      animal: { ...row, species: 'cat', name: null, registryNumber: null },
    },
  })
  await view.get('button').trigger('click')
  await view.get('[name="name"]').setValue('Porzucone imię')
  await view
    .findAll('button')
    .find((b) => b.text() === 'Anuluj')!
    .trigger('click')
  await view.get('button').trigger('click')
  expect((view.get('[name="name"]').element as HTMLInputElement).value).toBe('')
  call.mockResolvedValueOnce(undefined)
  await view.get('[name="name"]').setValue('Pestka')
  await view.get('form').trigger('submit')
  await flushPromises()
  await view.setProps({
    animal: { ...row, species: 'cat', name: 'Pestka', registryNumber: null },
  })
  await view.get('button').trigger('click')
  expect(view.get('.primary').attributes('disabled')).toBeDefined()
})

it('pokazuje błąd ponownego odczytu zapisanej karty i umożliwia ponowienie odczytu', async () => {
  let reads = 0
  call.mockImplementation(async (cmd) => {
    if (cmd === 'get_worklist') return []
    if (cmd === 'list_animals') return [row]
    if (cmd === 'get_card') {
      if (++reads === 2) throw 'Błąd odczytu karty'
      return { animal: row, photoPreview: null, stays: [] }
    }
    if (cmd === 'choose_and_attach_photo') return 'saved'
    throw Error(cmd)
  })
  const view = mount(App)
  await flushPromises()
  await view.get('[data-test="open-missing"]').trigger('click')
  await flushPromises()
  await view.get('[data-test="attach"]').trigger('click')
  await flushPromises()
  expect(view.get('[role="alert"]').text()).toContain('Błąd odczytu karty')
  await view.get('[role="alert"] button').trigger('click')
  await flushPromises()
  expect(view.find('[role="alert"]').exists()).toBe(false)
  expect(reads).toBe(3)
})

it('przelicza daty na otwartej karcie i odświeża terminy po korekcie przyjęcia', async () => {
  let admittedOn = '2024-11-29'
  let quarantineEnd = '2024-12-14'
  let markingDue = '2024-12-21'
  call.mockImplementation(async (cmd, args) => {
    if (cmd === 'list_animals') return [row]
    if (cmd === 'get_card')
      return {
        animal: row,
        photoPreview: null,
        stays: [{ id: 's', admittedOn, endedOn: null, senderKind: 'unknown' }],
      }
    if (cmd === 'get_worklist')
      return [
        {
          stayId: 's',
          animalId: 'a',
          admittedOn,
          kind: 'overdue',
          target: 'chip',
          field: 'markedOn',
          label: 'Oznakuj zwierzę',
          source: 'Termin',
          dueOn: markingDue,
        },
      ]
    if (cmd === 'get_care')
      return {
        input: {
          startedOn: admittedOn,
          endedOn: quarantineEnd,
          observations: [],
          chipStatus: 'missing',
          markedOn: null,
          markedNumber: null,
        },
        dueOn: markingDue,
        standardDueOn: markingDue,
        plannedOn: markingDue,
      }
    if (cmd === 'save_stay_detail') {
      expect(args).toEqual({
        stayId: 's',
        field: 'admittedOn',
        value: '2024-12-19',
      })
      admittedOn = '2024-12-19'
      quarantineEnd = '2025-01-03'
      markingDue = '2025-01-10'
      return
    }
    throw Error(cmd)
  })
  const view = mount(App)
  await flushPromises()
  await view.get('[data-test="open-missing"]').trigger('click')
  await flushPromises()
  const vetTab = view.get('[data-tab=vet]')
  const generalTab = view.get('[data-tab=general]')
  const activePanel = () => view.get('[role=tabpanel]:not([hidden])')
  await vetTab.trigger('click')
  await flushPromises()
  await activePanel()
    .findAll('summary')
    .find((s) => s.text() === 'Kwarantanna i oznakowanie')!
    .trigger('click')
  expect(activePanel().get('[data-test="planned-day"]').text()).toContain(
    '21.12.2024',
  )
  await activePanel().get('[data-test="edit-quarantine"]').trigger('click')
  await generalTab.trigger('click')
  expect(
    activePanel().get('[data-test="edit-admittedOn"]').attributes('disabled'),
  ).toBeDefined()
  await vetTab.trigger('click')
  await activePanel().get('[data-test="cancel-care"]').trigger('click')
  await generalTab.trigger('click')
  await activePanel().get('[data-test="edit-admittedOn"]').trigger('click')
  await vetTab.trigger('click')
  expect(
    activePanel().get('[data-test="edit-quarantine"]').attributes('disabled'),
  ).toBeDefined()
  await generalTab.trigger('click')
  const field = activePanel().get<HTMLInputElement>('[name="admittedOn"]')
  expect(field.element.type).toBe('date')
  expect(field.element.value).toBe('2024-11-29')
  await field.setValue('2024-12-19')
  await activePanel().get('.stay form').trigger('submit')
  await flushPromises()
  expect(activePanel().get('.stay h3').text()).toContain('19.12.2024')
  await vetTab.trigger('click')
  expect(activePanel().get('.care-panel').text()).toContain('3.01.2025')
  expect(activePanel().get('[data-test="planned-day"]').text()).toContain(
    '10.01.2025',
  )
  await view.get('[data-tab=issues]').trigger('click')
  expect(activePanel().get('.work-items').text()).toContain('10.01.2025')
  view.unmount()
})
