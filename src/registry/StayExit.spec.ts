import { mount, flushPromises } from '@vue/test-utils'
import { expect, it, vi } from 'vitest'
import { invoke } from '@tauri-apps/api/core'
import App from '../App.vue'
import StayExit from './StayExit.vue'
import { emptyHandover } from './api'
vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))

it('pozwala dopisać adres przy zwrocie właścicielowi', async () => {
  const stay = {
    ...emptyHandover(), id: 's1', admittedOn: '2024-01-02', endedOn: '2024-01-22',
    housing: null, municipality: null, condition: null,
  }
  const record = {
    stayId: 's1', revision: 1, endedOn: '2024-01-22', reason: 'release' as const,
    party: 'owner' as const, name: 'Ewa', surname: 'Lis', address: null, location: null, destinationNumber: null,
  }
  vi.mocked(invoke).mockResolvedValue(undefined)
  const view = mount(StayExit, { props: { stay, record, species: 'dog' } })
  await view.get('[data-test=edit-exit]').trigger('click')
  const address = view.get('[data-field=address]')
  expect(address.element.closest('fieldset')?.querySelector('legend')?.textContent)
    .toContain('Adres przy zwrocie (opcjonalnie)')
  await view.get('[data-field=location]').setValue('Puck')
  await address.setValue('Polna 8, 84-100')
  await view.get('form').trigger('submit')
  await flushPromises()
  expect(invoke).toHaveBeenCalledWith('save_stay_exit', {
    stayId: 's1', expectedRevision: 1,
    input: { endedOn: '2024-01-22', reason: 'release', party: 'owner', name: 'Ewa', surname: 'Lis',
      location: 'Puck', address: 'Polna 8, 84-100', destinationNumber: null },
  })
  view.unmount()
})

it('zamyka wybrany pobyt i usuwa zwierzę z widoku obecnych', async () => {
  let endedOn: string | null = null
  const visit = { id: 's1', admittedOn: '2024-01-02', housing: 'Woliera' }
  const animal = {
    animalId: 'stach',
    name: 'Stach',
    species: 'other',
    speciesLabel: 'Ptak',
    registryNumber: '1',
  }
  const row = () => ({ ...animal, currentStayId: endedOn ? null : 's1' })
  vi.mocked(invoke).mockImplementation(async (cmd, args) => {
    if (cmd === 'list_animals') return [row()]
    if (cmd === 'get_worklist') return []
    if (cmd === 'get_card')
      return {
        animal: row(),
        stays: [{ ...visit, endedOn }],
        exits: endedOn
          ? [{ stayId: 's1', reason: 'missing', revision: 1 }]
          : [],
      }
    if (cmd === 'save_stay_exit') {
      expect(args).toMatchObject({
        stayId: 's1',
        expectedRevision: 0,
        input: {
          endedOn: '2024-01-22',
          reason: 'missing',
          address: null,
          name: null,
          party: null,
        },
      })
      endedOn = '2024-01-22'
      return
    }
    throw Error(cmd)
  })
  const view = mount(App)
  await flushPromises()
  await view.get('[data-test=stay-status]').setValue('present')
  await view.get('tbody button').trigger('click')
  await flushPromises()
  await view.get('[data-test="edit-exit"]').trigger('click')
  await view.get('select[name="reason"]').setValue('release')
  await view.get('select[name="party"]').setValue('person')
  await view.get('input[name="exitName"]').setValue('Anna')
  await view.get('select[name="reason"]').setValue('missing')
  expect(view.find('input[name="exitName"]').exists()).toBe(false)
  await view.get('input[name="exitDay"]').setValue('2024-01-22')
  await view.get('form[data-test="exit-form"]').trigger('submit')
  await flushPromises()
  expect(view.text()).toContain('Zaginięcie')
  const readmit = () =>
    view.findAll('button').find((b) => b.text() === 'Przyjmij ponownie')!
  await readmit().trigger('click')
  expect(view.get('[data-test="back"]').text()).toContain('Stach')
  await view
    .findAll('button')
    .find((b) => b.text() === 'Anuluj')!
    .trigger('click')
  await flushPromises()
  expect(view.get('h1').text()).toBe('Stach')
  await view.get('[data-test="back"]').trigger('click')
  await flushPromises()
  expect(view.find('tbody').exists()).toBe(false)
  expect(view.get('.result-count').text()).toContain('0 kart')
  view.unmount()
})

