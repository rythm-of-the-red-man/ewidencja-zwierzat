<script setup lang="ts">
import { computed, ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { version } from '../../package.json'
import { errorMessage } from './api'

const props = defineProps<{ message: string; loading: boolean }>()
defineEmits<{ retry: [] }>()
const opening = ref(false)
const busy = computed(() => props.loading || opening.value)
const actionError = ref('')
const copyStatus = ref('')
const details = ref<HTMLElement>()
const system = /Mac/.test(navigator.platform)
  ? 'macOS'
  : /Win/.test(navigator.platform)
    ? 'Windows'
    : ''
const report = computed(() =>
  [
    `Ewidencja schroniska ${version}`,
    system,
    'Otwieranie kartoteki',
    props.message,
  ]
    .filter(Boolean)
    .join(' · '),
)

async function openResource(target: 'releases' | 'folder' | 'issues') {
  if (busy.value) return
  opening.value = true
  actionError.value = ''
  try {
    await invoke('open_recovery_resource', { target })
  } catch (error) {
    actionError.value = errorMessage(error)
  } finally {
    opening.value = false
  }
}

async function copyDetails() {
  try {
    await navigator.clipboard.writeText(report.value)
    copyStatus.value = 'Skopiowano szczegóły zgłoszenia.'
  } catch {
    if (details.value) window.getSelection()?.selectAllChildren(details.value)
    copyStatus.value = 'Skopiuj zaznaczony tekst skrótem Ctrl+C lub ⌘C.'
  }
}
</script>

<template>
  <section class="register recovery" aria-labelledby="recovery-title">
    <h1 id="recovery-title">Nie udało się otworzyć kartoteki</h1>
    <p role="alert">{{ message }}</p>
    <p>
      Zachowaj pliki kartoteki. Jeśli problem pojawił się po zmianie wersji,
      sprawdź, czy jest dostępne nowsze wydanie programu. Po instalacji otwórz
      aplikację ponownie.
    </p>
    <div class="actions">
      <button
        class="primary"
        data-test="recovery-releases"
        :disabled="busy"
        @click="openResource('releases')"
      >
        Zobacz wydania programu
      </button>
      <button
        data-test="recovery-retry"
        :disabled="busy"
        @click="$emit('retry')"
      >
        {{ loading ? 'Wczytywanie…' : 'Ponów odczyt kartoteki' }}
      </button>
    </div>
    <h2>Jeśli problem się powtarza</h2>
    <p>
      Skopiuj poniższy opis do zgłoszenia na GitHubie. Zgłoszenia są publiczne.
      Nie dołączaj bazy, zdjęć ani danych osobowych.
    </p>
    <p ref="details" class="report" data-test="recovery-details">
      {{ report }}
    </p>
    <div class="actions">
      <button data-test="recovery-copy" :disabled="busy" @click="copyDetails">
        Kopiuj szczegóły
      </button>
      <button
        data-test="recovery-issues"
        :disabled="busy"
        @click="openResource('issues')"
      >
        Zgłoś problem
      </button>
      <button
        data-test="recovery-folder"
        :disabled="busy"
        @click="openResource('folder')"
      >
        Otwórz folder danych
      </button>
    </div>
    <p v-if="copyStatus" role="status">{{ copyStatus }}</p>
    <p v-if="actionError" role="alert">{{ actionError }}</p>
  </section>
</template>

<style scoped>
.recovery {
  max-width: 46rem;
  margin: 2rem auto;
  padding: clamp(1.25rem, 4vw, 2rem);
}
.recovery h1 {
  margin-top: 0;
}
.recovery h2 {
  border-top: 1px solid var(--line);
  padding-top: 1.5rem;
  margin-top: 1.75rem;
}
.report {
  padding: 0.75rem 1rem;
  background: var(--paper);
  border-radius: 5px;
  overflow-wrap: anywhere;
  user-select: all;
}
.actions {
  flex-wrap: wrap;
}
</style>
