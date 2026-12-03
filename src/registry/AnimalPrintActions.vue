<script setup lang="ts">
import { computed, ref, onBeforeUnmount, useId, watch } from 'vue'
import { dayLabel, errorMessage, isCardWideIssue, type WorkItem } from './api'
import {
  openAnimalPdf,
  readPrintData,
  renderAnimalPrint,
  saveAnimalPdf,
  type AnimalDocumentKind,
} from './animalPrint'
const props = defineProps<{
  animalId: string
  kind: AnimalDocumentKind
  items: WorkItem[]
  active: boolean
}>()
const titleId = useId()
const busy = ref(false),
  error = ref(''),
  notice = ref('')
const gaps = computed(() =>
  props.items.filter(
    (item) =>
      item.kind === 'gap' &&
      (props.kind === 'full'
        ? !['discharge', 'paperDischarge'].includes(item.target)
        : [
            'condition',
            'health',
            'clinical',
            'vaccination',
            'quarantine',
            'chip',
            'chipSubmission',
            'reproduction',
          ].includes(item.target)),
  ),
)
let version = 0
function reset() {
  version++
  busy.value = false
  error.value = ''
  notice.value = ''
}
watch(() => [props.animalId, props.kind, props.active], reset)
onBeforeUnmount(reset)
async function print(save: boolean) {
  if (busy.value || !props.active) return
  const token = ++version
  busy.value = true
  error.value = ''
  notice.value = ''
  try {
    const doc = await readPrintData(props.animalId)
    if (token !== version) return
    const bytes = await renderAnimalPrint(doc, props.kind)
    if (token !== version) return
    if (save) {
      const written = await saveAnimalPdf(props.kind, bytes, doc)
      if (written && token === version) notice.value = 'Zapisano plik PDF.'
    } else {
      await openAnimalPdf(bytes)
    }
  } catch (e) {
    if (token === version) error.value = errorMessage(e)
  } finally {
    if (token === version) busy.value = false
  }
}
</script>
<template>
  <section class="document-actions" :aria-labelledby="titleId">
    <h3 :id="titleId">{{ kind === 'full' ? 'Pełna karta zwierzęcia' : 'Dokumentacja opieki weterynaryjnej' }}</h3>
    <p>{{ kind === 'full'
      ? 'Dane zwierzęcia, historia pobytów i opieki.'
      : 'Historia zdrowia, szczepień i opieki ze wszystkich pobytów.' }}</p>
    <div class="actions">
      <button type="button" :disabled="busy" @click="print(false)">
        Otwórz PDF do wydruku
      </button>
      <button
        type="button"
        class="text-button"
        :disabled="busy"
        @click="print(true)"
      >
        Zapisz PDF…
      </button>
    </div>
    <details v-if="gaps.length">
      <summary>
        Braki do sprawdzenia przed wydrukiem ({{ gaps.length }})
      </summary>
      <ul>
        <li
          v-for="g in gaps"
          :key="[g.stayId, g.target, g.field, g.label].join('/')"
        >
          {{ g.label }} · {{ isCardWideIssue(g) ? 'Cała karta' : 'Pobyt od ' + dayLabel(g.admittedOn) }}
        </li>
      </ul>
    </details>
    <p v-if="busy" role="status">Przygotowywanie dokumentu…</p>
    <p v-if="notice" role="status">{{ notice }}</p>
    <p v-if="error" role="alert">{{ error }}</p>
  </section>
</template>
<style scoped>
.document-actions {
  padding: 1rem 0;
  border-bottom: 1px solid var(--line);
}
.document-actions h3, .document-actions p {
  margin: 0 0 .5rem;
}
.document-actions details {
  margin-top: 8px;
}
.document-actions .actions {
  flex-wrap: wrap;
}
.document-actions summary {
  cursor: pointer;
}
</style>
