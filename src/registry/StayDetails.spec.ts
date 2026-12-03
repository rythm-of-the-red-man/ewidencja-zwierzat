import { flushPromises, mount } from '@vue/test-utils'
import { afterEach, expect, it, vi } from 'vitest'
import { invoke } from '@tauri-apps/api/core'
import MissingIdentity from './MissingIdentity.vue'
import StayHandover from './StayHandover.vue'
import StayDetails from './StayDetails.vue'
import { emptyHandover, type AnimalRow, type Stay } from './api'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))
afterEach(() => {
  vi.resetAllMocks()
  document.body.replaceChildren()
})
const stay: Stay = {
  id: 'archiwalny',
  admittedOn: '2025-12-02',
  endedOn: '2025-12-05',
  condition: null,
  housing: 'K-2',
  municipality: null,
  ...emptyHandover(),
}
const animal: AnimalRow = {
  animalId: 'kot',
  species: 'cat',
  speciesLabel: 'Kot',
  name: null,
  registryNumber: null,
  chip: null,
  currentStayId: null,
  missingPhoto: null,
}

it('otwiera korektę numeru pomimo brakującego imienia', async () => {
  const view = mount(MissingIdentity, {
    attachTo: document.body,
    props: { animal, initiallyEditing: true, focusField: 'registryNumber' },
  })
  await flushPromises()
  expect(document.activeElement?.getAttribute('name')).toBe('registryNumber')
  expect(view.get('[name="name"]').element).toBeDefined()
  view.unmount()
})

it.each([
  {
    values: { senderKind: null, senderName: 'Dane historyczne' },
    focus: 'senderKind',
  },
  {
    values: { senderKind: 'person' as const, senderName: 'Kowalski' },
    focus: 'senderAddress',
  },
])(
  'otwiera przekazanie z fokusem na pierwszym brakującym polu $focus',
  async ({ values, focus }) => {
    const view = mount(StayHandover, {
      attachTo: document.body,
      props: { stay: { ...stay, ...values }, initiallyEditing: true },
    })
    await flushPromises()
    expect(document.activeElement?.getAttribute('name')).toBe(focus)
    expect(view.get('[name="senderName"]').element).toHaveProperty(
      'value',
      values.senderName,
    )
    view.unmount()
  },
)

it('otwiera wskazaną kondycję, zachowuje wpis po błędzie i zapisuje tylko tę wartość', async () => {
  const view = mount(StayDetails, {
    attachTo: document.body,
    props: { stay, focusTarget: 'condition' },
  })
  await flushPromises()
  expect(document.activeElement?.getAttribute('name')).toBe('condition')
  const input = view.get('[name="condition"]')
  await input.setValue('  Bez widocznych ran  ')
  vi.mocked(invoke)
    .mockRejectedValueOnce('Błąd zapisu')
    .mockResolvedValueOnce(undefined)
  await view.get('form').trigger('submit')
  await flushPromises()
  expect(view.get('[role="alert"]').text()).toContain('Błąd zapisu')
  expect(input.element).toHaveProperty('value', '  Bez widocznych ran  ')
  await view.get('form').trigger('submit')
  await flushPromises()
  expect(invoke).toHaveBeenLastCalledWith('save_stay_detail', {
    stayId: 'archiwalny',
    field: 'condition',
    value: 'Bez widocznych ran',
  })
  expect(view.emitted('saved')).toHaveLength(1)
  expect(view.find('form').exists()).toBe(false)
  view.unmount()
})

it('pozwala poprawić oznaczenie miejsca przy przyjęciu', async () => {
  const view = mount(StayDetails, {
    props: { stay: { ...stay, endedOn: null } },
  })
  await view.get('[data-test="edit-housing"]').trigger('click')
  const input = view.get('input[name="housing"]')
  expect(input.element).toHaveProperty('value', 'K-2')
  await input.setValue('K-8')
  await view.get('form').trigger('submit')
  await flushPromises()
  expect(invoke).toHaveBeenCalledWith('save_stay_detail', {
    stayId: stay.id,
    field: 'housing',
    value: 'K-8',
  })
  expect(view.emitted('saved')).toHaveLength(1)
})

it('uzupełnia, poprawia i usuwa gminę przypisaną do wybranego pobytu', async () => {
  const view = mount(StayDetails, { props: { stay } })
  const edit = () =>
    view.get('[data-test="edit-municipality"]').trigger('click')
  expect(view.get('[data-test="edit-municipality"]').text()).toBe(
    'Uzupełnij gminę',
  )
  await edit()
  const input = view.get('[name="municipality"]')
  await input.setValue('  Gmina Puck  ')
  await view.get('form').trigger('submit')
  await flushPromises()
  expect(invoke).toHaveBeenLastCalledWith('save_stay_detail', {
    stayId: stay.id,
    field: 'municipality',
    value: 'Gmina Puck',
  })
  await view.setProps({ stay: { ...stay, municipality: 'Gmina Puck' } })
  expect(view.get('[data-test="edit-municipality"]').text()).toBe('Zmień gminę')
  await edit()
  expect(
    view.get<HTMLInputElement>('[name="municipality"]').element.value,
  ).toBe('Gmina Puck')
  await view.get('[name="municipality"]').setValue('Hel')
  await view.get('form .actions button[type="button"]').trigger('click')
  expect(view.text()).toContain('Gmina Puck')
  await edit()
  await view.get('[name="municipality"]').setValue('')
  expect(view.get('button.primary').attributes('disabled')).toBeUndefined()
  await view.get('form').trigger('submit')
  await flushPromises()
  expect(invoke).toHaveBeenLastCalledWith('save_stay_detail', {
    stayId: stay.id,
    field: 'municipality',
    value: '',
  })
})
