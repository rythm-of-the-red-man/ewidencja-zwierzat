import { flushPromises, mount } from '@vue/test-utils'
import { expect, it, vi } from 'vitest'
import { invoke } from '@tauri-apps/api/core'
import DataTransfer from './DataTransfer.vue'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))

it('porównuje ewidencje i pozwala zapisać stan komputera przed osobnym potwierdzeniem', async () => {
  const data = {
    token: 'preview-1', exportedAt: '2026-03-10T12:00:00Z',
    current: { shelter: 'Stara placówka', animals: 0, stays: 8 },
    package: { shelter: '', animals: 60, stays: 93 },
  }
  vi.mocked(invoke).mockImplementation(async (cmd) => cmd === 'preview_registry_import' ? data : true)
  const view = mount(DataTransfer)
  const click = async (label: string) => {
    await view.findAll('button').find((b) => b.text() === label)!.trigger('click')
    await flushPromises()
  }
  await click('Importuj dane')
  const comparison = view.findAll('tbody tr').map(row => [
    row.get('th[scope=row]').text(),
    ...row.findAll('td').map(cell => cell.findAll('span').map(span => span.text())),
  ])
  expect(comparison).toEqual([
    ['Placówka', ['Na tym komputerze', 'Stara placówka'], ['W wybranym pliku', 'Nazwa nieuzupełniona']],
    ['Liczba kart', ['Na tym komputerze', '0'], ['W wybranym pliku', '60']],
    ['Liczba pobytów', ['Na tym komputerze', '8'], ['W wybranym pliku', '93']],
  ])
  await click('Eksportuj obecną ewidencję')
  expect(invoke).not.toHaveBeenCalledWith('confirm_registry_import', expect.anything())
  await click('Anuluj import')
  expect(invoke).toHaveBeenCalledWith('cancel_registry_import', { token: data.token })
  expect(view.find('table').exists()).toBe(false)
  await click('Importuj dane')
  await click('Zastąp całą ewidencję')
  expect(invoke).toHaveBeenCalledWith('confirm_registry_import', { token: data.token })
  expect(view.emitted('imported')).toHaveLength(1)
  expect(view.emitted('busy')?.slice(-2)).toEqual([[true], [false]])
  view.unmount()
})
