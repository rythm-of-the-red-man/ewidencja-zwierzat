import { flushPromises, mount } from '@vue/test-utils'
import { expect, it, vi } from 'vitest'
import { invoke } from '@tauri-apps/api/core'
import AnimalCard from './AnimalCard.vue'
import { emptyHandover, type Card } from './api'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))

const first = {
  ...emptyHandover(),
  id: 'old',
  admittedOn: '2024-06-30',
  endedOn: '2024-08-01',
  condition: null,
  housing: null,
  municipality: null,
}
const card = {
  animal: {
    animalId: 'a',
    name: 'Fika',
    species: 'cat',
    speciesLabel: 'Kot',
    registryNumber: 'K-1',
    chip: '123',
    currentStayId: 'new',
    missingPhoto: null,
  },
  stays: [
    { ...first, id: 'new', admittedOn: '2025-01-01', endedOn: null },
    first,
  ],
  photoPreview: null,
  duties: [
    {
      stayId: 'old',
      markedOn: '2024-07-18',
      markedNumber: '123',
      chipSubmission: null,
      submissionRevision: 0,
      assessment: null,
      reproductionState: 'assessmentNeeded',
      windowStart: null,
      dueOn: null,
      evidenceOn: null,
    },
  ],
} as Card
vi.mocked(invoke).mockImplementation(async (cmd) =>
  cmd === 'get_care'
    ? {
        input: {
          observations: [],
          chipStatus: 'missing',
          markedOn: '2024-07-18',
          markedNumber: '123',
        },
      }
    : [],
)

it('otwiera potwierdzenie czipa w zakończonym pobycie i zapisuje bazę oraz rzeczywistą datę', async () => {
  const view = mount(AnimalCard, {
    attachTo: document.body,
    props: {
      card,
      focusSerial: 1,
      focus: { stayId: 'old', target: 'chipSubmission', field: 'databaseName' },
    },
  })
  try {
    await flushPromises()
    expect(view.get('[role=tab][aria-selected=true]').text()).toBe(
      'Opieka weterynaryjna',
    )
    const name = view.get('[name=databaseName]')
    expect(document.activeElement).toBe(name.element)
    expect(name.element.closest('details')?.open).toBe(true)
    await name.setValue('Przykładowa baza')
    await view.get('[name=submittedOn]').setValue('2024-08-05')
    await view.get('[data-test=chip-submission-form]').trigger('submit')
    await flushPromises()
    expect(invoke).toHaveBeenCalledWith('save_chip_submission', {
      stayId: 'old',
      markedOn: '2024-07-18',
      markedNumber: '123',
      input: {
        revision: 0,
        databaseName: 'Przykładowa baza',
        submittedOn: '2024-08-05',
      },
    })
  } finally {
    view.unmount()
  }
})
it('otwiera ocenę dojrzałości z właściwego pobytu i zapisuje ustalenia', async () => {
  const view = mount(AnimalCard, {
    attachTo: document.body,
    props: {
      card,
      focusSerial: 1,
      focus: { stayId: 'old', target: 'reproduction', field: 'assessment' },
    },
  })
  try {
    await flushPromises()
    const field = view.get('[name=maturity]')
    expect(document.activeElement).toBe(field.element)
    await field.setValue('mature')
    await view.get('[name=reproductiveStatus]').setValue('intact')
    await view.get('[name=assessedOn]').setValue('2024-07-10')
    await view.get('[data-test=reproduction-form]').trigger('submit')
    await flushPromises()
    expect(invoke).toHaveBeenCalledWith('save_reproduction_assessment', {
      stayId: 'old',
      input: {
        revision: 0,
        maturity: 'mature',
        status: 'intact',
        assessedOn: '2024-07-10',
      },
    })
  } finally {
    view.unmount()
  }
})

it('otwiera czynność do udokumentowania w wybranym pobycie, z możliwością wpisania przeciwwskazania lekarza', async () => {
  const view = mount(AnimalCard, {
    attachTo: document.body,
    props: {
      card,
      focusSerial: 1,
      focus: { stayId: 'old', target: 'reproduction', field: 'procedure' },
    },
  })
  try {
    await flushPromises()
    const field = view.get<HTMLSelectElement>('[name=kind]')
    expect(field.element.value).toBe('sterilization')
    expect(field.element.closest('details')?.open).toBe(true)
    await field.setValue('contraindication')
    await view.get('[name=on]').setValue('2024-07-26')
    await view
      .get('[name=note]')
      .setValue('Lekarz stwierdził przeciwwskazania do zabiegu.')
    await view.get('.clinical-panel form').trigger('submit')
    await flushPromises()
    expect(invoke).toHaveBeenCalledWith(
      'save_clinical_entry',
      expect.objectContaining({
        stayId: 'old',
        input: expect.objectContaining({
          kind: 'contraindication',
          on: '2024-07-26',
        }),
      }),
    )
  } finally {
    view.unmount()
  }
})

it('po wycofaniu błędnego potwierdzenia wskazuje konkretny czip i wersję do korekty', async () => {
  const confirmed: Card = {
    ...card,
    duties: [
      {
        ...card.duties![0],
        submissionRevision: 2,
        chipSubmission: {
          revision: 2,
          submittedOn: '2024-08-03',
          databaseName: 'Baza',
        },
      },
    ],
  }
  const view = mount(AnimalCard, {
    props: {
      card: confirmed,
      focusSerial: 1,
      focus: { stayId: 'old', target: 'chipSubmission', field: 'databaseName' },
    },
  })
  try {
    await flushPromises()
    const panel = view.get('[aria-label="Udostępnienie danych czipa"]')
    await panel
      .findAll('button')
      .find((b) => b.text() === 'Anuluj')!
      .trigger('click')
    await panel
      .findAll('button')
      .find((b) => b.text().includes('Wycofaj błędne'))!
      .trigger('click')
    await panel.get('form').trigger('submit')
    await flushPromises()
    expect(invoke).toHaveBeenCalledWith('withdraw_chip_submission', {
      stayId: 'old',
      markedOn: '2024-07-18',
      markedNumber: '123',
      expectedRevision: 2,
    })
  } finally {
    view.unmount()
  }
})

it('przy ponownej ocenie zmienionego wpisu lekarza wymaga ponownego wyboru ustania przeciwwskazań', async () => {
  const reassess: Card = {
    ...card,
    duties: [
      {
        ...card.duties![0],
        reproductionState: 'contraindicated',
        contraindicationKey: 'entry/2',
        assessment: {
          revision: 1,
          assessedOn: '2024-07-26',
          maturity: 'mature',
          status: 'cleared',
          reviewedContraindication: 'entry/1',
        },
      },
    ],
  }
  const view = mount(AnimalCard, {
    props: {
      card: reassess,
      focusSerial: 1,
      focus: { stayId: 'old', target: 'reproduction', field: 'assessment' },
    },
  })
  try {
    await flushPromises()
    expect(
      view.get<HTMLSelectElement>('[name=reproductiveStatus]').element.value,
    ).toBe('unknown')
    await view.get('[name=reproductiveStatus]').setValue('cleared')
    await view.get('[data-test=reproduction-form]').trigger('submit')
    await flushPromises()
    expect(invoke).toHaveBeenCalledWith('save_reproduction_assessment', {
      stayId: 'old',
      input: expect.objectContaining({
        status: 'cleared',
        reviewedContraindication: 'entry/2',
      }),
    })
  } finally {
    view.unmount()
  }
})
