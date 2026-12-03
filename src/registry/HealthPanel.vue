<script setup lang="ts">
import { reportCardSave } from './cardEdits'
import { computed, nextTick, ref, watch } from 'vue'
import { dayLabel, errorMessage, today, type Species, type Stay } from './api'
import { saveHealth, type HealthKind, type HealthEntry } from './healthApi'
import HelpField from './HelpField.vue'

const props = withDefaults(
  defineProps<{
    stay: Stay
    entries: HealthEntry[]
    species: Species
    currentDay?: string
    focusKind?: HealthKind
    focusYear?: number
  }>(),
  { currentDay: today },
)
const emit = defineEmits<{ saved: [] }>()
const lastDay = computed(() => props.stay.endedOn || props.currentDay)
const years = computed(() => {
  const end = Number(lastDay.value.slice(0, 4))
  const start = Number(props.stay.admittedOn.slice(0, 4))
  return Array.from({ length: Math.max(0, end - start + 1) }, (_, i) => end - i)
})
const selected = ref(props.focusYear ?? years.value[0])
const annual = computed(() =>
  props.entries.filter((e) => Number(e.on.slice(0, 4)) === selected.value),
)
const history = computed(() =>
  annual.value.filter((e) => e.stayId === props.stay.id),
)
const weights = computed(
  () => annual.value.filter((e) => e.kind === 'weight').length,
)
const evaluations = computed(() => annual.value.length - weights.value)
const showTarget = computed(
  () =>
    props.species !== 'other' &&
    selected.value >= 2026 &&
    props.currentDay >= '2026-03-18' &&
    lastDay.value >= '2026-03-18',
)
const numberFormat = new Intl.NumberFormat('pl-PL', {
  maximumFractionDigits: 3,
  useGrouping: false,
})
const editing = ref<HealthKind>()
const entry = ref<HealthEntry>()
const requestId = ref('')
const on = ref('')
const value = ref('')
const error = ref('')
const notice = ref('')
const busy = ref(false)
const control = ref<HTMLInputElement | HTMLTextAreaElement>()
const minDay = computed(() =>
  props.focusYear === selected.value && !entry.value
    ? [props.stay.admittedOn, selected.value + '-01-01'].sort()[1]
    : props.stay.admittedOn,
)
const maxDay = computed(() =>
  props.focusYear === selected.value && !entry.value
    ? [lastDay.value, selected.value + '-12-31'].sort()[0]
    : lastDay.value,
)

async function edit(kind: HealthKind, existing?: HealthEntry) {
  editing.value = kind
  entry.value = existing
  requestId.value =
    existing?.id ??
    Array.from(crypto.getRandomValues(new Uint8Array(16)), (byte) =>
      byte.toString(16).padStart(2, '0'),
    ).join('')
  on.value =
    existing?.on ??
    (!props.stay.endedOn &&
    selected.value === Number(props.currentDay.slice(0, 4))
      ? props.currentDay
      : '')
  value.value = existing
    ? existing.grams != null
      ? numberFormat.format(existing.grams / 1000)
      : (existing.note ?? '')
    : ''
  error.value = ''
  notice.value = ''
  await nextTick()
  control.value?.focus()
}
watch(years, (available, previous) => {
  if (
    !available.includes(selected.value) ||
    (!editing.value && selected.value === previous[0])
  ) {
    selected.value = available[0]
  }
})
watch(
  () => props.focusKind,
  (kind) => {
    if (kind) void edit(kind)
  },
  { immediate: true },
)

