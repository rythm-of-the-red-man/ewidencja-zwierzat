import { flushPromises, mount } from '@vue/test-utils'
import { beforeEach, expect, it, vi } from 'vitest'
import AnimalPrintActions from './AnimalPrintActions.vue'
import {
  readPrintData,
  openAnimalPdf,
  saveAnimalPdf,
  renderAnimalPrint,
} from './animalPrint'
import type { AnimalPrintData } from './animalPrint'
vi.mock('./animalPrint', () => ({
  readPrintData: vi.fn(),
  renderAnimalPrint: vi.fn(),
  openAnimalPdf: vi.fn(),
  saveAnimalPdf: vi.fn(),
}))
const document1 = {} as AnimalPrintData
beforeEach(() => {
  vi.clearAllMocks()
  vi.mocked(readPrintData).mockResolvedValue(document1)
  vi.mocked(renderAnimalPrint).mockResolvedValue('printable')
  vi.mocked(saveAnimalPdf).mockResolvedValue(true)
})
it('otwiera aktualną kartę mimo braków i umożliwia zapis pliku po błędzie czytnika', async () => {
  vi.mocked(openAnimalPdf).mockRejectedValueOnce('Brak czytnika PDF')
  const view = mount(AnimalPrintActions, {
    props: {
      animalId: 'a',
      kind: 'full',
      active: true,
      items: [
        {
          animalId: 'a',
          stayId: 's',
          target: 'identity',
          kind: 'gap',
          label: 'Uzupełnij imię',
          admittedOn: '2026-03-01',
          field: null,
          dueOn: null,
          source: '',
        },
      ],
    },
  })
  expect(view.text()).toContain('Uzupełnij imię')
  expect(view.findAll('button').map((button) => button.text())).toEqual([
    'Otwórz PDF do wydruku',
    'Zapisz PDF…',
  ])
  await view.findAll('button')[0].trigger('click')
  await flushPromises()
  expect(readPrintData).toHaveBeenCalledWith('a')
  expect(renderAnimalPrint).toHaveBeenCalledWith(document1, 'full')
  expect(view.get('[role=alert]').text()).toContain('Brak czytnika PDF')
  await view.findAll('button')[1].trigger('click')
  await flushPromises()
  expect(saveAnimalPdf).toHaveBeenCalledWith('full', 'printable', document1)
  expect(view.get('[role=status]').text()).toContain('Zapisano')
})
it('podaje zakres dokumentu przed otwarciem, a anulowanie zapisu nie ogłasza sukcesu', async () => {
  const view = mount(AnimalPrintActions, {
    props: { animalId: 'a', kind: 'vet', items: [], active: true },
  })
  expect(view.get('h3').text()).toBe('Dokumentacja opieki weterynaryjnej')
  await view.findAll('button')[0].trigger('click')
  await flushPromises()
  expect(openAnimalPdf).toHaveBeenCalledWith('printable')
  expect(view.text()).not.toContain('Otwarto PDF')
  vi.mocked(saveAnimalPdf).mockResolvedValueOnce(false)
  await view.findAll('button')[1].trigger('click')
  await flushPromises()
  expect(view.find('[role=status]').exists()).toBe(false)
})
it('opuszczenie zakładki w trakcie przygotowania nie otwiera już nieaktualnego dokumentu', async () => {
  let finish: (value: AnimalPrintData) => void = () => {}
  vi.mocked(readPrintData).mockReturnValueOnce(
    new Promise((resolve) => {
      finish = resolve
    }),
  )
  const view = mount(AnimalPrintActions, {
    props: { animalId: 'a', kind: 'vet', items: [], active: true },
  })
  await view.findAll('button')[0].trigger('click')
  await view.setProps({ active: false })
  finish(document1)
  await flushPromises()
  expect(openAnimalPdf).not.toHaveBeenCalled()
  view.unmount()
})
