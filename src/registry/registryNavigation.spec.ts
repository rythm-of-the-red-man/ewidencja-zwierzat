import { enableAutoUnmount, flushPromises, mount } from '@vue/test-utils'
import { afterEach, expect, it, vi } from 'vitest'
import App from '../App.vue'
import { registry, type AnimalRow, type WorkItem } from './api'

enableAutoUnmount(afterEach)
afterEach(() => vi.restoreAllMocks())

const figa: AnimalRow = {
  animalId: 'figa',
  species: 'dog',
  speciesLabel: 'Pies',
  name: 'Figa',
  registryNumber: 'EW-108',
  chip: '12345',
  currentStayId: null,
  missingPhoto: null,
}
const gap: WorkItem = {
  animalId: 'figa',
  stayId: 'old',
  admittedOn: '2025-01-03',
  kind: 'gap',
  target: 'exit',
  field: 'recipientAddress',
  label: 'Uzupełnij adres odbiorcy',
  source: 'Wydanie',
  dueOn: null,
}

async function setup(items: WorkItem[] = []) {
  vi.spyOn(registry, 'worklist').mockResolvedValue(items)
  vi.spyOn(registry, 'list').mockImplementation(async (q) =>
    !q || q === figa.chip ? [figa] : [],
  )
  vi.spyOn(registry, 'card').mockResolvedValue({
    animal: figa,
    stays: [],
    photoPreview: null,
  })
  const view = mount(App, {
    attachTo: document.body,
    global: {
      stubs: {
        AnimalCard: {
          name: 'AnimalCard',
          props: ['card', 'focus'],
          template: '<h1>{{ card.animal.name }}</h1>',
        },
      },
    },
  })
  await flushPromises()
  return view
}

it('rozszerza zakres z tym samym czipem i pozwala wyczyścić pusty wynik globalny', async () => {
  const view = await setup()
  await view.get('[data-test=stay-status]').setValue('present')
  await view.get('[data-test=missing-filter]').setValue(true)
  await view.get('#search').setValue(figa.chip)
  await view.get('form[role=search]').trigger('submit')
  await flushPromises()
  expect(
    view.get<HTMLSelectElement>('[data-test=stay-status]').element.value,
  ).toBe('present')
  await view.get('[data-test=search-all]').trigger('click')
  expect(view.get<HTMLButtonElement>('tbody button').text()).toBe('Figa')
  expect(
    view.get<HTMLSelectElement>('[data-test=stay-status]').element.value,
  ).toBe('all')
  expect(
    view.get<HTMLInputElement>('[data-test=missing-filter]').element.checked,
  ).toBe(false)
  expect(view.get<HTMLInputElement>('#search').element.value).toBe(figa.chip)
  await view.get('#search').setValue('inna')
  await view.get('form[role=search]').trigger('submit')
  await flushPromises()
  expect(view.get('.empty').text()).toContain('we wszystkich kartach')
  expect(view.find('[data-test=search-all]').exists()).toBe(false)
  await view.get('[data-test=clear-search]').trigger('click')
  await flushPromises()
  expect(document.activeElement).toBe(view.get('#search').element)
  expect(view.get('tbody').text()).toContain('Figa')
})

it('po powrocie przywraca fokus, pozycję i zapytanie z kartoteki', async () => {
  const view = await setup()
  await view.get('#search').setValue(figa.chip)
  await view.get('form[role=search]').trigger('submit')
  await flushPromises()
  const before = vi.spyOn(window, 'scrollY', 'get').mockReturnValue(320)
  const scroll = vi.spyOn(window, 'scrollTo').mockImplementation(() => {})
  await view.get('tbody button').trigger('click')
  await flushPromises()
  before.mockReturnValue(0)
  await view.get('[data-test=back]').trigger('click')
  await flushPromises()
  expect(document.activeElement).toBe(view.get('tbody button').element)
  expect(scroll).toHaveBeenCalledWith(0, 320)
  expect(view.get<HTMLInputElement>('#search').element.value).toBe(figa.chip)
})

