<script setup lang="ts">
import { reportCardSave } from './cardEdits'
import { computed, ref } from 'vue'
import { createRequestId, dayLabel, errorMessage, today, type Stay } from './api'
import { listStayOutings, outingKindLabel, type OutingEntry } from './outings'
import {
  listOutingExceptions,
  saveOutingException,
  outingReasonLabels,
  type OutingException,
  type OutingReason,
} from './outingExceptions'

const props = defineProps<{ stay: Stay; currentDay?: string }>()
const lastDay = computed(() => {
  const day = props.currentDay ?? today()
  return props.stay.endedOn && props.stay.endedOn < day
    ? props.stay.endedOn
    : day
})
const outings = ref<OutingEntry[]>([])
const exceptions = ref<OutingException[]>([])
const loading = ref(false),
  loaded = ref(false),
  busy = ref(false)
const loadError = ref(''),
  saveError = ref(''),
  notice = ref('')
const draft = ref<{
  id: string
  revision: number
  reason: OutingReason | ''
  start: string
  end: string | null
}>()
const confirmVoid = ref('')
async function refresh() {
  if (loading.value) return
  loading.value = true
  loadError.value = ''
  try {
    const [rows, reasons] = await Promise.all([
      listStayOutings(props.stay.id),
      listOutingExceptions(props.stay.id),
    ])
    outings.value = rows
    exceptions.value = reasons
    loaded.value = true
  } catch (e) {
    loadError.value = errorMessage(e)
  } finally {
    loading.value = false
  }
}
function onToggle(event: Event) {
  if ((event.currentTarget as HTMLDetailsElement).open && !loaded.value)
    void refresh()
}
function closeEditor() {
  draft.value = undefined
  confirmVoid.value = ''
  saveError.value = ''
}
function askVoid(id: string) {
  closeEditor()
  notice.value = ''
  confirmVoid.value = id
}
function reload() {
  closeEditor()
  void refresh()
}
function edit(entry?: OutingException) {
  saveError.value = ''
  notice.value = ''
  confirmVoid.value = ''
  draft.value = entry
    ? { ...entry }
    : {
        id: createRequestId(),
        revision: 0,
        reason: '',
        start: lastDay.value,
        end: null,
      }
}
async function save(input: OutingException) {
  if (busy.value) return
  busy.value = true
  saveError.value = ''
  notice.value = ''
  try {
    await saveOutingException(props.stay.id, input)
    draft.value = undefined
    confirmVoid.value = ''
    notice.value = input.voided
      ? 'Anulowano błędny wyjątek.'
      : 'Zapisano wyjątek.'
    await refresh()
  } catch (e) {
    saveError.value = errorMessage(e)
  } finally {
    busy.value = false
  }
}
function submit() {
  if (draft.value?.reason)
    void save({
      ...draft.value,
      reason: draft.value.reason,
      end: draft.value.end || null,
      voided: false,
    })
}
function endLabel(row: OutingException) {
  const ended = props.stay.endedOn
  const end = ended && (!row.end || ended < row.end) ? ended : row.end
  return end ? 'do ' + dayLabel(end) : 'bez ustalonej daty końcowej'
}
reportCardSave(busy)
</script>
<template>
  <details class="intake-section stay-outings" @toggle="onToggle">
    <summary>
      Spacery i wybieg <small>Wyjścia i wyjątki podczas tego pobytu</small>
    </summary>
    <p v-if="loading" role="status">Wczytywanie historii wyjść…</p>
    <p v-else-if="loadError" role="alert">
      {{ loadError }}
      <button type="button" @click="refresh">Ponów odczyt</button>
    </p>
    <template v-else-if="loaded">
      <h4>Wyjścia podczas pobytu</h4>
      <ul v-if="outings.length">
        <li v-for="row in outings" :key="row.id">
          {{ dayLabel(row.day) }} · {{ outingKindLabel[row.kind] }}
        </li>
      </ul>
      <p v-else>Brak zapisanych wyjść podczas tego pobytu.</p>
      <h4>Wyjątki od częstotliwości wyjść</h4>
      <p>
        Okres kwarantanny program odczytuje z karty. Pozostałe przyczyny można
        wpisać zgodnie z § 6 ust. 1 rozporządzenia MRiRW z 7 lutego 2026 r.
      </p>
      <ul v-if="exceptions.length">
        <li v-for="row in exceptions" :key="row.id">
          <strong>{{ outingReasonLabels[row.reason] }}</strong> · od
          {{ dayLabel(row.start) }} {{ endLabel(row) }}
          <template v-if="!draft && !confirmVoid">
            <button type="button" class="text-button" @click="edit(row)">
              Zmień okres lub przyczynę
            </button>
            <button type="button" class="text-button" @click="askVoid(row.id)">
              Anuluj błędny wpis
            </button>
          </template>
          <div v-if="confirmVoid === row.id">
            <p>Anulować ten wyjątek w ewidencji?</p>
            <button
              type="button"
              :disabled="busy"
              @click="save({ ...row, voided: true })"
            >
              Tak, anuluj wpis
            </button>
            <button type="button" :disabled="busy" @click="confirmVoid = ''">
              Zachowaj wpis
            </button>
          </div>
        </li>
      </ul>
      <button
        v-if="!draft && !confirmVoid"
        type="button"
        data-test="add-outing-exception"
        @click="edit()"
      >
        Dodaj wyjątek
      </button>
      <form v-if="draft" @submit.prevent="submit">
        <fieldset :disabled="busy">
          <legend>
            {{ draft.revision ? 'Zmień wyjątek' : 'Nowy wyjątek' }}
          </legend>
          <div class="fields">
            <label class="wide"
              >Przyczyna wyjątku<select
                required
                name="reason"
                v-model="draft.reason"
              >
                <option disabled value="">Wybierz przyczynę</option>
                <option
                  v-for="(label, reason) in outingReasonLabels"
                  :key="reason"
                  :value="reason"
                >
                  {{ label }}
                </option>
              </select></label
            >
            <label
              >Początek wyjątku<input
                type="date"
                name="start"
                required
                :min="stay.admittedOn"
                :max="lastDay"
                v-model="draft.start"
            /></label>
            <label
              >Koniec wyjątku (jeśli znany)<input
                type="date"
                name="end"
                :min="draft.start"
                v-model="draft.end"
            /></label>
          </div>
          <div class="actions">
            <button type="submit" class="primary">Zapisz wyjątek</button
            ><button type="button" @click="closeEditor">Anuluj edycję</button>
          </div>
        </fieldset>
      </form>
    </template>
    <p v-if="saveError" role="alert">
      {{ saveError }}
      <button type="button" @click="reload">Odczytaj aktualne dane</button>
    </p>
    <p v-if="notice" role="status">{{ notice }}</p>
  </details>
</template>
<style scoped>
.stay-outings li {
  margin-block: 0.4rem;
}
.stay-outings .text-button {
  margin-inline-start: 0.65rem;
}
</style>
