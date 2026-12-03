import {
  enableAutoUnmount,
  flushPromises,
  mount,
  type VueWrapper,
} from '@vue/test-utils'
import { afterEach, expect, it, vi } from 'vitest'
import AdmissionForm from './AdmissionForm.vue'
import { registry, type AnimalRow } from './api'

enableAutoUnmount(afterEach)
afterEach(() => vi.restoreAllMocks())

const archived: AnimalRow = {
  animalId: 'old',
  species: 'dog',
  speciesLabel: 'Pies',
  name: 'Figa',
  registryNumber: 'EW-108',
  chip: '12345',
  currentStayId: null,
  missingPhoto: null,
}
const present: AnimalRow = {
  ...archived,
  animalId: 'here',
  species: 'cat',
  speciesLabel: 'Kot',
  registryNumber: 'EW-230',
  chip: '67890',
  currentStayId: 's2',
}
const deceased: AnimalRow = {
  ...archived,
  animalId: 'past',
  registryNumber: 'EW-300',
  recordedDeath: true,
}

function button(view: VueWrapper, label: string) {
  const found = view
    .findAll('button')
    .find((button) => button.text() === label && button.isVisible())
  if (!found) throw new Error('Brak widocznego przycisku „' + label + '”')
  return found
}
const mountForm = () => mount(AdmissionForm, { attachTo: document.body })

it('opuszcza pusty formularz i chroni zmiany w obu drogach wyjścia', async () => {
  const view = mountForm()
  await button(view, 'Anuluj').trigger('click')
  expect(view.emitted('cancel')).toHaveLength(1)
  await view.get('[name=municipality]').setValue('Hel')
  const cancel = button(view, 'Anuluj')
  await cancel.trigger('click')
  expect(view.get('dialog').text()).toContain('Opuścić formularz przyjęcia?')
  expect(document.activeElement).toBe(
    button(view, 'Wróć do wpisywania').element,
  )
  await button(view, 'Wróć do wpisywania').trigger('click')
  expect(document.activeElement).toBe(cancel.element)
  expect(view.get<HTMLInputElement>('[name=municipality]').element.value).toBe(
    'Hel',
  )
  await view.vm.requestLeave(cancel.element)
  await button(view, 'Opuść bez zapisu').trigger('click')
  expect(view.emitted('cancel')).toHaveLength(2)
})

it('blokuje wyjście i ponowne wysłanie do zakończenia zapisu', async () => {
  let resolve!: (receipt: { animalId: string; stayId: string }) => void
  const admit = vi.spyOn(registry, 'admit').mockImplementation(
    () =>
      new Promise((done) => {
        resolve = done
      }),
  )
  const view = mountForm()
  await view.get('[name=species]').setValue('dog')
  await view.get('form').trigger('submit')
  await view.get('form').trigger('submit')
  await view.vm.requestLeave()
  expect(admit).toHaveBeenCalledTimes(1)
  expect(view.emitted('busy')).toEqual([[true]])
  expect(view.emitted('cancel')).toBeUndefined()
  expect(view.find('dialog').exists()).toBe(false)
  expect(button(view, 'Anuluj').element.disabled).toBe(true)
  resolve({ animalId: 'registered', stayId: 'first' })
  await flushPromises()
  expect(view.emitted('saved')).toEqual([['registered']])
  expect(view.emitted('busy')).toEqual([[true], [false]])
})

it('chroni sam wybór sposobu ustalenia wieku i rozpoznaje przywrócenie początkowej wartości', async () => {
  const view = mountForm()
  await view.get('[name=age]').setValue('known')
  await button(view, 'Anuluj').trigger('click')
  expect(view.find('dialog').exists()).toBe(true)
  await button(view, 'Wróć do wpisywania').trigger('click')
  expect(view.find('[name=bornOn]').exists()).toBe(true)
  await view.get('[name=age]').setValue('unknown')
  await button(view, 'Anuluj').trigger('click')
  expect(view.find('dialog').exists()).toBe(false)
  expect(view.emitted('cancel')).toHaveLength(1)
})