it('po błędzie otwiera ponownie tę samą sprawę i wraca do następnej lub pustej listy', async () => {
  const next = { ...gap, field: 'recipientName', label: 'Uzupełnij odbiorcę' }
  const view = await setup([gap, next])
  vi.mocked(registry.card).mockRejectedValueOnce(
    'Nie udało się odczytać karty.',
  )
  await view.get('[data-test=open-work]').trigger('click')
  await view.get('[data-test=work-gaps]').trigger('click')
  await view.get('.group-toggle').trigger('click')
  await view.get('[data-test=work-item] button').trigger('click')
  await flushPromises()
  await view.get('[role=alert] button').trigger('click')
  await flushPromises()
  const card = view.getComponent({ name: 'AnimalCard' })
  expect(card.props('focus')).toMatchObject({
    stayId: 'old',
    field: 'recipientAddress',
  })
  expect(registry.card).toHaveBeenCalledTimes(2)
  vi.mocked(registry.worklist).mockResolvedValue([next])
  await view.get('[data-test=back]').trigger('click')
  await flushPromises()
  expect(document.activeElement).toBe(
    view.get('[data-test=work-item] button').element,
  )
  await view.get('[data-test=work-item] button').trigger('click')
  await flushPromises()
  vi.mocked(registry.worklist).mockResolvedValue([])
  await view.get('[data-test=back]').trigger('click')
  await flushPromises()
  expect(document.activeElement?.textContent).toContain(
    'Brak spraw do uzupełnienia',
  )
})

it('błąd odczytu kartoteki ponawia tylko listę', async () => {
  const view = await setup()
  vi.mocked(registry.list).mockRejectedValueOnce('Błąd odczytu kartoteki')
  await view.get('#search').setValue(figa.chip)
  await view.get('form[role=search]').trigger('submit')
  await flushPromises()
  await view.get('[role=alert] button').trigger('click')
  await flushPromises()
  expect(view.get('tbody').text()).toContain('Figa')
  expect(registry.card).not.toHaveBeenCalled()
})

it('podgląda bieżący pobyt i wraca do szkicu pod ten sam przycisk', async () => {
  const view = await setup()
  const current = { ...figa, currentStayId: 'bieżący' }
  vi.mocked(registry.list).mockResolvedValue([current])
  vi.mocked(registry.card).mockResolvedValue({
    animal: current,
    stays: [],
    photoPreview: null,
  })
  await view.get('[data-test=new]').trigger('click')
  await view.get('[name=chip]').setValue(figa.chip)
  await view.get('[name=housing]').setValue('K-12')
  const button = (label: string) =>
    view.findAll('button').find((b) => b.text() === label)!
  await button('Sprawdź w kartotece').trigger('click')
  await flushPromises()
  await view.get('input[name=candidate]').setValue(true)
  await button('Otwórz bieżący pobyt').trigger('click')
  await flushPromises()
  expect(view.get('h1').text()).toBe('Figa')
  await view.get('[data-test=back]').trigger('click')
  expect(document.activeElement).toBe(button('Otwórz bieżący pobyt').element)
  await button('Wróć do formularza przyjęcia').trigger('click')
  expect(view.get<HTMLInputElement>('[name=housing]').element.value).toBe(
    'K-12',
  )
  expect(view.get<HTMLInputElement>('[name=chip]').element.value).toBe(
    figa.chip,
  )
})

it('po wyjściu z wyboru karty pomija spóźnioną odpowiedź podglądu', async () => {
  const view = await setup()
  const current = { ...figa, currentStayId: 'bieżący' }
  vi.mocked(registry.list).mockResolvedValue([current])
  let resolve!: (value: Awaited<ReturnType<typeof registry.card>>) => void
  vi.mocked(registry.card).mockImplementationOnce(
    () =>
      new Promise((done) => {
        resolve = done
      }),
  )
  await view.get('[data-test=new]').trigger('click')
  await view.get('[name=chip]').setValue(figa.chip)
  const button = (label: string) =>
    view.findAll('button').find((b) => b.text() === label)!
  await button('Sprawdź w kartotece').trigger('click')
  await flushPromises()
  await view.get('input[name=candidate]').setValue(true)
  await button('Otwórz bieżący pobyt').trigger('click')
  await button('Wróć do formularza przyjęcia').trigger('click')
  resolve({ animal: current, stays: [], photoPreview: null })
  await flushPromises()
  expect(view.get('h1').text()).toBe('Przyjęcie zwierzęcia')
  expect(view.get<HTMLInputElement>('[name=chip]').element.value).toBe(
    figa.chip,
  )
})