async function save() {
  const kind = editing.value
  if (!kind || busy.value) return
  error.value = ''
  if (!on.value || on.value < minDay.value || on.value > maxDay.value) {
    error.value = 'Wybierz datę czynności w wybranym okresie pobytu.'
    return
  }
  let grams: number | null = null
  const raw = value.value.trim()
  if (kind === 'weight') {
    grams = Math.round(Number(raw.replace(',', '.')) * 1000)
    if (!/^\d+([.,]\d{1,3})?$/.test(raw) || grams < 1 || grams > 2147483647) {
      error.value =
        'Podaj dodatnią masę w kilogramach, maksymalnie trzy miejsca po przecinku.'
      return
    }
  } else if (!raw) {
    error.value = 'Opisz kondycję i stan zdrowia zwierzęcia.'
    return
  }
  busy.value = true
  try {
    await saveHealth(props.stay.id, {
      id: requestId.value,
      revision: entry.value?.revision ?? 0,
      kind,
      on: on.value,
      grams,
      note: kind === 'assessment' ? raw : null,
    })
    selected.value = Number(on.value.slice(0, 4))
    editing.value = undefined
    notice.value =
      kind === 'weight' ? 'Zapisano ważenie.' : 'Zapisano ocenę kondycji.'
    emit('saved')
  } catch (e) {
    error.value = errorMessage(e)
  } finally {
    busy.value = false
  }
}
reportCardSave(busy)
</script>
<template>
  <section class="health-panel">
    <label v-if="years.length > 1" class="health-year"
      >Rok
      <select v-model="selected" :disabled="!!editing">
        <option v-for="year in years" :key="year" :value="year">
          {{ year }}
        </option>
      </select>
    </label>
    <p v-if="showTarget" data-test="health-summary" class="health-counts">
      W całej karcie w {{ selected }} r. · Ważenia {{ weights }}/2 · Oceny
      kondycji {{ evaluations }}/2
    </p>
    <ul
      v-if="history.length"
      data-test="health-history"
      class="health-history"
      aria-label="Ważenia i oceny kondycji w tym pobycie"
    >
      <li v-for="item in history" :key="item.id">
        <time :datetime="item.on">{{ dayLabel(item.on) }}</time>
        <div>
          <strong>{{
            item.kind === 'weight' ? 'Ważenie' : 'Ocena kondycji'
          }}</strong>
          <div class="health-value">
            {{
              item.grams != null
                ? numberFormat.format(item.grams / 1000) + ' kg'
                : item.note
            }}
          </div>
        </div>
        <button
          v-if="!editing"
          type="button"
          class="text-button"
          data-test="edit-health"
          :aria-label="
            'Popraw ' +
            (item.kind === 'weight' ? 'ważenie' : 'ocenę kondycji') +
            ' z ' +
            dayLabel(item.on)
          "
          @click="edit(item.kind, item)"
        >
          Popraw
        </button>
      </li>
    </ul>
    <p v-else>Brak ważeń i ocen kondycji w tym pobycie w {{ selected }} r.</p>
    <div v-if="!editing" class="actions">
      <button type="button" @click="edit('weight')">Dodaj ważenie</button>
      <button type="button" @click="edit('assessment')">
        Dodaj ocenę kondycji
      </button>
    </div>
    <form v-else @submit.prevent="save">
      <fieldset :disabled="busy">
        <legend>
          {{ editing === 'weight' ? 'Ważenie' : 'Ocena kondycji' }}
        </legend>
        <p v-if="stay.endedOn">
          Wpisz datę i wynik z dokumentacji tego pobytu.
        </p>
        <div class="fields">
          <label
            >Data {{ editing === 'weight' ? 'ważenia' : 'oceny' }}
            <input
              name="healthDay"
              type="date"
              v-model="on"
              :min="minDay"
              :max="maxDay"
              required
            />
          </label>
          <HelpField
            v-if="editing === 'weight'"
            topic="weight"
            label="Masa ciała (kg)"
            v-slot="{ id, description }"
          >
            <input
              :id="id"
              :aria-describedby="description"
              name="weight"
              ref="control"
              inputmode="decimal"
              v-model="value"
              placeholder="np. 4,25"
              required
            />
          </HelpField>
          <HelpField
            v-else
            label="Kondycja i stan zdrowia"
            topic="assessment"
            v-slot="{ id, description }"
          >
            <textarea
              :id="id"
              :aria-describedby="description"
              ref="control"
              name="assessment"
              v-model="value"
              rows="3"
              required
            ></textarea>
          </HelpField>
        </div>
        <p v-if="error" role="alert">{{ error }}</p>
        <div class="actions">
          <button class="primary">
            {{
              editing === 'weight' ? 'Zapisz ważenie' : 'Zapisz ocenę kondycji'
            }}
          </button>
          <button type="button" @click="editing = undefined">Anuluj</button>
        </div>
      </fieldset>
    </form>
    <p v-if="notice" role="status">{{ notice }}</p>
  </section>
</template>
