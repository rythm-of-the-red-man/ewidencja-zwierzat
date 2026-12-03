import { enableAutoUnmount, flushPromises, mount } from '@vue/test-utils'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { invoke } from '@tauri-apps/api/core'
import DischargePanel from './DischargePanel.vue'
import { renderDischargePdf } from './dischargePdf'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))
vi.mock('./dischargePdf', () => ({ renderDischargePdf: vi.fn() }))
enableAutoUnmount(afterEach)

function content(name: string) {
  return {
    formatVersion: 1,
    sections: [
      { title: 'Identyfikacja', rows: [{ label: 'Imię', value: name }] },
    ],
    missing: ['Data ważenia'],
  }
}
const original = {
  version: 1,
  createdOn: '2024-06-02',
  handedOn: null,
  document: content('Azor'),
}
const corrected = {
  version: 2,
  createdOn: '2024-06-03',
  handedOn: null,
  document: content('Reksio'),
}
const released = { stayId: 'stary', endedOn: '2024-06-01', open: true }
const rpc = vi.mocked(invoke)
beforeEach(() => {
  vi.resetAllMocks()
  vi.mocked(renderDischargePdf).mockResolvedValue('dane-pdf')
})

it('pobiera podgląd dopiero po rozwinięciu i pokazuje braki przed wydaniem zwierzęcia', async () => {
  rpc.mockImplementation(async (cmd) => {
    if (cmd === 'list_discharge_versions') return []
    if (cmd === 'preview_discharge') return content('Azor')
    throw Error(cmd)
  })
  const view = mount(DischargePanel, {
    props: { stayId: 'bieżący', endedOn: null },
  })
  expect(rpc).not.toHaveBeenCalled()
  await view.get('[data-test="toggle-discharge"]').trigger('click')
  await flushPromises()
  expect(view.get('[data-test="discharge-preview"]').text()).toContain('Azor')
  expect(view.text()).toContain('Data ważenia')
  expect(view.find('[data-test="issue-discharge"]').exists()).toBe(false)
  expect(view.text()).toContain('wydania zwierzęcia')
})

it('po świadomym otwarciu korekty zachowuje tę samą treść i PDF co w podglądzie', async () => {
  rpc.mockImplementation(async (cmd) => {
    if (cmd === 'list_discharge_versions') return [original]
    if (cmd === 'preview_discharge') return corrected.document
    if (cmd === 'preview_discharge_pdf') return
    if (cmd === 'issue_discharge') return corrected
    throw Error(cmd)
  })
  const view = mount(DischargePanel, { props: released })
  await flushPromises()
  expect(view.get('[data-test="discharge-copy"]').text()).toContain('Azor')
  expect(rpc).not.toHaveBeenCalledWith('preview_discharge', expect.anything())
  await view.get('[data-test="new-discharge-preview"]').trigger('click')
  await flushPromises()
  expect(view.get('[data-test="discharge-preview"]').text()).toContain('Reksio')
  await view.get('[data-test="preview-pdf"]').trigger('click')
  await flushPromises()
  expect(rpc).toHaveBeenCalledWith('preview_discharge_pdf', {
    pdfBase64: 'dane-pdf',
  })
  expect(view.emitted('saved')).toBeUndefined()
  await view.get('[data-test="issue-discharge"]').trigger('click')
  await flushPromises()
  expect(renderDischargePdf).toHaveBeenCalledExactlyOnceWith(
    corrected.document,
    2,
  )
  expect(rpc).toHaveBeenCalledWith('issue_discharge', {
    stayId: 'stary',
    expectedVersion: 1,
    expectedDocument: corrected.document,
    pdfBase64: 'dane-pdf',
  })
  expect(view.get('[data-test="discharge-copy"]').text()).toContain('Reksio')
  expect(view.emitted('saved')).toHaveLength(1)
})

