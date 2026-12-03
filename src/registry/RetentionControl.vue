<script setup lang="ts">
import { reportCardSave } from './cardEdits'
import { computed, onBeforeUnmount, ref, useId, watch } from 'vue'
import { dayLabel, errorMessage, type Stay } from './api'
import {
  applyRetention,
  previewRetention,
  retentionLabels,
  type RetentionCategory,
  type RetentionPreview,
} from './retention'

const props = defineProps<{ stay: Stay; active: boolean }>()
const emit = defineEmits<{ retired: [category: RetentionCategory] }>()
const panelId = useId()
const expanded = ref(false)
const category = ref<RetentionCategory | ''>('')
const preview = ref<RetentionPreview>()
const confirmed = ref(false)
const busy = ref<'preview' | 'apply'>()
const error = ref('')
const notice = ref('')
let generation = 0
const eligible = computed(() => {
  const result = preview.value
  return (
    result &&
    result.affectedRows > 0 &&
    result.token &&
    !result.blockedReason &&
    !result.decidedOn &&
    !props.stay.retention?.[result.category]
  )
})

function clearPreview() {
  generation++
  preview.value = undefined
  confirmed.value = false
  error.value = ''
  notice.value = ''
  if (busy.value === 'preview') busy.value = undefined
}
function close() {
  expanded.value = false
  category.value = ''
  clearPreview()
}
watch(
  () => props.active,
  (active) => {
    if (!active) close()
  },
)
watch([() => props.stay.id, () => props.stay.endedOn], close)
onBeforeUnmount(() => {
  generation++
})

async function review() {
  if (!props.active || busy.value || !category.value) return
  clearPreview()
  const request = generation
  busy.value = 'preview'
  try {
    const result = await previewRetention(props.stay.id, category.value)
    if (request === generation) preview.value = result
  } catch (reason) {
    if (request === generation) error.value = errorMessage(reason)
  } finally {
    if (request === generation) busy.value = undefined
  }
}
async function apply() {
  const result = preview.value
  if (
    !props.active ||
    busy.value ||
    !eligible.value ||
    !confirmed.value ||
    !result
  )
    return
  const request = generation
  busy.value = 'apply'
  try {
    await applyRetention(result, confirmed.value)
    emit('retired', result.category)
    if (request === generation) {
      preview.value = undefined
      confirmed.value = false
      category.value = ''
      notice.value = `Usunięto ${retentionLabels[result.category].toLocaleLowerCase('pl')} z tego pobytu.`
    }
  } catch (reason) {
    if (request === generation) {
      preview.value = undefined
      confirmed.value = false
      error.value = errorMessage(reason)
    }
  } finally {
    busy.value = undefined
  }
}
reportCardSave(() => busy.value === 'apply')
</script>

