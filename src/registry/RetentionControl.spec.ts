import { enableAutoUnmount, flushPromises, mount } from '@vue/test-utils'
import { invoke } from '@tauri-apps/api/core'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import AnimalCard from './AnimalCard.vue'
import { emptyHandover, type Card } from './api'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))
enableAutoUnmount(afterEach)
const rpc = vi.mocked(invoke)
const closed = {
  ...emptyHandover(),
  id: 'old',
  admittedOn: '2010-03-01',
  endedOn: '2010-05-01',
  municipality: null,
  housing: null,
  condition: null,
  senderKind: 'person' as const,
}
const card: Card = {
  animal: {
    animalId: 'a',
    registryNumber: '1',
    species: 'cat',
    speciesLabel: 'Kot',
    name: null,
    chip: null,
    currentStayId: null,
    missingPhoto: null,
  },
  stays: [closed],
  photoPreview: null,
  exits: [
    {
      stayId: 'old',
      endedOn: '2010-05-01',
      reason: 'release',
      revision: 3,
      party: 'establishment',
      name: null,
      surname: null,
      location: null,
      address: null,
      destinationNumber: 'Z-1',
    },
  ],
}
const scope = {
  stayId: 'old',
  category: 'documents',
  endedOn: '2010-05-01',
  earliestOn: '2020-05-02',
  blockedReason: null,
  decidedOn: null,
  affectedRows: 10,
  senderRevisions: 0,
  exitRevisions: 0,
  digitalCopies: 2,
  paperCopies: 3,
  scans: 5,
  token: 'reviewed',
}
const panel = '[data-test=retention]'
const visible = '[role=tabpanel]:not([hidden]) .stay:not([hidden])'
const mockRead = (result: object = scope) =>
  rpc.mockImplementation(async (cmd) => {
    if (cmd === 'preview_retention') return result
    return []
  })
beforeEach(() => {
  vi.resetAllMocks()
  mockRead()
})
const open = () => mount(AnimalCard, { props: { card } })
type View = ReturnType<typeof open>
async function review(view: View, category: string) {
  await view.get('[data-test=toggle-retention]').trigger('click')
  await view.get('[name=retentionCategory]').setValue(category)
  await view.get('[data-test=preview-retention]').trigger('click')
  await flushPromises()
}

it('pokazuje retencję tylko w zamkniętym pobycie i odrzuca jego potwierdzenie po zmianie pobytu', async () => {
  const view = mount(AnimalCard, {
    props: {
      card: {
        ...card,
        animal: { ...card.animal, currentStayId: 'now' },
        stays: [{ ...closed, id: 'now', endedOn: null }, closed],
      },
    },
  })
  expect(view.find(visible + ' ' + panel).exists()).toBe(false)
  await view.get('[data-stay-choice=old]').trigger('click')
  await review(view, 'documents')
  await view.get('[name=retentionConfirmed]').setValue(true)
  await view.get('[data-stay-choice=now]').trigger('click')
  await view.get('[data-stay-choice=old]').trigger('click')
  expect(view.find('[data-test=apply-retention]').exists()).toBe(false)
  expect(
    rpc.mock.calls.filter(([cmd]) => cmd === 'apply_retention'),
  ).toHaveLength(0)
})

it('pokazuje faktyczny zakres dokumentów i wymaga decyzji po podglądzie, a po usunięciu odświeża kartę', async () => {
  const view = open()
  await review(view, 'documents')
  expect(rpc).toHaveBeenCalledWith('preview_retention', {
    stayId: 'old',
    category: 'documents',
  })
  const body = view.get(panel)
  expect(body.text()).toMatch(/Wersje cyfrowe.*PDF\D*2/)
  expect(body.text()).toMatch(/Wpisy o wypisach papierowych\D*3/)
  expect(body.text()).toMatch(/Pliki skanów\D*5/)
  expect(body.text()).toContain('ZIP')
  expect(body.text()).toContain('notat')
  const apply = body.get<HTMLButtonElement>('[data-test=apply-retention]')
  expect(apply.element.disabled).toBe(true)
  await body.get('[name=retentionConfirmed]').setValue(true)
  await apply.trigger('click')
  await flushPromises()
  expect(rpc).toHaveBeenCalledWith('apply_retention', {
    stayId: 'old',
    category: 'documents',
    token: 'reviewed',
    confirmed: true,
  })
  expect(view.emitted('changed')).toEqual([['a']])
  expect(view.get(panel + ' [role=status]').text()).toContain('Usunięto')
  expect(view.find('[data-test=toggle-discharge]').exists()).toBe(false)
  expect(view.find('[data-test=toggle-paper-discharge]').exists()).toBe(false)
})