it('odróżnia karty o tym samym imieniu i przenosi tylko dane pobytu po potwierdzeniu tożsamości', async () => {
  const list = vi.spyOn(registry, 'list').mockResolvedValue([archived, present])
  const admit = vi.spyOn(registry, 'admit').mockResolvedValue({
    animalId: 'old',
    stayId: 'next',
  })
  const view = mountForm()
  await view.get('[name=species]').setValue('cat')
  await view.get('[name=name]').setValue('Figa')
  await view.get('[name=breed]').setValue('Wpis z nowego formularza')
  await view.get('[name=housing]').setValue('K-12')
  await view.get('[name=senderKind]').setValue('person')
  await view.get('[name=senderName]').setValue('Jan')
  await button(view, 'Sprawdź w kartotece').trigger('click')
  await flushPromises()
  expect(list).toHaveBeenCalledWith('Figa')
  const candidates = view
    .findAll('label')
    .filter((label) => label.find('input[type=radio]').exists())
  expect(candidates.map((c) => c.text())).toEqual([
    expect.stringMatching(/Figa.*Pies.*EW-108.*12345.*Pobyt zakończony/),
    expect.stringMatching(/Figa.*Kot.*EW-230.*67890.*W schronisku/),
  ])
  await candidates[0].get('input').setValue(true)
  expect(admit).not.toHaveBeenCalled()
  await button(view, 'Potwierdzam tożsamość i przenoszę dane pobytu').trigger(
    'click',
  )
  expect(view.emitted('selected-animal')?.[0][0]).toEqual(archived)
  expect(view.get<HTMLInputElement>('[name=housing]').element.value).toBe(
    'K-12',
  )
  expect(admit).not.toHaveBeenCalled()
  await view.get('form.admission-form').trigger('submit')
  expect(admit).toHaveBeenCalledWith(
    expect.objectContaining({
      animalId: 'old',
      species: null,
      name: null,
      chip: null,
      registryNumber: null,
      generateNumber: false,
      description: null,
      housing: 'K-12',
      senderName: 'Jan',
    }),
  )
})

it.each([
  ['W schronisku', present, 'Otwórz bieżący pobyt'],
  ['W domu tymczasowym', { ...present, inFosterCare: true }, 'Otwórz bieżący pobyt'],
  ['Odnotowano śmierć', deceased, 'Otwórz kartę zwierzęcia'],
] as const)(
  'pozwala obejrzeć kartę o statusie „%s” bez tworzenia kolejnego pobytu',
  async (status, row, action) => {
    vi.spyOn(registry, 'list').mockResolvedValue([row])
    const admit = vi.spyOn(registry, 'admit')
    const view = mountForm()
    await view.get('[name=name]').setValue('Figa')
    await button(view, 'Sprawdź w kartotece').trigger('click')
    await flushPromises()
    await view.get('input[type=radio]').setValue(true)
    expect(view.get('label:has(input[type=radio])').text()).toContain(status)
    expect(
      view
        .findAll('button')
        .some((b) => b.text().includes('Potwierdzam tożsamość')),
    ).toBe(false)
    await button(view, action).trigger('click')
    expect(view.emitted('open-existing')).toEqual([[row.animalId]])
    view.vm.focusAfterCard()
    expect(document.activeElement).toBe(button(view, action).element)
    await button(view, 'Wróć do formularza przyjęcia').trigger('click')
    expect(view.get<HTMLInputElement>('[name=name]').element.value).toBe('Figa')
    expect(admit).not.toHaveBeenCalled()
  },
)

it('po konflikcie wskazuje wpisany identyfikator i przy braku wyników zachowuje szkic', async () => {
  const list = vi.spyOn(registry, 'list').mockResolvedValue([])
  const admit = vi
    .spyOn(registry, 'admit')
    .mockRejectedValue(
      'Numer ewidencyjny lub czip jest już w kartotece. Wyszukaj istniejącą kartę.',
    )
  const view = mountForm()
  await view.get('[name=species]').setValue('cat')
  await view.get('[name=chip]').setValue('01234')
  await view.get('[name=housing]').setValue('A-2')
  await view.get('form').trigger('submit')
  await flushPromises()
  const conflict = view.get('[role=alert]')
  await conflict.get('button').trigger('click')
  await flushPromises()
  expect(list).toHaveBeenCalledWith('01234')
  expect(view.get<HTMLInputElement>('input[type=search]').element.value).toBe(
    '01234',
  )
  expect(view.text()).toContain('Brak pasujących kart')
  await button(view, 'Wróć do formularza przyjęcia').trigger('click')
  expect(document.activeElement).toBe(conflict.get('button').element)
  expect(view.get<HTMLInputElement>('[name=housing]').element.value).toBe('A-2')
  expect(admit).toHaveBeenCalledTimes(1)
})

