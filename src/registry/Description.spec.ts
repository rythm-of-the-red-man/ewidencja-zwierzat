import { mount, flushPromises } from '@vue/test-utils'
import { it, expect, vi } from 'vitest'
import { invoke } from '@tauri-apps/api/core'
import App from '../App.vue'
import AdmissionForm from './AdmissionForm.vue'
vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))

it('zapisuje znane cechy w jednym przyjęciu i rozróżnia wiek szacowany od daty', async () => {
  const view = mount(AdmissionForm)
  await view.get('[name=species]').setValue('cat')
  const section = view
    .findAll('summary')
    .find((s) => s.text() === 'Wiek i cechy rozpoznawcze')
  expect(section).toBeDefined()
  await section!.trigger('click')
  await view.get('[name=age]').setValue('known')
  await view.get('[name=bornOn]').setValue('2020-03-19')
  expect(view.get('[name=bornOn]').attributes('required')).toBeDefined()
  await view.get('[name=age]').setValue('estimated')
  await view.get('[name=estimatedAge]').setValue('8–10 tygodni')
  await view.get('[name=coat]').setValue('rude')
  vi.mocked(invoke).mockResolvedValueOnce({ animalId: 'a', stayId: 's' })
  await view.get('form').trigger('submit')
  await flushPromises()
  expect(invoke).toHaveBeenLastCalledWith('admit_animal', {
    input: expect.objectContaining({
      description: expect.objectContaining({
        estimatedAge: '8–10 tygodni',
        estimatedOn: null,
        bornOn: null,
        coat: 'rude',
      }),
    }),
  })
})
it('otwiera brak w opisie całej karty, zachowuje poprawkę po błędzie i odświeża listę', async () => {
  const animal = {
    animalId: 'a',
    species: 'dog',
    speciesLabel: 'Pies',
    name: 'Figa',
    currentStayId: 's',
    registryNumber: 'EW-1',
    missingPhoto: null,
    chip: null,
  }
  const stay = { id: 's', admittedOn: '2026-03-20', endedOn: null }
  let written = false
  const description = {
    revision: 2,
    bornOn: '2020-01-02',
    estimatedAge: null,
    estimatedOn: null,
    sex: 'female',
    breed: 'mieszaniec',
    coat: 'czarne',
    marks: null,
  }
  let fail = true
  vi.mocked(invoke).mockImplementation(async (cmd, args) => {
    if (cmd === 'list_animals') return [animal]
    if (cmd === 'get_worklist')
      return written
        ? []
        : [
            {
              animalId: 'a',
              stayId: 's',
              admittedOn: stay.admittedOn,
              target: 'description',
              field: 'marks',
              label: 'Uzupełnij znaki szczególne',
              kind: 'gap',
              source: '§ 11 pkt 1 lit. h',
              dueOn: null,
            },
          ]
    if (cmd === 'get_card')
      return {
        animal,
        stays: [stay],
        description: written
          ? { ...description, revision: 3, marks: 'Nie stwierdzono' }
          : description,
      }
    if (cmd === 'save_description') {
      expect(args).toMatchObject({
        animalId: 'a',
        expectedRevision: 2,
        input: { marks: 'Nie stwierdzono', bornOn: '2020-01-02' },
      })
      if (fail) {
        fail = false
        throw 'Błąd zapisu'
      }
      written = true
    }
  })
  const view = mount(App, { attachTo: document.body })
  try {
    await flushPromises()
    await view.get('[data-test=open-work]').trigger('click')
    await view.get('[data-test=work-gaps]').trigger('click')
    await view.get('[data-test=animal-group] button').trigger('click')
    expect(view.get('[data-test=work-item]').text()).toContain(
      'Cała karta',
    )
    await view.get('[data-test=work-item] button').trigger('click')
    await flushPromises()
    const field = view.get('[name=marks]')
    expect(document.activeElement).toBe(field.element)
    await view.get('[data-test=no-marks]').trigger('click')
    await view.get('[data-test=description-form]').trigger('submit')
    await flushPromises()
    expect(view.get('[role=alert]').text()).toContain('Błąd zapisu')
    await view.get('[data-test=description-form]').trigger('submit')
    await flushPromises()
    expect(view.text()).toContain('Nie stwierdzono')
    await view.get('[data-test=back]').trigger('click')
    await flushPromises()
    expect(view.text()).toContain('Brak spraw do uzupełnienia')
  } finally {
    view.unmount()
  }
})
