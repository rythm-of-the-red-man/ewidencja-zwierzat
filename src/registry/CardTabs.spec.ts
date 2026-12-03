import { flushPromises, mount } from '@vue/test-utils'
import { describe, expect, it, vi } from 'vitest'
import { invoke } from '@tauri-apps/api/core'
import App from '../App.vue'
import AnimalCard from './AnimalCard.vue'
import PaperDischarge from './PaperDischarge.vue'
import { emptyHandover, type Card } from './api'
import type { ClinicalEntry } from './clinical'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))

const stay = {
  ...emptyHandover(),
  id: 'new',
  admittedOn: '2026-03-19',
  endedOn: null,
  housing: 'K4',
  municipality: 'Puck',
  condition: 'Dobry',
}
const card: Card = {
  animal: {
    animalId: 'stach',
    name: 'Stach',
    species: 'other',
    speciesLabel: 'Ptak',
    registryNumber: 'EW-1',
    chip: null,
    missingPhoto: null,
    currentStayId: 'new',
  },
  photoPreview: null,
  stays: [
    stay,
    {
      ...stay,
      id: 'old',
      admittedOn: '2025-03-19',
      endedOn: '2025-03-30',
      municipality: 'Hel',
    },
  ],
}
const tabs = '[role=tab]'
const visiblePanel = '[role=tabpanel]:not([hidden])'