it('pokazuje historię przekazującego i pozwala anulować bez usunięcia', async () => {
  mockRead({
    ...scope,
    category: 'sender',
    affectedRows: 3,
    senderRevisions: 2,
  })
  const view = open()
  await review(view, 'sender')
  expect(view.get(panel).text()).toMatch(/Wcześniejsze wersje z danymi\D*2/)
  expect(view.get(panel).text()).toMatch(/Bieżący wpis z danymi\D*1/)
  await view.get('[name=retentionConfirmed]').setValue(true)
  await view.get('[data-test=cancel-retention]').trigger('click')
  expect(view.find('[data-test=apply-retention]').exists()).toBe(false)
  expect(
    rpc.mock.calls.filter(([cmd]) => cmd === 'apply_retention'),
  ).toHaveLength(0)
})

it('podaje zakres usunięcia danych opiekunów i wymaga decyzji po sprawdzeniu wszystkich celów', async () => {
  mockRead({
    ...scope,
    category: 'foster',
    affectedRows: 3,
    earliestOn: null,
  })
  const view = open()
  await review(view, 'foster')
  const body = view.get(panel)
  expect(body.text()).toMatch(/Wersje wpisów z danymi opiekuna\D*3/)
  expect(body.text()).toContain('adres domu tymczasowego')
  expect(body.text()).toContain('Daty')
  expect(body.text()).toContain('wszystkie cele')
  const apply = body.get<HTMLButtonElement>('[data-test=apply-retention]')
  expect(apply.element.disabled).toBe(true)
  await body.get('[name=retentionConfirmed]').setValue(true)
  await apply.trigger('click')
  await flushPromises()
  expect(rpc).toHaveBeenCalledWith('apply_retention', {
    stayId: 'old', category: 'foster', token: 'reviewed', confirmed: true,
  })
})

it('po błędzie zapisu wymaga ponownego odczytu i ponownej decyzji dla danych odbiorcy', async () => {
  let reads = 0
  rpc.mockImplementation(async (cmd) => {
    if (cmd === 'preview_retention')
      return {
        ...scope,
        category: 'recipient',
        exitRevisions: ++reads,
        token: `review-${reads}`,
      }
    if (cmd === 'apply_retention')
      throw 'Dane pobytu zmieniły się. Sprawdź zakres ponownie.'
    return []
  })
  const view = open()
  await review(view, 'recipient')
  await view.get('[name=retentionConfirmed]').setValue(true)
  await view.get('[data-test=apply-retention]').trigger('click')
  await flushPromises()
  expect(view.get(panel + ' [role=alert]').text()).toContain(
    'Sprawdź zakres ponownie',
  )
  expect(view.find('[data-test=apply-retention]').exists()).toBe(false)
  await view.get('[data-test=preview-retention]').trigger('click')
  await flushPromises()
  expect(view.get(panel).text()).toMatch(
    /Wersje zakończenia pobytu z danymi\D*2/,
  )
  expect(
    view.get<HTMLButtonElement>('[data-test=apply-retention]').element.disabled,
  ).toBe(true)
})

it('pokazuje termin i powód blokady zwrócony przez bazę', async () => {
  mockRead({
    ...scope,
    earliestOn: '2035-09-10',
    blockedReason: 'Trwa okres przechowywania.',
  })
  const view = open()
  await review(view, 'documents')
  expect(view.get(panel).text()).toContain('10.09.2035')
  expect(view.get(panel).text()).toContain('Trwa okres przechowywania.')
  expect(view.find('[data-test=apply-retention]').exists()).toBe(false)
})

