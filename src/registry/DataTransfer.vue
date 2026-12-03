<script setup lang="ts">
import { onBeforeUnmount, ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { errorMessage } from './api'

interface Summary {
  shelter: string
  animals: number
  stays: number
}
interface Preview {
  token: string
  exportedAt: string
  package: Summary
  current: Summary
}
const fields = [
  { key: 'shelter', label: 'Placówka' },
  { key: 'animals', label: 'Liczba kart' },
  { key: 'stays', label: 'Liczba pobytów' },
] as const
const emit = defineEmits<{ imported: []; busy: [boolean] }>()
const preview = ref<Preview>()
const busy = ref(false)
const progress = ref('')
const error = ref('')
const message = ref('')
let mounted = true

async function run(label: string, action: () => Promise<void>) {
  if (busy.value) return
  busy.value = true
  progress.value = label
  emit('busy', true)
  error.value = ''
  message.value = ''
  try {
    await action()
  } catch (reason) {
    error.value = errorMessage(reason)
  } finally {
    busy.value = false
    progress.value = ''
    emit('busy', false)
  }
}
function exportData() {
  return run('Zapisywanie i sprawdzanie eksportu…', async () => {
    if (await invoke<boolean>('export_registry')) {
      message.value = 'Zapisano pełną ewidencję w wybranym pliku ZIP.'
    }
  })
}
function previewImport() {
  return run('Sprawdzanie pakietu i powiązań…', async () => {
    const result = await invoke<Preview | null>('preview_registry_import')
    if (!result) return
    if (mounted) preview.value = result
    else await invoke('cancel_registry_import', { token: result.token })
  })
}
function cancel() {
  const token = preview.value?.token
  if (!token) return
  return run('Zamykanie podglądu…', async () => {
    await invoke('cancel_registry_import', { token })
    preview.value = undefined
    message.value = 'Anulowano import.'
  })
}
function confirm() {
  const token = preview.value?.token
  if (!token) return
  return run('Zastępowanie ewidencji…', async () => {
    preview.value = undefined
    await invoke('confirm_registry_import', { token })
    message.value = 'Wczytano ewidencję z wybranego pliku.'
    emit('imported')
  })
}
onBeforeUnmount(() => {
  mounted = false
  if (preview.value) {
    void invoke('cancel_registry_import', { token: preview.value.token }).catch(() => {})
  }
})
const formatTime = (iso: string) =>
  new Intl.DateTimeFormat('pl-PL', { dateStyle: 'long', timeStyle: 'short' }).format(new Date(iso))
</script>
<template>
  <section class="register transfer">
    <template v-if="!preview">
      <h2>Eksport ewidencji</h2>
      <p>Zapisz wszystkie karty, pobyty, historię zmian i pliki w jednym pakiecie ZIP. Pakiet zawiera dane osobowe i jest zapisany bez szyfrowania. Wybierz miejsce dostępne dla upoważnionych osób.</p>
      <button type="button" :disabled="busy" @click="exportData">Eksportuj dane</button>
      <h2>Import ewidencji</h2>
      <p>Wybierz pakiet zapisany na tym lub innym komputerze. Po sprawdzeniu pliku zobaczysz podgląd i zdecydujesz o zastąpieniu obecnych danych.</p>
      <button type="button" :disabled="busy" @click="previewImport">Importuj dane</button>
    </template>
    <template v-else>
      <h2>Sprawdź dane przed zastąpieniem ewidencji</h2>
      <p>Data eksportu pakietu <strong>{{ formatTime(preview.exportedAt) }}</strong></p>
      <table>
        <caption>Porównanie ewidencji</caption>
        <thead><tr><th scope="col">Dane</th><th scope="col">Na tym komputerze</th><th scope="col">W wybranym pliku</th></tr></thead>
        <tbody>
          <tr v-for="field in fields" :key="field.key">
            <th scope="row">{{ field.label }}</th>
            <td>
              <span class="source-label" aria-hidden="true">Na tym komputerze</span>
              <span>{{ preview.current[field.key] === '' ? 'Nazwa nieuzupełniona' : preview.current[field.key] }}</span>
            </td>
            <td>
              <span class="source-label" aria-hidden="true">W wybranym pliku</span>
              <span>{{ preview.package[field.key] === '' ? 'Nazwa nieuzupełniona' : preview.package[field.key] }}</span>
            </td>
          </tr>
        </tbody>
      </table>
      <p>Potwierdzenie zastąpi całą ewidencję na tym komputerze. Aby zachować jej obecny stan, możesz teraz zapisać osobny plik.</p>
      <p>Przy przenoszeniu na nowy komputer wybierz eksport wykonany po ostatnim usunięciu danych osobowych. Starszy ZIP może nadal zawierać te dane.</p>
      <button type="button" :disabled="busy" @click="exportData">Eksportuj obecną ewidencję</button>
      <div class="actions">
        <button type="button" :disabled="busy" @click="cancel">Anuluj import</button>
        <button type="button" class="primary" :disabled="busy" @click="confirm">Zastąp całą ewidencję</button>
      </div>
    </template>
    <p v-if="progress || message" role="status">{{ progress || message }}</p>
    <p v-if="error" role="alert">{{ error }}</p>
  </section>
</template>
<style scoped>
.transfer { padding: 20px; max-width: 52rem; }
.transfer h2 { margin: 1.6rem 0 0.5rem; }
.transfer > h2:first-child { margin-top: 0; }
.transfer p { line-height: 1.5; }
.transfer .actions { margin-top: 1.3rem; flex-wrap: wrap; }
.transfer table { width: 100%; border-collapse: collapse; }
.transfer th, .transfer td { text-align: left; vertical-align: top; padding: 0.55rem; border-bottom: 1px solid #d6dad9; overflow-wrap: anywhere; }
.transfer caption { text-align: left; font-weight: 600; padding-block: 0.6rem; }
.source-label { display: none; }
@media (max-width: 680px) {
  .transfer thead {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
  }
  .transfer tbody, .transfer tbody tr, .transfer tbody th { display: block; }
  .transfer tbody tr { padding: .5rem 0; border-top: 1px solid var(--line); }
  .transfer tbody th, .transfer tbody td { border: 0; padding: .35rem .5rem; }
  .transfer tbody td {
    display: grid;
    gap: .25rem .75rem;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 9rem), 1fr));
  }
  .source-label { display: block; color: var(--muted); }
}
</style>