describe('zakładki karty zwierzęcia', () => {
  it('rozdziela dane pobytu od opieki, zachowuje wybrany pobyt i szkic po przełączeniu klawiaturą', async () => {
    const view = mount(AnimalCard, { props: { card }, attachTo: document.body })
    try {
      const [admission, vet] = view.findAll(tabs)
      expect(view.findAll(tabs).map((t) => t.text())).toEqual([
        'Dane i pobyty',
        'Opieka weterynaryjna',
        'Sprawy (0)',
        'Dokumenty',
      ])
      expect(admission.attributes('aria-selected')).toBe('true')
      expect(view.get(visiblePanel).text()).toContain('Dane zwierzęcia')
      expect(view.get(visiblePanel).text()).not.toContain('Szczepienia')
      await view.get('[data-stay-choice=old]').trigger('click')
      await view
        .get(
          visiblePanel + ' .stay:not([hidden]) [data-test=edit-municipality]',
        )
        .trigger('click')
      await view.get('[name=municipality]').setValue('Gdynia')
      await admission.trigger('keydown', { key: 'ArrowRight' })
      await flushPromises()
      expect(document.activeElement).toBe(vet.element)
      expect(view.get(visiblePanel).attributes('id')).toBe(
        vet.attributes('aria-controls'),
      )
      expect(view.get(visiblePanel).text()).toContain(
        'Badania, leczenie i zabiegi',
      )
      expect(view.get(visiblePanel).text()).toContain('Szczepienia')
      expect(view.get(visiblePanel).text()).not.toContain('Dane przekazania')
      expect(
        view
          .get(visiblePanel + ' [data-stay-choice=old]')
          .attributes('aria-pressed'),
      ).toBe('true')
      await vet.trigger('keydown', { key: 'Home' })
      expect(
        view.get<HTMLInputElement>(visiblePanel + ' [name=municipality]')
          .element.value,
      ).toBe('Gdynia')
    } finally {
      view.unmount()
    }
  })

  it('otwarcie sprawy innego edytora pozostawia szkic czynności w poprzednim pobycie', async () => {
    const view = mount(AnimalCard, { props: { card, focusSerial: 1 } })
    await view.get('[data-tab=vet]').trigger('click')
    await view.get(visiblePanel + ' [data-stay-choice=old]').trigger('click')
    const clinical = view.get(
      visiblePanel + ' .stay:not([hidden]) .clinical-panel',
    )
    await clinical.get('[data-test=add-clinical]').trigger('click')
    await clinical.get('[name=kind]').setValue('exam')
    await clinical.get('[name=note]').setValue('Wynik w trakcie wpisywania')
    await view.setProps({
      focusSerial: 2,
      focus: { stayId: 'new', target: 'housing', field: null },
    })
    expect(view.get('[role=tab][aria-selected=true]').text()).toBe(
      'Dane i pobyty',
    )
    await view.get('[data-tab=vet]').trigger('click')
    await view.get(visiblePanel + ' [data-stay-choice=old]').trigger('click')
    expect(
      view.get<HTMLTextAreaElement>(
        visiblePanel + ' .stay:not([hidden]) [name=note]',
      ).element.value,
    ).toBe('Wynik w trakcie wpisywania')
    view.unmount()
  })

  it('z Terminy trafia do wykonania zaleconej kontroli w zakładce weterynaryjnej', async () => {
    const entry: ClinicalEntry = {
      id: 'plan',
      stayId: 'new',
      revision: 1,
      kind: 'deworming',
      on: '2026-06-01',
      note: 'Odrobaczenie',
      external: false,
      dueOn: '2026-06-12',
      followUpOf: null,
    }
    let saved = false
    vi.mocked(invoke).mockImplementation(async (cmd, args) => {
      if (cmd === 'list_animals') return [card.animal]
      if (cmd === 'get_worklist')
        return saved
          ? []
          : [
              {
                animalId: 'stach',
                stayId: 'new',
                admittedOn: stay.admittedOn,
                target: 'clinical',
                field: 'plan',
                kind: 'upcoming',
                dueOn: '2026-06-12',
                label: 'Kontrola po odrobaczeniu',
                source: 'Zalecenie lekarza',
              },
            ]
      if (cmd === 'get_card')
        return {
          ...card,
          clinical: [
            entry,
            ...(saved
              ? [
                  {
                    ...entry,
                    id: 'done',
                    kind: 'checkup',
                    followUpOf: 'plan',
                    dueOn: null,
                  },
                ]
              : []),
          ],
        }
      if (cmd === 'save_clinical_entry') {
        expect(args).toMatchObject({
          stayId: 'new',
          input: {
            kind: 'checkup',
            followUpOf: 'plan',
            note: 'Kontrola wykonana',
          },
        })
        saved = true
      }
    })
    const view = mount(App, { attachTo: document.body })
    try {
      await flushPromises()
      await view.get('[data-test=open-work]').trigger('click')
    await view.get('[data-test=work-deadlines]').trigger('click')
      await view.get('[data-test=work-item] button').trigger('click')
      await flushPromises()
      expect(view.get('[role=tab][aria-selected=true]').text()).toBe(
        'Opieka weterynaryjna',
      )
      const note = view.get(visiblePanel + ' .clinical-panel [name=note]')
      expect(note.element.closest('details')?.open).toBe(true)
      expect(document.activeElement).toBe(note.element)
      await note.setValue('Kontrola wykonana')
      await view.get(visiblePanel + ' .clinical-panel form').trigger('submit')
      await flushPromises()
      expect(saved).toBe(true)
      expect(view.get('[role=tab][aria-selected=true]').text()).toBe(
        'Opieka weterynaryjna',
      )
      await view.get('[data-test=back]').trigger('click')
      await flushPromises()
      expect(view.find('[data-test=work-item]').exists()).toBe(false)
    } finally {
      view.unmount()
    }
  })
})

const releasedDog: Card = {
  ...card,
  animal: { ...card.animal, species: 'dog', speciesLabel: 'Pies' },
  exits: [
    {
      stayId: 'old',
      endedOn: '2025-03-30',
      reason: 'release',
      revision: 1,
      party: null,
      name: null,
      surname: null,
      location: null,
      address: null,
      destinationNumber: null,
    },
  ],
}