it('pomija spóźniony podgląd po wybraniu innej kategorii', async () => {
  let resolve!: (value: object) => void
  rpc.mockImplementation(async (cmd) =>
    cmd === 'preview_retention'
      ? new Promise((done) => {
          resolve = done
        })
      : [],
  )
  const view = open()
  await review(view, 'documents')
  await view.get('[name=retentionCategory]').setValue('sender')
  resolve(scope)
  await flushPromises()
  expect(view.find('[data-test=apply-retention]').exists()).toBe(false)
  expect(
    view.get<HTMLButtonElement>('[data-test=preview-retention]').element
      .disabled,
  ).toBe(false)
})

it('pokazuje datę podjętej decyzji bez ponownego potwierdzenia', async () => {
  mockRead({
    ...scope,
    endedOn: '2010-05-01',
    decidedOn: '2022-10-12',
    affectedRows: 0,
  })
  const view = open()
  await review(view, 'documents')
  expect(view.get(panel).text()).toContain('12.10.2022')
  expect(view.find('[data-test=apply-retention]').exists()).toBe(false)
})

it('odróżnia kategorie usunięte od braków i zachowuje edycję pozostałych faktów', async () => {
  const retired = {
    ...closed,
    originEstablishment: true,
    originPlace: 'Puck',
    originNumber: 'O-2',
    retention: { sender: true, recipient: true, documents: true },
  }
  const view = mount(AnimalCard, {
    props: { card: { ...card, stays: [retired] } },
  })
  expect(view.text()).not.toContain('Dane przekazującego do uzupełnienia')
  expect(view.text()).toContain('Z-1')
  expect(view.find('[data-test=toggle-discharge]').exists()).toBe(false)
  expect(view.find('[data-test=toggle-paper-discharge]').exists()).toBe(false)
  await view.get('[data-test=edit-handover]').trigger('click')
  expect(view.find('[name=senderKind]').exists()).toBe(true)
  expect(view.find('[name=senderName]').exists()).toBe(false)
  expect(view.find('[name=arrivalNote]').exists()).toBe(false)
  expect(view.get<HTMLInputElement>('[name=originPlace]').element.value).toBe(
    'Puck',
  )
  expect(view.get<HTMLInputElement>('[name=originNumber]').element.value).toBe(
    'O-2',
  )
  await view.get('[data-test=edit-exit]').trigger('click')
  expect(view.find('[name=exitName]').exists()).toBe(false)
  expect(
    view.get<HTMLInputElement>('[data-field=destinationNumber]').element.value,
  ).toBe('Z-1')
})

it('po usunięciu danych nie otwiera pełnej karty przygotowanej ze starszego odczytu', async () => {
  const print = await import('./animalPrint')
  let finish!: (pdf: string) => void
  const render = vi.spyOn(print, 'renderAnimalPrint').mockImplementation(
    () =>
      new Promise((resolve) => {
        finish = resolve
      }),
  )
  try {
    mockRead({ ...scope, category: 'sender', affectedRows: 1 })
    const view = open()
    await view.get('[data-tab=documents]').trigger('click')
    await view.get('.document-actions button').trigger('click')
    await flushPromises()
    expect(render).toHaveBeenCalledTimes(1)
    await view.get('[data-tab=general]').trigger('click')
    await review(view, 'sender')
    await view.get('[name=retentionConfirmed]').setValue(true)
    await view.get('[data-test=apply-retention]').trigger('click')
    await flushPromises()
    finish('stara-karta')
    await flushPromises()
    expect(rpc).not.toHaveBeenCalledWith(
      'open_animal_document_pdf',
      expect.anything(),
    )
    expect(view.get(visible + ' h3').text()).toContain('2010')
  } finally {
    render.mockRestore()
  }
})

it.each(['sender', 'recipient'])(
  'pusta kategoria %s nie daje możliwości zatwierdzenia usunięcia',
  async (category) => {
    mockRead({
      ...scope,
      category,
      affectedRows: 0,
      exitRevisions: 0,
      senderRevisions: 0,
    })
    const view = open()
    await review(view, category)
    expect(view.get(panel).text()).toContain('Brak danych do usunięcia')
    expect(view.find('[data-test=apply-retention]').exists()).toBe(false)
    expect(view.find('[name=retentionConfirmed]').exists()).toBe(false)
  },
)