it('drukuje lub eksportuje zachowany PDF wskazanej wersji i osobno potwierdza jej przekazanie', async () => {
  rpc.mockImplementation(async (cmd) => {
    if (cmd === 'list_discharge_versions') return [corrected, original]
    if (cmd === 'open_discharge_pdf') throw 'Brak czytnika PDF.'
    if (cmd === 'save_discharge_pdf') return true
    if (cmd === 'confirm_discharge') return
    throw Error(cmd)
  })
  const view = mount(DischargePanel, { props: released })
  await flushPromises()
  await view.get('[data-version="1"]').trigger('click')
  expect(view.get('[data-test="discharge-copy"]').text()).toContain('Azor')
  await view.get('[data-test="open-pdf"]').trigger('click')
  await flushPromises()
  expect(view.get('[role="alert"]').text()).toContain('Brak czytnika PDF')
  expect(rpc).toHaveBeenCalledWith('open_discharge_pdf', {
    stayId: 'stary',
    version: 1,
  })
  await view.get('[data-test="save-pdf"]').trigger('click')
  await flushPromises()
  expect(rpc).toHaveBeenCalledWith('save_discharge_pdf', {
    stayId: 'stary',
    version: 1,
  })
  expect(renderDischargePdf).not.toHaveBeenCalled()
  expect(view.emitted('saved')).toBeUndefined()
  const date = view.get<HTMLInputElement>('input[name="handedOn"]')
  expect(date.element.value).toBe('')
  expect(date.attributes('min')).toBe('2024-06-02')
  await date.setValue('2024-06-04')
  await view.get('form').trigger('submit')
  await flushPromises()
  expect(rpc).toHaveBeenCalledWith('confirm_discharge', {
    stayId: 'stary',
    version: 1,
    handedOn: '2024-06-04',
  })
  expect(view.emitted('saved')).toHaveLength(1)
  expect(view.find('input[name="handedOn"]').exists()).toBe(false)
  await view.get('[data-version="2"]').trigger('click')
  expect(
    view.get<HTMLInputElement>('input[name="handedOn"]').element.value,
  ).toBe('')
})

it('udostępnia tylko zachowane kopie po korekcie wydania i ukrywa pustą sekcję', async () => {
  rpc.mockImplementation(async (cmd, args) => {
    if (cmd === 'list_discharge_versions')
      return args && 'stayId' in args && args.stayId === 'stary'
        ? [original]
        : []
    throw Error(cmd)
  })
  const view = mount(DischargePanel, {
    props: { ...released, archivedOnly: true },
  })
  await flushPromises()
  expect(view.get('[data-test="discharge-copy"]').text()).toContain('Azor')
  expect(view.find('[data-test="open-pdf"]').exists()).toBe(true)
  expect(view.find('[data-test="new-discharge-preview"]').exists()).toBe(false)
  expect(view.find('form').exists()).toBe(false)
  await view.setProps({ stayId: 'inny' })
  await flushPromises()
  expect(view.find('[data-test="discharge-panel"]').exists()).toBe(false)
  expect(rpc).not.toHaveBeenCalledWith('preview_discharge', expect.anything())
})

it('pomija spóźniony podgląd po zmianie pobytu', async () => {
  let finish!: (value: ReturnType<typeof content>) => void
  rpc.mockImplementation(async (cmd, args) => {
    const old = args && 'stayId' in args && args.stayId === 'stary'
    if (cmd === 'list_discharge_versions') return []
    if (cmd === 'preview_discharge')
      return old
        ? new Promise((resolve) => {
            finish = resolve
          })
        : content('Rudy')
    throw Error(cmd)
  })
  const view = mount(DischargePanel, { props: released })
  await flushPromises()
  await view.get('[data-test="new-discharge-preview"]').trigger('click')
  await flushPromises()
  await view.setProps({ stayId: 'nowy', endedOn: null })
  await flushPromises()
  finish(content('Azor'))
  await flushPromises()
  expect(view.get('[data-test="discharge-preview"]').text()).toContain('Rudy')
  expect(view.text()).not.toContain('Azor')
  expect(view.find('[data-test="issue-discharge"]').exists()).toBe(false)
})

it('po zmianie danych odświeża podgląd i generuje PDF dla nowej treści', async () => {
  let current = content('Reks')
  vi.mocked(renderDischargePdf)
    .mockResolvedValueOnce('pierwotny-pdf')
    .mockResolvedValueOnce('nowy-pdf')
  rpc.mockImplementation(async (cmd, args) => {
    if (cmd === 'list_discharge_versions') return []
    if (cmd === 'preview_discharge') return current
    if (cmd === 'issue_discharge') {
      if (args && 'pdfBase64' in args && args.pdfBase64 === 'nowy-pdf')
        return { ...original, document: current }
      throw 'Dane zmieniły się. Odśwież podgląd.'
    }
    throw Error(cmd)
  })
  const view = mount(DischargePanel, { props: released })
  await flushPromises()
  expect(view.text()).toContain('Brak zachowanej kopii PDF z tego wydania')
  expect(rpc).not.toHaveBeenCalledWith('preview_discharge', expect.anything())
  await view.get('[data-test="new-discharge-preview"]').trigger('click')
  await flushPromises()
  await view.get('[data-test="issue-discharge"]').trigger('click')
  await flushPromises()
  expect(view.get('[role="alert"]').text()).toContain('Odśwież podgląd')
  expect(view.emitted('saved')).toBeUndefined()
  current = content('Burek')
  await view
    .findAll('button')
    .find((button) => button.text() === 'Odśwież podgląd')!
    .trigger('click')
  await flushPromises()
  expect(view.get('[data-test="discharge-preview"]').text()).toContain('Burek')
  await view.get('[data-test="issue-discharge"]').trigger('click')
  await flushPromises()
  expect(rpc).toHaveBeenLastCalledWith('issue_discharge', {
    stayId: 'stary',
    expectedVersion: 0,
    expectedDocument: content('Burek'),
    pdfBase64: 'nowy-pdf',
  })
  expect(view.get('[data-test="discharge-copy"]').text()).toContain('Burek')
  expect(view.emitted('saved')).toHaveLength(1)
})

