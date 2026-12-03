import { mount, flushPromises } from '@vue/test-utils'
import { expect, it, vi } from 'vitest'
import { invoke } from '@tauri-apps/api/core'
import HealthPanel from './HealthPanel.vue'
import { type Stay } from './api'
vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))
const stay = { id: 'B', admittedOn: '2026-03-24', endedOn: null } as Stay
const entries = [
  {
    id: 'first',
    stayId: 'A',
    revision: 1,
    kind: 'weight' as const,
    on: '2026-03-20',
    grams: 1400,
    note: null,
  },
  {
    id: 'next',
    stayId: 'B',
    revision: 1,
    kind: 'assessment' as const,
    on: '2026-03-25',
    grams: null,
    note: 'Dobry apetyt',
  },
]
it('pokazuje historię pobytu i liczy wpisy zwierzęcia także z wcześniejszego pobytu', async () => {
  const view = mount(HealthPanel, {
    props: {
      stay,
      entries,
      species: 'cat',
      currentDay: '2026-05-01',
      focusKind: 'weight',
    },
    attachTo: document.body,
  })
  try {
    await flushPromises()
    expect(view.get('[data-test=health-summary]').text()).toMatch(
      /Ważenia.*1\/2/,
    )
    expect(view.get('[data-test=health-history]').text()).toContain(
      'Dobry apetyt',
    )
    expect(view.get('[data-test=health-history]').text()).not.toContain(
      '1,4 kg',
    )
    const value = view.get('[name=weight]')
    expect(document.activeElement).toBe(value.element)
    await value.setValue('1,025')
    vi.mocked(invoke)
      .mockRejectedValueOnce('Błąd zapisu')
      .mockResolvedValueOnce(null)
    await view.get('form').trigger('submit')
    await flushPromises()
    expect(view.get('[role=alert]').text()).toContain('Błąd zapisu')
    await view.get('form').trigger('submit')
    await flushPromises()
    const attempts = vi.mocked(invoke).mock.calls
    expect(attempts.at(-2)).toEqual(attempts.at(-1))
    expect(attempts.at(-1)).toEqual([
      'save_health_entry',
      {
        stayId: 'B',
        input: expect.objectContaining({
          grams: 1025,
          kind: 'weight',
          on: '2026-05-01',
          revision: 0,
        }),
      },
    ])
    expect(view.emitted('saved')).toHaveLength(1)
  } finally {
    view.unmount()
  }
})
it('poza zakresem przepisu zachowuje historię i pozwala poprawić wpis z archiwum', async () => {
  const view = mount(HealthPanel, {
    props: {
      stay: { ...stay, endedOn: '2026-03-26' },
      entries,
      species: 'other',
      currentDay: '2026-05-01',
    },
  })
  expect(view.find('[data-test=health-summary]').exists()).toBe(false)
  await view.get('[data-test=edit-health]').trigger('click')
  expect(view.get('[name=healthDay]').attributes('max')).toBe('2026-03-26')
  await view.get('[name=assessment]').setValue('Kondycja stabilna')
  await view.get('form').trigger('submit')
  await flushPromises()
  expect(invoke).toHaveBeenLastCalledWith('save_health_entry', {
    stayId: 'B',
    input: expect.objectContaining({
      id: 'next',
      revision: 1,
      kind: 'assessment',
      grams: null,
      note: 'Kondycja stabilna',
    }),
  })
})

it('otwiera brak w zakończonym pobycie i wraca do listy po uzupełnieniu dokumentacji', async () => {
  const { default: App } = await import('../App.vue')
  const animal = {
    animalId: 'a',
    species: 'cat',
    speciesLabel: 'Kot',
    name: 'Figa',
    registryNumber: 'EW-2',
    currentStayId: 'B',
    missingPhoto: null,
    chip: null,
  }
  const archive = {
    ...stay,
    id: 'A',
    admittedOn: '2026-03-19',
    endedOn: '2026-03-22',
  }
  const issue = {
    animalId: 'a',
    stayId: 'A',
    admittedOn: archive.admittedOn,
    target: 'health',
    field: 'assessment',
    kind: 'gap',
    label: 'Odszukaj ocenę kondycji',
    source: '§ 11 pkt 1 lit. k',
    dueOn: null,
  }
  let written = false
  vi.mocked(invoke).mockImplementation(async (cmd, args) => {
    if (cmd === 'list_animals') return [animal]
    if (cmd === 'get_worklist') return written ? [] : [issue]
    if (cmd === 'get_card')
      return { animal, stays: [stay, archive], health: [], photoPreview: null }
    if (cmd === 'save_health_entry') {
      expect(args).toMatchObject({
        stayId: 'A',
        input: { on: '2026-03-21', kind: 'assessment' },
      })
      written = true
    }
  })
  const view = mount(App, { attachTo: document.body })
  try {
    await flushPromises()
    await view.get('[data-test=open-work]').trigger('click')
    await view.get('[data-test=work-gaps]').trigger('click')
    await view.get('[data-test=animal-group] button').trigger('click')
    await view.get('[data-test=work-item] button').trigger('click')
    await flushPromises()
    expect(view.get('[data-stay-choice=A]').attributes('aria-pressed')).toBe(
      'true',
    )
    expect(
      (view.get('[name=healthDay]').element as HTMLInputElement).value,
    ).toBe('')
    expect(document.activeElement).toBe(view.get('[name=assessment]').element)
    await view.get('[name=healthDay]').setValue('2026-03-21')
    await view
      .get('[name=assessment]')
      .setValue('Opis z zachowanej dokumentacji')
    await view.get('.health-panel form').trigger('submit')
    await flushPromises()
    await view.get('[data-test=back]').trigger('click')
    await flushPromises()
    expect(view.text()).toContain('Brak spraw do uzupełnienia')
  } finally {
    view.unmount()
  }
})

it('pokazuje dostępny rok po korekcie początku pobytu', async () => {
  const view = mount(HealthPanel, {
    props: {
      stay: { ...stay, admittedOn: '2025-12-30' },
      entries,
      species: 'cat',
      currentDay: '2026-05-01',
    },
  })
  await view.get('.health-year select').setValue('2025')
  expect(view.text()).toContain('w 2025 r.')
  await view.setProps({ stay })
  expect(view.find('.health-year select').exists()).toBe(false)
  expect(view.get('[data-test=health-summary]').text()).toContain('2026')
  expect(view.text()).toContain('Dobry apetyt')
})