it('otwiera brak adresu przy historycznym wydaniu i zachowuje nowy pobyt', async () => {
  const animal = {
    animalId: 'stach',
    name: 'Stach',
    species: 'other',
    speciesLabel: 'Ptak',
    registryNumber: 'P1',
    currentStayId: 'nowy',
  }
  const exit = {
    stayId: 'stary',
    endedOn: '2024-01-22',
    revision: 1,
    reason: 'release',
    party: 'person',
    name: 'Jan',
    surname: 'Nowak',
    location: 'Puck',
    address: null as string | null,
  }
  const issue = {
    animalId: 'stach',
    stayId: 'stary',
    admittedOn: '2024-01-02',
    target: 'exit',
    field: 'address',
    label: 'Uzupełnij szczegóły adresu nabywcy',
    source: 'art. 11b',
    kind: 'gap',
    dueOn: null,
  }
  let canSave = false
  vi.mocked(invoke).mockImplementation(async (cmd, args) => {
    if (cmd === 'list_animals') return [animal]
    if (cmd === 'get_worklist') return exit.address ? [] : [issue]
    if (cmd === 'get_card')
      return {
        animal,
        stays: [
          { id: 'nowy', admittedOn: '2024-03-01', endedOn: null },
          { id: 'stary', admittedOn: '2024-01-02', endedOn: exit.endedOn },
        ],
        exits: [{ ...exit }],
      }
    if (cmd === 'save_stay_exit') {
      expect(args).toMatchObject({
        stayId: 'stary',
        expectedRevision: 1,
        input: {
          reason: 'release',
          party: 'person',
          name: 'Jan',
          surname: 'Nowak',
          location: 'Puck',
          address: 'Polna 12/3, 84-100',
        },
      })
      if (!canSave) throw 'Zapis chwilowo niedostępny.'
      exit.address = 'Polna 12/3, 84-100'
      exit.revision++
      return
    }
    throw Error(cmd)
  })
  const view = mount(App, { attachTo: document.body })
  try {
    await flushPromises()
    await view.get('[data-test=open-work]').trigger('click')
    await view.get('[data-test="work-gaps"]').trigger('click')
    await view.get('[data-test="animal-group"] button').trigger('click')
    await view.get('[data-test="work-item"] button').trigger('click')
    await flushPromises()
    const visits = view.findAll('.stay')
    expect(visits[0].find('form[data-test="exit-form"]').exists()).toBe(false)
    expect(visits[1].isVisible()).toBe(true)
    expect(visits[0].isVisible()).toBe(false)
    const form = visits[1].get('form[data-test="exit-form"]')
    expect(view.get('.card-context h1').text()).toBe('Stach')
    expect(view.get('.card-context').text()).toMatch(/Ptak.*P1.*W schronisku/)
    expect(form.get('legend').text()).toBe('Poprawiasz wydanie z 22 stycznia 2024 r.')
    expect(form.get('.form-note').text()).toBe('Pobyt od 2 stycznia 2024 r. do 22 stycznia 2024 r.')
    expect(form.get('[type=submit]').text()).toBe('Zapisz dane wydania')
    const town = form.get<HTMLInputElement>('[data-field="location"]')
    const address = form.get('[data-field="address"]')
    const group = town.element.closest('fieldset')!
    expect(group.querySelector('legend')?.textContent).toBe(
      'Adres zamieszkania',
    )
    expect(address.element.closest('fieldset')).toBe(group)
    expect(town.element.value).toBe('Puck')
    expect(town.element.labels?.[0]?.textContent?.trim()).toBe('Miejscowość')
    expect(document.activeElement).toBe(address.element)
    await address.setValue('Polna 12/3, 84-100')
    await view.get('[data-tab=vet]').trigger('click')
    expect(view.get('[role=tabpanel]:not([hidden])').text()).toContain('Szczepienia · wszystkie pobyty')
    await view.get('[data-tab=general]').trigger('click')
    expect(form.isVisible()).toBe(true)
    await form.trigger('submit')
    await flushPromises()
    expect(form.get('[role=alert]').text()).toBe('Zapis chwilowo niedostępny.')
    expect((address.element as HTMLInputElement).value).toBe('Polna 12/3, 84-100')
    canSave = true
    await form.trigger('submit')
    await flushPromises()
    expect(visits[1].text()).toContain('Polna 12/3, 84-100')
    await view.get('[data-test="back"]').trigger('click')
    await flushPromises()
    expect(view.text()).toContain('Brak spraw do uzupełnienia')
  } finally {
    view.unmount()
  }
})