it('odwołuje oczekujący podgląd po zmianie kandydata, frazy i powrocie do szkicu', async () => {
  vi.spyOn(registry, 'list').mockResolvedValue([present, deceased])
  const view = mountForm()
  await view.get('[name=name]').setValue('Figa')
  await button(view, 'Sprawdź w kartotece').trigger('click')
  await flushPromises()
  const [first, second] = view.findAll('input[type=radio]')
  await first.setValue(true)
  await button(view, 'Otwórz bieżący pobyt').trigger('click')
  const previous = () => view.emitted('dismiss-preview')?.length ?? 0
  let count = previous()
  await second.setValue(true)
  expect(previous()).toBeGreaterThan(count)
  await button(view, 'Otwórz kartę zwierzęcia').trigger('click')
  count = previous()
  await view.get('input[type=search]').setValue('Kropka')
  expect(previous()).toBeGreaterThan(count)
  count = previous()
  await button(view, 'Wróć do formularza przyjęcia').trigger('click')
  expect(previous()).toBeGreaterThan(count)
})

it('szuka po przerwie lub od razu po Enter i odrzuca spóźnione odpowiedzi', async () => {
  vi.useFakeTimers()
  try {
    let finish!: (rows: AnimalRow[]) => void
    const list = vi.spyOn(registry, 'list').mockImplementationOnce(
      () => new Promise(resolve => { finish = resolve }),
    ).mockResolvedValue([{ ...present, name: 'Kora' }])
    const view = mountForm()
    await button(view, 'Sprawdź w kartotece').trigger('click')
    const query = view.get('input[type=search]')
    await query.setValue('F')
    await vi.advanceTimersByTimeAsync(150)
    await query.setValue('Figa')
    await vi.advanceTimersByTimeAsync(199)
    expect(list).not.toHaveBeenCalled()
    await vi.advanceTimersByTimeAsync(1)
    expect(list).toHaveBeenCalledWith('Figa')
    await query.setValue('Kora')
    await view.get('.lookup-search').trigger('submit')
    await flushPromises()
    expect(list).toHaveBeenLastCalledWith('Kora')
    expect(view.get('.lookup-row').text()).toContain('Kora')
    finish([archived])
    await vi.advanceTimersByTimeAsync(300)
    expect(list).toHaveBeenCalledTimes(2)
    expect(view.get('.lookup-row').text()).toContain('Kora')
    await query.setValue('  ')
    await vi.advanceTimersByTimeAsync(300)
    expect(view.find('.lookup-row').exists()).toBe(false)
    expect(list).toHaveBeenCalledTimes(2)
  } finally {
    vi.useRealTimers()
  }
})

it('podpowiada tylko brakujące imię i respektuje ręczną zmianę numeru w trakcie pobierania', async () => {
  let resolve!: (number: string) => void
  vi.spyOn(registry, 'suggestNumber').mockImplementation(
    () => new Promise(done => { resolve = done }),
  )
  const view = mountForm()
  const name = view.get<HTMLInputElement>('[name=name]')
  await name.setValue('Figa')
  expect(view.find('[data-test=generate-name]').exists()).toBe(false)
  await name.setValue('')
  await button(view, 'Zaproponuj imię').trigger('click')
  expect(name.element.value.trim()).not.toBe('')
  expect(document.activeElement).toBe(name.element)
  const number = view.get<HTMLInputElement>('[name=registryNumber]')
  await number.setValue('M-3')
  await button(view, 'Zastąp wpisany numer numerem z programu').trigger('click')
  await number.setValue('M-4')
  resolve('EW-1')
  await flushPromises()
  expect(number.element.value).toBe('M-4')
  expect(button(view, 'Zastąp wpisany numer numerem z programu').element.disabled).toBe(false)
})

it('po rezygnacji z wyjścia zapomina poprzedni cel nawigacji', async () => {
  const view = mountForm()
  const abandoned = vi.fn()
  const destination = vi.fn()
  await view.get('[name=name]').setValue('Figa')
  view.vm.requestLeave(null, abandoned)
  await flushPromises()
  await button(view, 'Wróć do wpisywania').trigger('click')
  view.vm.requestLeave(null, destination)
  await flushPromises()
  await button(view, 'Opuść bez zapisu').trigger('click')
  expect(destination).toHaveBeenCalledOnce()
  expect(abandoned).not.toHaveBeenCalled()
  expect(view.emitted('cancel')).toBeUndefined()
})
