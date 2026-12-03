<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref, useId, watch } from 'vue'
import { registry, errorMessage, stayStatusLabel, type AnimalRow } from './api'

const props = defineProps<{ initialQuery: string }>()
const emit = defineEmits<{
  back: []
  select: [row: AnimalRow]
  'open-existing': [id: string]
  'dismiss-preview': []
}>()
const searchId = useId()
const query = ref(props.initialQuery)
const searchField = ref<HTMLInputElement>()
const openCardButton = ref<HTMLButtonElement>()
const rows = ref<AnimalRow[]>()
const selected = ref<AnimalRow>()
const loading = ref(false)
const error = ref('')
let revision = 0
let timer: ReturnType<typeof setTimeout> | undefined

watch(selected, () => emit('dismiss-preview'), { flush: 'sync' })
watch(
  query,
  () => {
    clearTimeout(timer)
    ++revision
    selected.value = undefined
    rows.value = undefined
    loading.value = false
    error.value = ''
    if (query.value.trim()) timer = setTimeout(search, 200)
  },
  { flush: 'sync' },
)

async function search() {
  clearTimeout(timer)
  const term = query.value.trim()
  if (!term || loading.value) return
  const token = ++revision
  selected.value = undefined
  rows.value = undefined
  loading.value = true
  error.value = ''
  try {
    const matches = await registry.list(term)
    if (revision === token) rows.value = matches
  } catch (e) {
    if (revision === token) error.value = errorMessage(e)
  } finally {
    if (revision === token) loading.value = false
  }
}
onMounted(() => {
  searchField.value?.focus()
  if (query.value) void search()
})
onBeforeUnmount(() => {
  clearTimeout(timer)
  ++revision
})
defineExpose({ focusAfterCard: () => openCardButton.value?.focus() })
</script>
<template>
  <section class="admission-lookup register" aria-label="Sprawdź w kartotece">
    <h2>Sprawdź w kartotece</h2>
    <form class="lookup-search" @submit.prevent="search">
      <label :for="searchId">Imię, numer ewidencyjny lub czip</label>
      <div class="actions">
        <input ref="searchField" :id="searchId" v-model="query" type="search" />
        <button :disabled="loading || !query.trim()">
          Szukaj we wszystkich kartach
        </button>
      </div>
    </form>
    <p v-if="loading" role="status">Wyszukiwanie kart…</p>
    <p v-else-if="error" role="alert">{{ error }}</p>
    <p v-else-if="rows?.length === 0" role="status">
      Brak pasujących kart. Możesz zmienić wyszukiwanie lub wrócić do nowego
      przyjęcia.
    </p>
    <fieldset v-else-if="rows?.length" class="lookup-results">
      <legend>Wybierz kartę zwierzęcia</legend>
      <label v-for="row in rows" :key="row.animalId" class="lookup-row">
        <input type="radio" name="candidate" :value="row" v-model="selected" />
        <span>
          <strong
            >{{ row.name || 'Bez imienia' }} · {{ row.speciesLabel }}</strong
          >
          <span>
            {{ row.registryNumber || 'Karta ' + row.animalId.slice(0, 8) }} ·
            {{ row.chip ? 'Czip ' + row.chip : 'Brak numeru czipa' }}
          </span>
          <span>{{ stayStatusLabel(row, 'Pobyt zakończony') }}</span>
        </span>
      </label>
    </fieldset>
    <div v-if="selected" class="lookup-choice">
      <template v-if="selected.recordedDeath || selected.currentStayId">
        <p v-if="selected.recordedDeath">
          W tej karcie odnotowano śmierć zwierzęcia. Sprawdź wpis w karcie.
        </p>
        <button
          type="button"
          ref="openCardButton"
          @click="emit('open-existing', selected.animalId)"
        >
          {{
            selected.recordedDeath
              ? 'Otwórz kartę zwierzęcia'
              : 'Otwórz bieżący pobyt'
          }}
        </button>
      </template>
      <template v-else>
        <p>
          Czy to to samo zwierzę? Do kolejnego pobytu przeniesiesz datę
          przyjęcia, miejsce, kondycję, gminę i dane przekazania. Identyfikacja
          i opis zwierzęcia pochodzą z wybranej karty.
        </p>
        <button type="button" @click="emit('select', selected)">
          Potwierdzam tożsamość i przenoszę dane pobytu
        </button>
      </template>
    </div>
    <button type="button" @click="emit('back')">
      Wróć do formularza przyjęcia
    </button>
  </section>
</template>

<style scoped>
.admission-lookup {
  padding: 20px 24px;
}
.lookup-search {
  max-width: 46rem;
  margin-bottom: 1rem;
}
.lookup-search .actions {
  margin-top: 0.4rem;
  align-items: stretch;
}
.lookup-search input {
  margin: 0;
  flex: 1 1 15rem;
  min-width: 0;
}
.lookup-results {
  padding: 10px 16px;
  min-width: 0;
}
.lookup-row {
  display: flex;
  align-items: flex-start;
  gap: 0.75rem;
  padding: 0.7rem 0;
  cursor: pointer;
  overflow-wrap: anywhere;
}
.lookup-row + .lookup-row {
  border-top: 1px solid var(--line);
}
.lookup-row input {
  width: auto;
  margin: 0.25rem 0 0;
}
.lookup-row span span {
  display: block;
  font-weight: normal;
}
.lookup-choice {
  margin-bottom: 1rem;
}
</style>
