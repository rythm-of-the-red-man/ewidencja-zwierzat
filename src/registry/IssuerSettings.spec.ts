import { flushPromises, mount } from '@vue/test-utils'
import { expect, it, vi } from 'vitest'
import { invoke } from '@tauri-apps/api/core'
import App from '../App.vue'
import IssuerSettings from './IssuerSettings.vue'
vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))

it('pozwala ustawić, ponownie odczytać i wyczyścić oznaczenie wydającego z kartoteki', async () => {
  let value = { name: '', details: '', revision: 0 }
  vi.mocked(invoke).mockImplementation(async (cmd, input) => {
    if (cmd === 'get_discharge_issuer') return { ...value }
    if (cmd === 'save_discharge_issuer') {
      const data = input as {
        name: string
        details: string
        expectedRevision: number
      }
      expect(data.expectedRevision).toBe(value.revision)
      value = {
        name: data.name,
        details: data.details,
        revision: value.revision + 1,
      }
      return { ...value }
    }
    return []
  })
  const view = mount(App, { attachTo: document.body })
  try {
    await view.get('[data-test=open-settings]').trigger('click')
    await view.get('.issuer-link').trigger('click')
    await flushPromises()
    expect(view.get('h1').text()).toBe('Dane placówki na dokumentach')
    await view.get('[name=issuerName]').setValue('Stowarzyszenie Testowe')
    await view.get('[name=issuerDetails]').setValue('Gdańsk\nAdres testowy')
    const listLink = view.get('[data-test=open-list]')
    await listLink.trigger('click')
    const keep = view.get('dialog button')
    expect(keep.text()).toBe('Wróć do wpisywania')
    expect(document.activeElement).toBe(keep.element)
    await keep.trigger('click')
    expect(document.activeElement).toBe(listLink.element)
    await view.get('form').trigger('submit')
    await flushPromises()
    expect(value.name).toBe('Stowarzyszenie Testowe')
    await view.get('.back').trigger('click')
    await view.get('.issuer-link').trigger('click')
    await flushPromises()
    expect(view.get<HTMLInputElement>('[name=issuerName]').element.value).toBe(
      value.name,
    )
    await view.get('[name=issuerName]').setValue('')
    await view.get('[name=issuerDetails]').setValue('')
    await view.get('form').trigger('submit')
    await flushPromises()
    expect(value).toEqual({ name: '', details: '', revision: 2 })
    await view.get('[name=issuerName]').setValue('Niezapisany szkic')
    await view.get('.back').trigger('click')
    await view.get('dialog button:last-child').trigger('click')
    expect(view.get('h1').text()).toBe('Ustawienia')
    expect(value.name).toBe('')
  } finally {
    view.unmount()
  }
})

it('blokuje nawigację w trakcie zapisu i pozwala wyjść bez pytania po jego zakończeniu', async () => {
  const original = { name: '', details: '', revision: 0 }
  let finish!: (result: typeof original) => void
  vi.mocked(invoke).mockImplementation(async cmd => {
    if (cmd === 'get_discharge_issuer') return original
    return new Promise(resolve => { finish = resolve })
  })
  const view = mount(IssuerSettings)
  try {
    await flushPromises()
    await view.get('[name=issuerName]').setValue('Placówka')
    await view.get('form').trigger('submit')
    const proceed = vi.fn()
    view.vm.requestLeave(null, proceed)
    expect(proceed).not.toHaveBeenCalled()
    expect(view.get<HTMLInputElement>('[name=issuerName]').element.disabled).toBe(true)
    expect(view.find('dialog').exists()).toBe(false)
    finish({ name: 'Placówka', details: '', revision: 1 })
    await flushPromises()
    expect(view.emitted('busy')?.slice(-2)).toEqual([[true], [false]])
    view.vm.requestLeave(null, proceed)
    expect(proceed).toHaveBeenCalledOnce()
  } finally {
    view.unmount()
  }
})