it('po anulowaniu ponownego przyjęcia od razu przywraca otwartą wcześniej kartę', async () => {
  const view = await setup()
  await view.get('tbody button').trigger('click')
  await flushPromises()
  view.getComponent({ name: 'AnimalCard' }).vm.$emit('returnAnimal')
  await view.vm.$nextTick()
  expect(view.get('h1').text()).toBe('Kolejny pobyt')
  await view.get('[data-test=back]').trigger('click')
  await flushPromises()
  expect(view.get('h1').text()).toBe('Figa')
  expect(view.find('[name=admittedOn]').exists()).toBe(false)
  expect(registry.card).toHaveBeenCalledTimes(1)
})

it('po zamknięciu ostatniej sprawy pierwszego zwierzęcia ustawia fokus na sprawie następnego', async () => {
  const other = {
    ...gap,
    animalId: 'zuzia',
    stayId: 'inna',
    label: 'Uzupełnij zdjęcie Zuzi',
  }
  const view = await setup([gap, other])
  vi.mocked(registry.list).mockResolvedValue([
    figa,
    { ...figa, name: 'Zuzia', animalId: 'zuzia' },
  ])
  await view.get('[data-test=open-work]').trigger('click')
  await view.get('[data-test=work-gaps]').trigger('click')
  await view.get('[data-test=animal-group] button').trigger('click')
  await view.get('[data-test=work-item] button').trigger('click')
  await flushPromises()
  vi.mocked(registry.worklist).mockResolvedValue([other])
  await view.get('[data-test=back]').trigger('click')
  await flushPromises()
  expect(document.activeElement?.textContent?.trim()).toBe(other.label)
  expect(view.get('.group-toggle').attributes('aria-expanded')).toBe('true')
})

it('chroni górny powrót i potwierdza zapis także po chwilowym błędzie odczytu zapisanej karty', async () => {
  const view = await setup()
  let resolve!: (receipt: { animalId: string; stayId: string }) => void
  const save = vi.spyOn(registry, 'admit').mockImplementation(
    () =>
      new Promise((done) => {
        resolve = done
      }),
  )
  vi.mocked(registry.card).mockRejectedValueOnce('Karta chwilowo niedostępna')
  await view.get('[data-test=new]').trigger('click')
  await view.get('[name=species]').setValue('dog')
  const back = view.get('[data-test=back]')
  await back.trigger('click')
  expect(view.get('dialog h2').text()).toBe('Opuścić formularz przyjęcia?')
  const resume = view.get('dialog .primary')
  expect(document.activeElement).toBe(resume.element)
  await resume.trigger('click')
  expect(document.activeElement).toBe(back.element)
  await view.get('.admission-form').trigger('submit')
  expect(back.attributes('disabled')).toBeDefined()
  await back.trigger('click')
  expect(view.find('dialog').exists()).toBe(false)
  resolve({ animalId: figa.animalId, stayId: 's3' })
  await flushPromises()
  expect(view.find('.admission-form').exists()).toBe(false)
  expect(view.get('.save-notice').text()).toContain('Przyjęcie zapisane')
  await view.get('[role=alert] button').trigger('click')
  await flushPromises()
  expect(view.get('h1').text()).toBe('Figa')
  expect(view.get('.save-notice').text()).toContain('Przyjęcie zapisane')
  expect(save).toHaveBeenCalledTimes(1)
})

it('łączy status, brak zdjęcia i frazę oraz zachowuje je po powrocie z konkretnej karty', async () => {
  const view = await setup()
  const missingPhoto = {
    label: 'Dodaj zdjęcie',
    source: 'Fotografia',
    animalId: 'figa',
    stayId: 's1',
  }
  const inShelter = {
    ...figa,
    animalId: 'figa-1',
    currentStayId: 's1',
    missingPhoto,
  }
  const offsite = { ...inShelter, animalId: 'figa-2', currentStayId: null }
  const withPhoto = { ...inShelter, animalId: 'figa-3', missingPhoto: null }
  vi.mocked(registry.list).mockResolvedValue([inShelter, offsite, withPhoto])
  vi.mocked(registry.card).mockResolvedValue({
    animal: inShelter,
    stays: [],
    photoPreview: null,
  })
  await view.get('#search').setValue('Figa')
  await view.get('form[role=search]').trigger('submit')
  await flushPromises()
  await view.get('[data-test=stay-status]').setValue('present')
  await view.get('[data-test=missing-filter]').setValue(true)
  expect(view.findAll('tbody tr')).toHaveLength(1)
  expect(view.get('tbody').text()).toContain('Brak zdjęcia')
  const photoLink = '[data-test=open-missing]'
  expect(view.get(photoLink).text()).toBe('Zdjęcie w karcie')
  await view.get(photoLink).trigger('click')
  await flushPromises()
  expect(registry.card).toHaveBeenCalledWith('figa-1')
  await view.get('[data-test=back]').trigger('click')
  await flushPromises()
  expect(document.activeElement).toBe(view.get(photoLink).element)
  expect(
    view.get<HTMLSelectElement>('[data-test=stay-status]').element.value,
  ).toBe('present')
  expect(
    view.get<HTMLInputElement>('[data-test=missing-filter]').element.checked,
  ).toBe(true)
  expect(view.get<HTMLInputElement>('#search').element.value).toBe('Figa')
})