<template>
  <section class="intake-section retention" data-test="retention">
    <h4>
      <button
        type="button"
        class="disclosure"
        data-test="toggle-retention"
        :aria-expanded="expanded"
        :aria-controls="panelId"
        :disabled="busy === 'apply'"
        @click="expanded ? close() : (expanded = true)"
      >
        <span aria-hidden="true">{{ expanded ? '▾' : '▸' }}</span>
        Retencja danych pobytu
        <small>Sprawdź, które dane można usunąć</small>
      </button>
    </h4>
    <div v-show="expanded" :id="panelId" class="retention-body">
      <label
        >Kategoria do sprawdzenia
        <select
          v-model="category"
          name="retentionCategory"
          :disabled="busy === 'apply'"
          @change="clearPreview"
        >
          <option value="" disabled>Wybierz kategorię</option>
          <option
            v-for="(label, value) in retentionLabels"
            :key="value"
            :value="value"
          >
            {{ label }}{{ stay.retention?.[value] ? ' (usunięto)' : '' }}
          </option>
        </select>
      </label>
      <button
        v-if="!preview"
        type="button"
        data-test="preview-retention"
        :disabled="!category || !!busy"
        @click="review"
      >
        Sprawdź zakres i termin
      </button>
      <p v-if="busy" role="status">
        {{ busy === 'preview' ? 'Wczytywanie zakresu…' : 'Usuwanie danych…' }}
      </p>
      <p v-if="error" role="alert">{{ error }}</p>
      <p v-if="notice" role="status" class="save-notice">{{ notice }}</p>
      <template v-if="preview">
        <h5>
          {{ retentionLabels[preview.category] }} · pobyt zakończony
          {{ dayLabel(preview.endedOn) }}
        </h5>
        <template v-if="preview.category === 'sender'">
          <p>
            Usunięcie obejmuje imię i nazwisko lub nazwę, siedzibę, adres i opis
            okoliczności przyjęcia, także we wcześniejszych wersjach
            przekazania.
          </p>
          <dl>
            <dt>Bieżący wpis z danymi</dt>
            <dd>{{ preview.affectedRows - preview.senderRevisions }}</dd>
            <dt>Wcześniejsze wersje z danymi</dt>
            <dd>{{ preview.senderRevisions }}</dd>
          </dl>
        </template>
        <template v-else-if="preview.category === 'recipient'">
          <p>
            Usunięcie obejmuje imię i nazwisko lub nazwę, miejscowość i adres
            odbiorcy we wszystkich wersjach, w których zapisano wydanie
            zwierzęcia.
          </p>
          <dl>
            <dt>
              Wersje zakończenia pobytu z danymi (w tym bieżąca, jeśli zawiera
              dane)
            </dt>
            <dd>{{ preview.exitRevisions }}</dd>
          </dl>
        </template>
        <template v-else-if="preview.category === 'foster'">
          <p>
            Usunięcie obejmuje adres domu tymczasowego oraz imię i nazwisko
            osoby prowadzącej dom we wszystkich wersjach wpisów dla tego pobytu.
            Daty przekazania i powrotu zwierzęcia pozostaną w ewidencji.
          </p>
          <dl>
            <dt>Wersje wpisów z danymi opiekuna</dt>
            <dd>{{ preview.affectedRows }}</dd>
          </dl>
        </template>
        <template v-else>
          <p>
            Usunięcie obejmuje treść i pliki wszystkich zachowanych wersji
            wypisu, notatki o wypisach papierowych oraz ich skany. W ewidencji
            pozostaną identyfikatory dokumentów i zapisane daty.
          </p>
          <dl>
            <dt>Wersje cyfrowe z plikiem PDF</dt>
            <dd>{{ preview.digitalCopies }}</dd>
            <dt>Wpisy o wypisach papierowych</dt>
            <dd>{{ preview.paperCopies }}</dd>
            <dt>Pliki skanów</dt>
            <dd>{{ preview.scans }}</dd>
          </dl>
        </template>
        <p v-if="preview.earliestOn">
          Najwcześniejsza data według reguł aplikacji ·
          <strong>{{ dayLabel(preview.earliestOn) }}</strong>
        </p>
        <p v-if="preview.decidedOn" class="notice">
          Usunięto tę kategorię {{ dayLabel(preview.decidedOn) }}.
        </p>
        <p v-else-if="preview.blockedReason" class="notice">
          {{ preview.blockedReason }}
        </p>
        <p v-else-if="!preview.affectedRows" class="notice">
          Brak danych do usunięcia w tej kategorii.
        </p>
        <template v-if="eligible">
          <p v-if="preview.category !== 'documents'">
            Archiwalne wypisy i skany mogą zawierać te dane. Sprawdź je osobno w
            kategorii „Archiwalne wypisy i skany”.
          </p>
          <p>
            Operacja trwale usuwa wskazane dane z tej ewidencji. Sprawdź też
            pozostałe notatki pracowników, wydruki i pliki zapisane poza
            aplikacją. Wcześniejsze eksporty ZIP mogą nadal zawierać te dane.
            Wczytanie takiego pliku na innym komputerze może je przywrócić.
          </p>
          <label class="acknowledgement">
            <input
              v-model="confirmed"
              name="retentionConfirmed"
              type="checkbox"
              :disabled="!!busy"
            />
            Potwierdzam decyzję administratora danych. Sprawdzono wszystkie cele
            i okresy przechowywania. Wybrane dane można już usunąć.
          </label>
        </template>
        <div class="actions">
          <button
            type="button"
            data-test="cancel-retention"
            :disabled="busy === 'apply'"
            @click="close"
          >
            Anuluj
          </button>
          <button
            v-if="eligible"
            type="button"
            class="delete"
            data-test="apply-retention"
            :disabled="!confirmed || !!busy"
            @click="apply"
          >
            Usuń dane wybranej kategorii
          </button>
        </div>
      </template>
    </div>
  </section>
</template>

<style scoped>
.retention h4 {
  margin: 0;
}
.disclosure {
  width: 100%;
  padding: 13px 16px;
  text-align: left;
  border: 0;
}
.retention-body {
  max-width: 46rem;
  padding: 0 16px 16px;
}
.disclosure small {
  display: block;
  margin: .25rem 0 0 1.05rem;
  font-weight: normal;
}
.retention-body > label {
  margin: 0 0 12px;
}
.retention h5 {
  font-size: 1rem;
  margin: 1rem 0 0;
}
.acknowledgement {
  display: flex;
  align-items: flex-start;
  gap: 8px;
  line-height: 1.45;
}
.acknowledgement input {
  flex: 0 0 auto;
  width: 1.1rem;
  margin: 3px 0 0;
}
.actions {
  flex-wrap: wrap;
}
.delete {
  color: #842923;
  border-color: #9c554e;
}
</style>