it('udostępnia ponowne przyjęcie nad zakładkami po zakończeniu pobytu i respektuje podgląd oraz śmierć', async () => {
  vi.mocked(invoke).mockResolvedValue([])
  const closed = {
    ...releasedDog,
    animal: { ...releasedDog.animal, currentStayId: null },
    stays: [releasedDog.stays[1]],
  }
  const view = mount(AnimalCard, { props: { card: closed } })
  try {
    const readmit = view.get('.return-animal')
    expect(readmit.element.compareDocumentPosition(view.get('[role=tablist]').element) &
      Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()
    await readmit.trigger('click')
    expect(view.emitted('returnAnimal')).toHaveLength(1)
    await view.setProps({ allowReadmission: false })
    expect(view.find('.return-animal').exists()).toBe(false)
    await view.setProps({
      allowReadmission: true,
      card: { ...closed, exits: [{ ...closed.exits![0], reason: 'death' }] },
    })
    expect(view.find('.return-animal').exists()).toBe(false)
    expect(view.find('.discharge-shortcut').exists()).toBe(false)
  } finally {
    view.unmount()
  }
})

it('skrót starego wydania otwiera przekazaną wersję i zapis papierowy, a wydruk nie zmienia historii', async () => {
  const document = { formatVersion: 1, sections: [], missing: [] }
  const copies = [
    { version: 2, createdOn: '2025-03-31', handedOn: null, document },
    { version: 1, createdOn: '2025-03-30', handedOn: '2025-03-30', document },
  ]
  vi.mocked(invoke).mockClear().mockImplementation(async (command) => {
    if (command === 'list_discharge_versions') return copies
    if (command === 'list_paper_discharges')
      return [{ id: 'papier', handedOn: '2025-03-30', recordedOn: '2025-04-01',
        note: null, scans: [{ id: 'skan', name: 'Kopia z podpisem.pdf', format: 'pdf' }] }]
    return []
  })
  const view = mount(AnimalCard, {
    props: { card: releasedDog },
    attachTo: window.document.body,
  })
  try {
    const shortcut = view.get('a[aria-label^="Wypis z tego wydania"]')
    await shortcut.trigger('click')
    await flushPromises()
    const visit = view.get(visiblePanel + ' .stay:not([hidden])')
    expect(window.document.activeElement?.textContent).toContain('Dokumenty wydania z 30.03.2025')
    expect(visit.get('[data-version="1"]').attributes('aria-pressed')).toBe('true')
    expect(visit.get('.version-list').text()).toContain('Przekazano 30.03.2025')
    expect(visit.get('[data-test=paper-discharge]').text()).toContain('Kopia z podpisem.pdf')
    await visit.get('[data-test=open-pdf]').trigger('click')
    await flushPromises()
    await visit.get('[aria-label="Otwórz skan Kopia z podpisem.pdf"]').trigger('click')
    await flushPromises()
    expect(invoke).toHaveBeenCalledWith('open_discharge_pdf', { stayId: 'old', version: 1 })
    expect(invoke).toHaveBeenCalledWith('open_paper_scan', { stayId: 'old', id: 'papier', scanId: 'skan' })
    await visit.get('[data-test=toggle-discharge]').trigger('click')
    await visit.get('[data-test=toggle-paper-discharge]').trigger('click')
    await shortcut.trigger('click')
    await flushPromises()
    expect(visit.get('[data-test=toggle-paper-discharge]').attributes('aria-expanded')).toBe('true')
    expect(visit.get('[data-test=toggle-discharge]').attributes('aria-expanded')).toBe('true')
    expect(view.emitted('changed')).toBeUndefined()
    expect(vi.mocked(invoke).mock.calls.map(([cmd]) => cmd)).not.toContain('issue_discharge')
    expect(vi.mocked(invoke).mock.calls.map(([cmd]) => cmd)).not.toContain('confirm_discharge')
    await view.setProps({ focusSerial: 1, focus: { stayId: 'old', target: 'discharge', field: null } })
    await flushPromises()
    expect(visit.get('[data-version="2"]').attributes('aria-pressed')).toBe('true')
    expect(window.document.activeElement).toBe(visit.get('[name=handedOn]').element)
  } finally {
    view.unmount()
  }
})

it('po błędzie otwarcia sprawy o kopię ponawia właściwy pobyt i ustawia fokus w sekcji wypisu', async () => {
  let canOpen = false
  vi.mocked(invoke).mockClear().mockImplementation(async (command) => {
    if (command === 'list_animals') return [releasedDog.animal]
    if (command === 'get_worklist') return [{
      animalId: releasedDog.animal.animalId, stayId: 'old', admittedOn: '2025-03-19',
      target: 'discharge', field: 'verifyCopy', label: 'Sprawdź, czy przekazano wypis i zachowano kopię',
      kind: 'gap', dueOn: null, source: '',
    }]
    if (command === 'get_card') {
      if (!canOpen) throw 'Ewidencja chwilowo niedostępna.'
      return releasedDog
    }
    return []
  })
  const view = mount(App, { attachTo: document.body })
  try {
    await flushPromises()
    await view.get('[data-test=open-work]').trigger('click')
    await view.get('[data-test=work-gaps]').trigger('click')
    await view.get('[data-test=animal-group] button').trigger('click')
    await view.get('[data-test=work-item] button').trigger('click')
    await flushPromises()
    const retry = view.get('[role=alert] button')
    expect(document.activeElement).toBe(retry.element)
    canOpen = true
    await retry.trigger('click')
    await flushPromises()
    expect(
      view
        .get(visiblePanel + ' .stay:not([hidden]) [data-test=toggle-discharge]')
        .attributes('aria-expanded'),
    ).toBe('true')
    expect(view.getComponent(PaperDischarge).props('open')).toBe(true)
    expect(document.activeElement).toBe(
      view.get(visiblePanel + ' .stay:not([hidden]) [data-test=discharge-panel] > h4').element,
    )
    expect(view.text()).toContain('Brak zachowanej kopii PDF z tego wydania')
    expect(view.text()).toContain('Brak wpisu o przekazaniu papierowego wypisu')
    expect(invoke).not.toHaveBeenCalledWith('preview_discharge', { stayId: 'old' })
    expect(view.get('[role=tab][aria-selected=true]').text()).toBe(
      'Dane i pobyty',
    )
  } finally {
    view.unmount()
  }
})

it('zmiana zakładki w trakcie składania PDF nie otwiera już ukrytego wypisu', async () => {
  const renderer = await import('./dischargePdf')
  let finish!: (pdf: string) => void
  const render = vi.spyOn(renderer, 'renderDischargePdf').mockImplementation(
    () =>
      new Promise((resolve) => {
        finish = resolve
      }),
  )
  vi.mocked(invoke)
    .mockClear()
    .mockImplementation(async (cmd) => {
      if (cmd === 'list_discharge_versions') return []
      if (cmd === 'preview_discharge')
        return { formatVersion: 1, sections: [], missing: [] }
    })
  const view = mount(AnimalCard, {
    props: {
      card: {
        ...card,
        animal: { ...card.animal, species: 'cat', speciesLabel: 'Kot' },
      },
      focus: { stayId: 'new', target: 'discharge', field: null },
      focusSerial: 1,
    },
  })
  try {
    await flushPromises()
    await view.get('[data-test=preview-pdf]').trigger('click')
    expect(render).toHaveBeenCalledTimes(1)
    await view.get('[data-tab=vet]').trigger('click')
    finish('nieaktualny-podgląd')
    await flushPromises()
    expect(invoke).not.toHaveBeenCalledWith(
      'preview_discharge_pdf',
      expect.anything(),
    )
  } finally {
    view.unmount()
    render.mockRestore()
  }
})

it('otwiera sprawę skanu w archiwalnym pobycie mimo ponownego przyjęcia psa', async () => {
  vi.mocked(invoke)
    .mockClear()
    .mockImplementation(async (command) => {
      if (command === 'list_paper_discharges')
        return [
          {
            id: 'later',
            recordedOn: '2025-04-04',
            handedOn: '2025-04-01',
            note: null,
            scans: [],
          },
          {
            id: 'paper',
            recordedOn: '2025-03-31',
            handedOn: '2025-03-30',
            note: null,
            scans: [],
          },
        ]
      throw Error(command)
    })
  const view = mount(AnimalCard, {
    attachTo: document.body,
    props: {
      card: releasedDog,
      focus: { stayId: 'old', target: 'paperDischarge', field: 'paper' },
      focusSerial: 1,
    },
  })
  try {
    await flushPromises()
    expect(
      view
        .get(visiblePanel + ' [data-stay-choice=old]')
        .attributes('aria-pressed'),
    ).toBe('true')
    expect(view.getComponent(PaperDischarge).props()).toMatchObject({
      stayId: 'old',
      focusId: 'paper',
      open: true,
      active: true,
      archivedOnly: false,
    })
    expect(invoke).toHaveBeenCalledWith('list_paper_discharges', {
      stayId: 'old',
    })
    expect(document.activeElement).toBe(
      view.get(visiblePanel + ' [data-test=paper-discharge] article p[tabindex]').element,
    )
    expect(document.activeElement?.textContent).toContain('30.03.2025')
    expect(invoke).not.toHaveBeenCalledWith(
      'preview_discharge',
      expect.anything(),
    )
  } finally {
    view.unmount()
  }
})

it.each([
  ['paperDischarge', 'list_paper_discharges', 'papier'],
  ['discharge', 'list_discharge_versions', null],
] as const)('spóźniony odczyt %s pozostawia fokus na wybranej zakładce', async (target, operation, field) => {
  let finish!: (rows: object[]) => void
  vi.mocked(invoke).mockImplementation(async (command) => {
    if (command === operation) return new Promise((resolve) => { finish = resolve })
    return []
  })
  const view = mount(AnimalCard, {
    props: { card: releasedDog, focus: { stayId: 'old', target, field }, focusSerial: 1 },
    attachTo: document.body,
  })
  try {
    await flushPromises()
    expect(document.activeElement?.closest('.stay')?.hasAttribute('hidden')).toBe(false)
    const vet = view.get<HTMLButtonElement>('[data-tab=vet]')
    vet.element.focus()
    await vet.trigger('click')
    finish(target === 'paperDischarge'
      ? [{ id: 'papier', handedOn: null, recordedOn: '2025-03-30', note: null, scans: [] }]
      : [{ version: 1, createdOn: '2025-03-30', handedOn: null,
        document: { formatVersion: 1, sections: [], missing: [] } }])
    await flushPromises()
    expect(document.activeElement).toBe(vet.element)
  } finally {
    view.unmount()
  }
})

it('otwiera adres w dawnym wydaniu i przywraca fokus do sprawy, sąsiedniej pozycji lub pustej listy', async () => {
  const historical = {
    ...releasedDog,
    exits: [{ ...releasedDog.exits![0], party: 'person' as const, name: 'Jan', surname: 'Nowak' }],
  }
  const oldAddress = {
    animalId: 'stach', stayId: 'old', admittedOn: '2025-03-19', target: 'exit' as const,
    field: 'address', label: 'Uzupełnij adres odbiorcy', kind: 'gap' as const, source: '', dueOn: null,
  }
  const photo = { ...oldAddress, stayId: 'new', target: 'photo' as const, field: null, label: 'Dodaj zdjęcie' }
  const view = mount(AnimalCard, {
    props: { card: historical, items: [oldAddress, photo] },
    attachTo: document.body,
  })
  try {
    expect(view.get('h1').text()).toBe('Stach')
    expect(view.get(visiblePanel).text()).not.toContain('EW-1')
    expect(view.get(visiblePanel).find('.document-actions').exists()).toBe(false)
    expect(view.get('[data-tab=issues]').text()).toBe('Sprawy (2)')
    await view.get('[data-tab=issues]').trigger('click')
    const rows = view.findAll(visiblePanel + ' [data-test=work-item]')
    expect(rows[0].text()).toContain('Zakończony pobyt od 19.03.2025')
    expect(rows[1].text()).toContain('Cała karta')
    const addressLink = rows[0].get('button')
    await addressLink.trigger('click')
    await flushPromises()
    expect(document.activeElement?.getAttribute('data-field')).toBe('address')
    await view.get(visiblePanel + ' [data-field=address]').setValue('Słoneczna 10')
    await view.get('[data-test=back-to-card-issues]').trigger('click')
    expect(document.activeElement).toBe(addressLink.element)
    await addressLink.trigger('click')
    expect(document.activeElement?.getAttribute('data-field')).toBe('address')
    expect((document.activeElement as HTMLInputElement).value).toBe('Słoneczna 10')
    await view.setProps({ items: [photo] })
    await view.get('[data-test=back-to-card-issues]').trigger('click')
    expect(document.activeElement).toBe(view.get(visiblePanel + ' [data-test=work-item] button').element)
    await view.get(visiblePanel + ' [data-test=work-item] button').trigger('click')
    await flushPromises()
    expect(document.activeElement?.getAttribute('data-test')).toBe('attach')
    await view.setProps({ items: [] })
    await view.get('[data-test=back-to-card-issues]').trigger('click')
    expect(document.activeElement).toBe(view.get(visiblePanel + ' h2').element)
    expect(view.get(visiblePanel).text()).toContain('Brak otwartych spraw')
    await view.setProps({ issuesAvailable: false })
    expect(view.get('[data-tab=issues]').text()).toBe('Sprawy')
    expect(view.get(visiblePanel).text()).not.toContain('Brak otwartych spraw')
  } finally { view.unmount() }
})

it('chroni edycję po zmianie działu i przed ponownym przyjęciem, także po przełączeniu zakładki', async () => {
  const closed = {
    ...card, animal: { ...card.animal, currentStayId: null },
    stays: [card.stays[1]],
  }
  const view = mount(AnimalCard, { props: { card: closed }, attachTo: document.body })
  const leave = vi.fn()
  try {
    await view.get('[data-test=edit-municipality]').trigger('click')
    await view.get('[name=municipality]').setValue('Tczew')
    await view.get('[data-tab=documents]').trigger('click')
    expect(view.get(visiblePanel).findAll('.document-actions')).toHaveLength(2)
    const readmit = view.get<HTMLButtonElement>('.return-animal')
    view.vm.requestLeave(readmit.element, leave)
    await view.vm.$nextTick()
    expect(view.get('dialog button').element).toBe(document.activeElement)
    await view.get('dialog button').trigger('click')
    expect(leave).not.toHaveBeenCalled()
    expect(document.activeElement).toBe(readmit.element)
    await readmit.trigger('click')
    expect(view.emitted('returnAnimal')).toBeUndefined()
    await view.get('dialog button + button').trigger('click')
    expect(view.emitted('returnAnimal')).toHaveLength(1)
    await view.get('[data-tab=general]').trigger('click')
    expect(view.find('[name=municipality]').exists()).toBe(false)
    view.vm.requestLeave(readmit.element, leave)
    expect(leave).toHaveBeenCalledTimes(1)
  } finally { view.unmount() }
})

it('powrót z Dokumentów zachowuje datę przekazania wybranej wersji i rozpoczęty wpis papierowy', async () => {
  const snapshot = { formatVersion: 1, sections: [], missing: [] }
  vi.mocked(invoke).mockClear().mockImplementation(async (command) => {
    if (command === 'list_discharge_versions') return [
      { version: 2, createdOn: '2025-03-31', handedOn: null, document: snapshot },
      { version: 1, createdOn: '2025-03-30', handedOn: '2025-03-30', document: snapshot },
    ]
    return []
  })
  const view = mount(AnimalCard, { props: { card: releasedDog }, attachTo: document.body })
  try {
    await view.get('.discharge-shortcut').trigger('click')
    await flushPromises()
    await view.get('[data-version="2"]').trigger('click')
    const date = view.get('[data-test=discharge-panel] [name=handedOn]')
    await date.setValue('2025-04-04')
    await view.get('[data-test=add-paper-discharge]').trigger('click')
    await view.get('[name=scanLater]').setValue(true)
    await view.get('[name=paperNote]').setValue('Kopia do odszukania')
    await view.get('[data-tab=documents]').trigger('click')
    const link = view.get(visiblePanel + ' a')
    expect(link.element.closest('li')?.textContent).toContain('30.03.2025')
    await link.trigger('click')
    await flushPromises()
    expect(view.get('[data-version="2"]').attributes('aria-pressed')).toBe('true')
    expect(date.element).toHaveProperty('value', '2025-04-04')
    expect(view.get('[name=paperNote]').element).toHaveProperty('value', 'Kopia do odszukania')
    expect(vi.mocked(invoke).mock.calls.map(([cmd]) => cmd)).not.toContain('confirm_discharge')
    expect(vi.mocked(invoke).mock.calls.map(([cmd]) => cmd)).not.toContain('issue_discharge')
  } finally { view.unmount() }
})

it('czeka na wynik zapisu pobytu przed możliwością opuszczenia karty', async () => {
  let finish!: () => void
  vi.mocked(invoke).mockImplementation(async (command) => {
    if (command === 'save_stay_detail') return new Promise<void>((resolve) => { finish = resolve })
    return []
  })
  const view = mount(AnimalCard, { props: { card } })
  try {
    await view.get('[data-test=edit-municipality]').trigger('click')
    const field = view.get('[name=municipality]')
    await field.setValue('Gdańsk')
    await view.get('.stay form').trigger('submit')
    const leave = vi.fn()
    view.vm.requestLeave(field.element as HTMLElement, leave)
    await view.vm.$nextTick()
    expect(leave).not.toHaveBeenCalled()
    expect(view.find('dialog').exists()).toBe(false)
    expect(view.get('[data-tab=documents]').attributes('disabled')).toBeDefined()
    expect(view.emitted('busy')?.at(-1)).toEqual([true])
    finish()
    await flushPromises()
    expect(view.emitted('busy')?.at(-1)).toEqual([false])
    view.vm.requestLeave(undefined, leave)
    expect(leave).toHaveBeenCalledTimes(1)
  } finally { view.unmount() }
})

it('odnajduje zachowany wypis po korekcie wydania i prowadzi do archiwum tylko do odczytu', async () => {
  const snapshot = { formatVersion: 1, sections: [], missing: [] }
  vi.mocked(invoke).mockClear().mockImplementation(async (cmd) => cmd === 'list_discharge_versions'
    ? [{ version: 1, createdOn: '2025-03-30', handedOn: null, document: snapshot }] : [])
  const corrected: Card = {
    ...releasedDog, stays: releasedDog.stays.map((stay) => ({ ...stay, hasStoredDischarge: stay.id === 'old' })),
    exits: [{ ...releasedDog.exits![0], reason: 'missing' }],
  }
  const view = mount(AnimalCard, { props: { card: corrected }, attachTo: document.body })
  try {
    await view.get('[data-tab=documents]').trigger('click')
    const link = view.get(visiblePanel + ' a')
    expect(link.text()).toContain('archiwalne wypisy')
    expect(link.element.closest('li')?.textContent).toContain('Pobyt zakończony 30.03.2025')
    await link.trigger('click')
    await flushPromises()
    expect(document.activeElement?.textContent).toContain('Archiwalne dokumenty pobytu')
    expect(view.get(visiblePanel + ' [data-version="1"]').attributes('aria-pressed')).toBe('true')
    expect(view.find('[data-test=new-discharge-preview]').exists()).toBe(false)
    expect(invoke).not.toHaveBeenCalledWith('preview_discharge', expect.anything())
  } finally { view.unmount() }
})
