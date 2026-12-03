<script setup lang="ts">
import { reportCardSave } from './cardEdits'
import { computed, nextTick, onBeforeUnmount, ref, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { dayLabel, errorMessage, today, type Stay } from './api'
import ChipSubmissionPanel from './ChipSubmissionPanel.vue'
import type { StayDuties } from './careDuties'
import ChipPlan from './ChipPlan.vue'
import {
  careApi,
  type Care,
  type CareInput,
  type CareTarget,
  type ChipStatus,
} from './careApi'

const props = defineProps<{
  stay: Stay
  duty?: StayDuties
  focusSubmission?: boolean
  animalChip: string | null
  currentDay?: string
  focusTarget?: CareTarget
  focusField?: string
  dateEditing?: boolean
}>()
const emit = defineEmits<{ saved: []; editingCare: [active: boolean] }>()
const care = ref<Care>()
const draft = ref<CareInput>()
const editing = ref<CareTarget>()
const form = ref<HTMLFormElement>()
const saving = ref(false)
const loadError = ref('')
const saveError = ref('')
const sourceError = ref('')
const input = computed(() => care.value?.input)
const localDay = computed(() => props.currentDay ?? today())
const lastActualDay = computed(() => {
  const end = props.stay.endedOn
  return end && end < localDay.value ? end : localDay.value
})
const lastObservationDay = computed(() => {
  const end = draft.value?.endedOn
  return end && end < lastActualDay.value ? end : lastActualDay.value
})
function latestPlanDay(field: 'startedOn' | 'endedOn') {
  const exit = props.stay.endedOn
  const saved = input.value?.[field]
  if (exit && saved && saved > exit && draft.value?.[field] === saved)
    return saved
  return exit || undefined
}
const showMinimumPeriod = computed(() => {
  const { startedOn, endedOn } = draft.value ?? {}
  if (!endedOn) return false
  const start = startedOn || props.stay.admittedOn
  const days = (Date.parse(endedOn) - Date.parse(start)) / 86_400_000
  return days < 15
})
const quarantineStatus = computed(() => {
  const data = input.value
  if (data?.endedOn && props.stay.endedOn && data.endedOn > props.stay.endedOn)
    return 'Sprawdź datę zakończenia'
  if (!data?.startedOn) return 'Brak wpisu o rozpoczęciu'
  if (data.startedOn > localDay.value) return 'Zaplanowana'
  if (data.endedOn && data.endedOn <= localDay.value)
    return 'Upłynął zapisany okres'
  if (!data.endedOn && props.stay.endedOn) return 'Brak daty zakończenia'
  return 'W toku'
})
const suggestedChip = computed(() => {
  if (input.value?.admissionChip) return input.value.admissionChip
  if (props.stay.endedOn || props.animalChip === input.value?.markedNumber)
    return null
  return props.animalChip
})
const chipLabels: Record<ChipStatus, string> = {
  compliant: 'Czip zgodny',
  missing: 'Brak czipa',
  noncompliant: 'Czip niezgodny',
}
function needsMarking(status: ChipStatus | null) {
  return status === 'missing' || status === 'noncompliant'
}
const requestedField = ref<string>()
function hasChipPlan(data: CareInput) {
  return Boolean(
    needsMarking(data.chipStatus) ||
      data.bookedOn ||
      data.awaitingVet ||
      data.vetNote ||
      data.vetDueOn ||
      data.markedOn ||
      data.markedNumber,
  )
}
let request = 0
let openTargetOnLoad = true

async function load() {
  const token = ++request
  care.value = undefined
  loadError.value = ''
  try {
    const result = await careApi.get(props.stay.id)
    if (token !== request) return
    care.value = result
    if (openTargetOnLoad && props.focusTarget)
      await edit(props.focusTarget, props.focusField)
    openTargetOnLoad = false
  } catch (error) {
    if (token === request) loadError.value = errorMessage(error)
  }
}
function cancel() {
  editing.value = undefined
  draft.value = undefined
  saveError.value = ''
}
watch(
  [() => props.stay.id, () => props.stay.admittedOn],
  () => {
    cancel()
    saving.value = false
    sourceError.value = ''
    openTargetOnLoad = true
    void load()
  },
  { immediate: true },
)
watch([() => props.focusTarget, () => props.focusField], ([target, field]) => {
  if (target && care.value) void edit(target, field)
})

watch(
  () => !!editing.value,
  (active) => emit('editingCare', active),
  { flush: 'sync' },
)
onBeforeUnmount(() => {
  if (editing.value) emit('editingCare', false)
})

async function edit(target: CareTarget, preferredField?: string) {
  const saved = input.value
  if (!saved || saving.value || props.dateEditing) return
  draft.value = {
    ...saved,
    observations: saved.observations.map((entry) => ({ ...entry })),
  }
  if (target === 'chip' && !saved.chipStatus) draft.value.admissionChip = null
  if (
    target === 'quarantine' &&
    preferredField === 'observations' &&
    !draft.value.observations.length
  ) {
    draft.value.observations.push({ on: '', note: '' })
  }
  requestedField.value = preferredField
  editing.value = target
  saveError.value = ''
  await nextTick()
  let field = 'chipStatus'
  if (target === 'quarantine')
    field = saved.startedOn && !saved.endedOn ? 'endedOn' : 'startedOn'
  else if (saved.chipStatus === 'compliant' && !saved.admissionChip)
    field = 'admissionChip'
  const preferred =
    preferredField === 'observations'
      ? form.value?.querySelector('[name="observationOn"]')
      : preferredField && form.value?.elements.namedItem(preferredField)
  const control =
    preferred instanceof HTMLElement
      ? preferred
      : form.value?.elements.namedItem(field)
  if (control instanceof HTMLElement) control.focus()
}

async function save() {
  const data = draft.value
  if (!data || saving.value || !form.value?.reportValidity()) return
  const next = {
    ...data,
    startedOn: data.startedOn || null,
    endedOn: data.endedOn || null,
  }
  if (editing.value === 'chip') {
    next.admissionChip =
      data.chipStatus === 'compliant' || data.chipStatus === 'noncompliant'
        ? data.admissionChip?.trim() || null
        : null
    next.bookedOn = data.bookedOn || null
    next.vetNote = data.vetNote?.trim() || null
    next.awaitingVet = !next.vetNote && data.awaitingVet
    next.vetDueOn = data.vetDueOn || null
    next.markedOn = data.markedOn || null
    next.markedNumber = data.markedNumber?.trim() || null
  }
  const stayId = props.stay.id
  saving.value = true
  saveError.value = ''
  try {
    await careApi.save(stayId, next, props.stay.admittedOn)
    if (stayId !== props.stay.id) return
    cancel()
    emit('saved')
    await load()
  } catch (error) {
    if (stayId === props.stay.id) saveError.value = errorMessage(error)
  } finally {
    if (stayId === props.stay.id) saving.value = false
  }
}
async function openSource() {
  sourceError.value = ''
  try {
    await invoke('open_shelter_regulation')
  } catch (error) {
    sourceError.value = errorMessage(error)
  }
}
reportCardSave(saving)
</script>

<template>
  <div class="care-panel">
    <p v-if="loadError" role="alert">
      {{ loadError }} <button type="button" @click="load">Ponów odczyt</button>
    </p>
    <p v-else-if="!input" role="status">Wczytywanie danych pobytu…</p>
    <template v-else>
      <div v-if="editing !== 'quarantine'" class="care-block">
        <h5>Kwarantanna</h5>
        <dl>
          <dt>Status kwarantanny</dt>
          <dd data-test="quarantine-status">
            {{ quarantineStatus }}
          </dd>
          <dt>Początek</dt>
          <dd>
            {{ input.startedOn ? dayLabel(input.startedOn) : 'Brak wpisu' }}
          </dd>
          <dt>Zakończenie kwarantanny</dt>
          <dd>
            {{
              input.endedOn
                ? dayLabel(input.endedOn)
                : 'Brak wpisu o zakończeniu'
            }}
          </dd>
          <dt>Obserwacje</dt>
          <dd>
            <ul v-if="input.observations.length" class="observations">
              <li v-for="(entry, index) in input.observations" :key="index">
                <b>{{ dayLabel(entry.on) }}</b> · {{ entry.note }}
              </li>
            </ul>
            <template v-else>Brak wpisów</template>
          </dd>
        </dl>
        <button
          v-if="!editing"
          type="button"
          class="field-action"
          data-test="edit-quarantine"
          :disabled="dateEditing"
          @click="edit('quarantine')"
        >
          Edytuj kwarantannę i obserwacje
        </button>
      </div>

      <div v-if="editing !== 'chip'" class="care-block">
        <h5>Oznakowanie</h5>
        <dl>
          <dt>Sprawdzenie przy przyjęciu</dt>
          <dd>
            {{
              input.chipStatus
                ? chipLabels[input.chipStatus]
                : 'Brak wyniku sprawdzenia'
            }}
          </dd>
          <template v-if="input.chipStatus === 'compliant'">
            <dt>Numer zgodnego czipa</dt>
            <dd>{{ input.admissionChip || 'Numer do uzupełnienia' }}</dd>
          </template>
          <template
            v-if="input.chipStatus === 'noncompliant' && input.admissionChip"
          >
            <dt>Numer niezgodnego czipa przy przyjęciu</dt>
            <dd>{{ input.admissionChip }}</dd>
          </template>
        </dl>
        <ChipPlan
          v-if="care && hasChipPlan(input)"
          :model-value="input"
          :care="care"
          :stay="stay"
          :last-actual-day="lastActualDay"
        />
        <button
          v-if="!editing"
          type="button"
          class="field-action"
          data-test="edit-chip"
          :disabled="dateEditing"
          @click="edit('chip')"
        >
          Edytuj oznakowanie
        </button>
        <button
          v-if="
            !editing &&
            needsMarking(input.chipStatus) &&
            (!input.markedOn || !input.markedNumber)
          "
          type="button"
          class="field-action"
          data-test="record-marking"
          :disabled="dateEditing"
          @click="edit('chip', input.markedOn ? 'markedNumber' : 'markedOn')"
        >
          {{
            input.markedOn || input.markedNumber
              ? 'Uzupełnij wykonanie czipowania'
              : 'Odnotuj wykonanie czipowania'
          }}
        </button>
      </div>

      <ChipSubmissionPanel
        v-if="
          !editing &&
          duty?.markedOn &&
          duty.markedNumber &&
          duty.markedOn === input.markedOn &&
          duty.markedNumber === input.markedNumber
        "
        :key="JSON.stringify([duty.stayId, duty.markedOn, duty.markedNumber])"
        :duty="duty"
        :current-day="localDay"
        :focus="focusSubmission"
        @saved="emit('saved')"
      />
      <form v-if="draft && editing" ref="form" @submit.prevent="save">
        <fieldset :disabled="saving">
          <legend>
            {{
              editing === 'quarantine'
                ? 'Kwarantanna i obserwacje'
                : 'Oznakowanie'
            }}
          </legend>
          <template v-if="editing === 'quarantine'">
            <div class="fields">
              <label
                >Początek kwarantanny
                <input
                  v-model="draft.startedOn"
                  name="startedOn"
                  type="date"
                  :min="stay.admittedOn"
                  :max="latestPlanDay('startedOn')"
                />
              </label>
              <label
                >Zakończenie kwarantanny
                <input
                  v-model="draft.endedOn"
                  name="endedOn"
                  type="date"
                  :min="draft.startedOn || stay.admittedOn"
                  :max="latestPlanDay('endedOn')"
                />
              </label>
            </div>
            <p v-if="showMinimumPeriod" class="notice" role="status">
              Kwarantanna powinna trwać co najmniej 15 dni od dnia przyjęcia.
            </p>
            <h5>Obserwacje podczas kwarantanny</h5>
            <div
              v-for="(entry, index) in draft.observations"
              :key="index"
              class="fields observation"
            >
              <label
                >Data obserwacji
                <input
                  v-model="entry.on"
                  name="observationOn"
                  type="date"
                  required
                  :min="draft.startedOn || stay.admittedOn"
                  :max="lastObservationDay"
                />
              </label>
              <label
                >Treść obserwacji
                <textarea
                  v-model.trim="entry.note"
                  name="observationNote"
                  rows="2"
                  required
                ></textarea>
              </label>
              <button
                v-if="index >= input.observations.length"
                type="button"
                class="text-button"
                @click="draft.observations.splice(index, 1)"
              >
                Usuń nowy wpis
              </button>
            </div>
            <button
              type="button"
              data-test="add-observation"
              @click="draft.observations.push({ on: '', note: '' })"
            >
              Dodaj obserwację
            </button>
          </template>

          <div v-else class="fields">
            <label
              >Wynik sprawdzenia przy przyjęciu
              <select v-model="draft.chipStatus" name="chipStatus">
                <option :value="null">Nie ustalono</option>
                <option
                  v-for="(label, status) in chipLabels"
                  :key="status"
                  :value="status"
                >
                  {{ label }}
                </option>
              </select>
            </label>
            <div
              v-if="
                draft.chipStatus === 'compliant' ||
                draft.chipStatus === 'noncompliant'
              "
            >
              <label
                >{{
                  draft.chipStatus === 'compliant'
                    ? 'Potwierdzony numer zgodnego czipa'
                    : 'Numer niezgodnego czipa przy przyjęciu (jeśli odczytano)'
                }}
                <input
                  v-model.trim="draft.admissionChip"
                  name="admissionChip"
                  :required="draft.chipStatus === 'compliant'"
                />
              </label>
              <button
                v-if="suggestedChip && suggestedChip !== draft.admissionChip"
                type="button"
                data-test="use-known-chip"
                class="text-button"
                @click="draft.admissionChip = suggestedChip"
              >
                Użyj numeru z karty ({{ suggestedChip }})
              </button>
            </div>
            <ChipPlan
              v-if="care && hasChipPlan(draft)"
              :key="requestedField"
              v-model="draft"
              :care="care"
              :stay="stay"
              :last-actual-day="lastActualDay"
              editing
              :focus-field="requestedField"
            />
          </div>
          <p v-if="saveError" role="alert">{{ saveError }}</p>
          <div class="actions">
            <button class="primary" type="submit">
              Zapisz {{ editing === 'chip' ? 'oznakowanie' : 'kwarantannę' }}
            </button>
            <button type="button" data-test="cancel-care" @click="cancel">
              Anuluj
            </button>
          </div>
        </fieldset>
      </form>
      <details class="care-help">
        <summary>Zasady kwarantanny i oznakowania</summary>
        <div class="field-explanation">
          <p>
            Kwarantanna trwa co najmniej 15 dni od przyjęcia. Jeśli trwa dłużej,
            zmień datę zakończenia. Wpisuj obserwacje z okresu kwarantanny (§ 4
            ust. 1 pkt 1 lit. d i § 11 pkt 4).
          </p>
          <p>
            Przy przyjęciu zapisz numer zgodnego czipa. Zwierzę bez zgodnego
            czipa należy oznakować w ciągu 7 dni od zakończenia kwarantanny,
            chyba że lekarz weterynarii zaleci inaczej. Po czipowaniu wpisz datę
            zabiegu i numer czipa (§ 10 ust. 1–2 i § 11 pkt 1 lit. j).
          </p>
          <a
            href="https://eli.gov.pl/api/acts/DU/2026/154/text.pdf#page=5"
            @click.prevent="openSource"
            >Rozporządzenie w Dzienniku Ustaw (PDF)</a
          >
          <p v-if="sourceError" role="alert">{{ sourceError }}</p>
        </div>
      </details>
    </template>
  </div>
</template>

<style scoped>
.care-panel {
  border-top: 1px solid var(--line);
  margin-top: 1rem;
  padding-top: 1rem;
}
h4 {
  font-size: 1.1rem;
  margin: 0 0 0.75rem;
}
h5 {
  font-size: 1rem;
  margin: 0 0 0.5rem;
}
.care-block,
.observation {
  margin-bottom: 1rem;
}
.observations {
  margin: 0;
  padding: 0;
  list-style: none;
}
fieldset h5 {
  margin-top: 1rem;
}
.fields h5 {
  margin-bottom: 0;
}
.care-help summary {
  color: var(--ink);
  cursor: pointer;
}
</style>
