import { mount, flushPromises } from '@vue/test-utils'
import { it, expect, vi } from 'vitest'
import { invoke } from '@tauri-apps/api/core'
import StayOutings from './StayOutings.vue'
import { emptyHandover } from './api'
vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))
it('w karcie pobytu pokazuje rzeczywiste wyjścia i pozwala zapisać osobno przyczynę ograniczenia', async () => {
  const stay = {
    ...emptyHandover(),
    id: 'old',
    admittedOn: '2026-03-19',
    endedOn: '2026-05-04',
    housing: null,
    condition: null,
    municipality: null,
  }
  const items: unknown[] = []
  vi.mocked(invoke).mockImplementation(async (cmd, args) => {
    if (cmd === 'list_stay_outings')
      return [
        {
          id: 'w',
          stayId: 'old',
          animalId: 'a',
          kind: 'run',
          day: '2026-03-23',
          revision: 1,
          registryNumber: 'X',
          name: null,
        },
      ]
    if (cmd === 'list_outing_exceptions') return [...items]
    if (cmd === 'save_outing_exception' && args && 'input' in args)
      items.push({ ...(args.input as object), revision: 1 })
  })
  const view = mount(StayOutings, { props: { stay, currentDay: '2026-12-02' } })
  expect(invoke).not.toHaveBeenCalled()
  const details = view.get('details')
  details.element.open = true
  await details.trigger('toggle')
  await flushPromises()
  expect(invoke).toHaveBeenCalledWith('list_stay_outings', { stayId: 'old' })
  expect(view.text()).toContain('Wybieg')
  await view.get('[data-test=add-outing-exception]').trigger('click')
  await view.get('[name=reason]').setValue('vet')
  await view.get('[name=start]').setValue('2026-03-23')
  await view.get('form').trigger('submit')
  await flushPromises()
  expect(invoke).toHaveBeenCalledWith('save_outing_exception', {
    stayId: 'old',
    input: expect.objectContaining({
      reason: 'vet',
      start: '2026-03-23',
      end: null,
      revision: 0,
    }),
  })
  expect(view.text()).toContain(
    'Ograniczenie wyjść zalecone przez lekarza weterynarii',
  )
  view.unmount()
})