it('szuka po przerwie, a starszy wynik nie zastępuje nowej frazy zatwierdzonej Enterem', async () => {
  const view = await setup()
  vi.useFakeTimers()
  try {
    let finish!: (rows: AnimalRow[]) => void
    vi.mocked(registry.list)
      .mockClear()
      .mockImplementation(async (q) => {
        if (q === 'Fi')
          return new Promise<AnimalRow[]>((resolve) => {
            finish = resolve
          })
        return [figa]
      })
    await view.get('#search').setValue('F')
    await vi.advanceTimersByTimeAsync(100)
    await view.get('#search').setValue('Fi')
    await vi.advanceTimersByTimeAsync(199)
    expect(registry.list).not.toHaveBeenCalled()
    await vi.advanceTimersByTimeAsync(1)
    expect(registry.list).toHaveBeenCalledWith('Fi')
    await view.get('#search').setValue('Figa')
    await view.get('form[role=search]').trigger('submit')
    finish([])
    await flushPromises()
    expect(view.get('tbody').text()).toContain('Figa')
    await vi.advanceTimersByTimeAsync(300)
    expect(registry.list).toHaveBeenCalledTimes(2)
  } finally {
    vi.useRealTimers()
  }
})

it('zmiana działu z przyjęcia zachowuje szkic do świadomego porzucenia', async () => {
  const view = await setup()
  await view.get('[data-test=new]').trigger('click')
  await view.get('[name=housing]').setValue('K-12')
  await view.get('[data-test=open-settings]').trigger('click')
  await view.get('dialog .primary').trigger('click')
  expect(view.get<HTMLInputElement>('[name=housing]').element.value).toBe(
    'K-12',
  )
  await view.get('[data-test=open-work]').trigger('click')
  await view.get('dialog button:last-child').trigger('click')
  expect(view.get('h1').text()).toBe('Sprawy placówki')
  expect(view.get('nav [aria-current=page]').text()).toBe('Sprawy placówki')
})

it('zmiana działu z podglądu zwierzęcia uwzględnia szkic przyjęcia, który otworzył kartę', async () => {
  const view = await setup()
  const current = { ...figa, currentStayId: 'bieżący' }
  vi.mocked(registry.list).mockResolvedValue([current])
  vi.mocked(registry.card).mockResolvedValue({
    animal: current,
    stays: [],
    photoPreview: null,
  })
  await view.get('[data-test=new]').trigger('click')
  await view.get('[name=chip]').setValue(figa.chip)
  await view.get('[name=housing]').setValue('K-12')
  const button = (label: string) =>
    view.findAll('button').find((b) => b.text() === label)!
  await button('Sprawdź w kartotece').trigger('click')
  await flushPromises()
  await view.get('input[name=candidate]').setValue(true)
  await button('Otwórz bieżący pobyt').trigger('click')
  await flushPromises()
  await view.get('[data-test=open-settings]').trigger('click')
  await flushPromises()
  await view.get('dialog .primary').trigger('click')
  await button('Wróć do formularza przyjęcia').trigger('click')
  expect(view.get<HTMLInputElement>('[name=housing]').element.value).toBe(
    'K-12',
  )
  await view.get('[data-test=open-settings]').trigger('click')
  await view.get('dialog button:last-child').trigger('click')
  expect(view.get('h1').text()).toBe('Ustawienia')
})
