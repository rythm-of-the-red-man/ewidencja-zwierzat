import { mount } from '@vue/test-utils'
import { expect, it } from 'vitest'
import App from './App.vue'
it('otwiera kartotekę i pozwala rozpocząć przyjęcie', () => {
  const view = mount(App)
  expect(view.get('h1').text()).toBe('Kartoteka')
  expect(
    view.findAll('button').some((b) => b.text().includes('Przyjmij zwierzę')),
  ).toBe(true)
})

it('otwiera osobną ewidencję spacerów i wraca do kartoteki', async () => {
  const view = mount(App, { global: { stubs: { OutingsView: true } } })
  await view.get('[data-test=open-outings]').trigger('click')
  expect(view.get('h1').text()).toBe('Spacery i wybieg')
  expect(view.find('outings-view-stub').exists()).toBe(true)
  await view.get('[data-test=open-list]').trigger('click')
  expect(view.get('h1').text()).toBe('Kartoteka')
  view.unmount()
})

it('otwiera bezpłatny eksport i import z kartoteki i blokuje powrót podczas zapisu', async () => {
  const view = mount(App, { global: { stubs: { DataTransfer: true } } })
  await view.get('[data-test=open-settings]').trigger('click')
  await view.get('[data-test=open-transfer]').trigger('click')
  expect(view.get('h1').text()).toBe('Kopia i przenoszenie danych')
  const transfer = view.getComponent({ name: 'DataTransfer' })
  transfer.vm.$emit('busy', true)
  await view.vm.$nextTick()
  expect(view.get('button.back').attributes('disabled')).toBeDefined()
  expect(view.get('[data-test=open-list]').attributes('disabled')).toBeDefined()
  transfer.vm.$emit('busy', false)
  await view.vm.$nextTick()
  await view.get('button.back').trigger('click')
  expect(view.get('h1').text()).toBe('Ustawienia')
  view.unmount()
})