it('nie wystawia wypisu, jeśli użytkownik zmienił pobyt podczas składania PDF', async () => {
  let finish!: (pdf: string) => void
  vi.mocked(renderDischargePdf).mockImplementation(
    () =>
      new Promise((resolve) => {
        finish = resolve
      }),
  )
  rpc.mockImplementation(async (cmd) => {
    if (cmd === 'list_discharge_versions') return []
    if (cmd === 'preview_discharge') return content('Zola')
    throw Error(cmd)
  })
  const view = mount(DischargePanel, { props: released })
  await flushPromises()
  await view.get('[data-test="new-discharge-preview"]').trigger('click')
  await flushPromises()
  await view.get('[data-test="issue-discharge"]').trigger('click')
  await view.setProps({ stayId: 'nowy', endedOn: null, open: false })
  finish('stary-pdf')
  await flushPromises()
  expect(rpc).not.toHaveBeenCalledWith('issue_discharge', expect.anything())
  expect(view.find('[data-test="discharge-preview"]').exists()).toBe(false)
})

it('nie zapisuje daty innej wersji, zgłasza błąd potwierdzenia, a anulowanie zapisu PDF nie zmienia statusu', async () => {
  rpc.mockImplementation(async (cmd) => {
    if (cmd === 'list_discharge_versions')
      return [
        { ...corrected, handedOn: null },
        { ...original, handedOn: null },
      ]
    if (cmd === 'save_discharge_pdf') return false
    if (cmd === 'confirm_discharge')
      throw 'Przekazanie odnotowano już z inną datą.'
    throw Error(cmd)
  })
  const view = mount(DischargePanel, { props: released })
  await flushPromises()
  await view.get('input[name="handedOn"]').setValue('2024-06-05')
  await view.get('[data-version="1"]').trigger('click')
  expect(
    view.get<HTMLInputElement>('input[name="handedOn"]').element.value,
  ).toBe('')
  await view.get('[data-test="save-pdf"]').trigger('click')
  await flushPromises()
  expect(view.find('[role="status"]').exists()).toBe(false)
  await view.get('input[name="handedOn"]').setValue('2024-06-01')
  await view.get('form').trigger('submit')
  expect(rpc).not.toHaveBeenCalledWith('confirm_discharge', expect.anything())
  await view.get('input[name="handedOn"]').setValue('2024-06-06')
  await view.get('form').trigger('submit')
  await flushPromises()
  expect(view.get('[role="alert"]').text()).toContain('inną datą')
  expect(view.emitted('saved')).toBeUndefined()
})

it('przy błędzie odczytu bieżących danych nadal udostępnia wcześniej pobraną kopię archiwalną', async () => {
  let readable = true
  rpc.mockImplementation(async (cmd) => {
    if (cmd === 'list_discharge_versions' && readable) return [original]
    throw 'Nie udało się odczytać danych.'
  })
  const view = mount(DischargePanel, { props: released })
  await flushPromises()
  readable = false
  await view.get('[data-test="new-discharge-preview"]').trigger('click')
  await flushPromises()
  expect(view.get('[role="alert"]').text()).toContain('odczytać')
  expect(view.find('[data-test="issue-discharge"]').exists()).toBe(false)
  await view.get('[data-version="1"]').trigger('click')
  expect(view.get('[data-test="discharge-copy"]').text()).toContain('Azor')
})

it('po błędzie czytnika zapisuje dokładny podgląd bez wystawiania wypisu', async () => {
  rpc.mockImplementation(async (command) => {
    if (command === 'list_discharge_versions') return []
    if (command === 'preview_discharge') return original.document
    if (command === 'preview_discharge_pdf') throw 'Brak czytnika PDF'
    if (command === 'save_discharge_preview_pdf') return true
    throw Error(command)
  })
  const view = mount(DischargePanel, { props: { ...released, endedOn: null } })
  await flushPromises()
  await view.get('[data-test=preview-pdf]').trigger('click')
  await flushPromises()
  await view.get('[data-test=save-preview-pdf]').trigger('click')
  await flushPromises()
  expect(renderDischargePdf).toHaveBeenCalledTimes(1)
  expect(rpc).toHaveBeenCalledWith('save_discharge_preview_pdf', {
    pdfBase64: 'dane-pdf',
  })
  expect(view.emitted('saved')).toBeUndefined()
})
