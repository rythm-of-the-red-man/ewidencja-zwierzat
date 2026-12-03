<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, ref, watch } from 'vue'
import ConfirmDialog from './ConfirmDialog.vue'
import { createRequestId, dayLabel, errorMessage, fosterLocationLabel } from './api'
import { outingReasonLabels } from './outingExceptions'
import {
  listOutingDogs,
  outingDogName,
  outingKindLabel,
  saveOutingGroup,
  type OutingDog,
  type OutingKind,
} from './outings'

const props = defineProps<{ currentDay: string; active: boolean }>()
const emit = defineEmits<{ busy: [boolean] }>()
const day = ref(props.currentDay)
const dateField = ref<HTMLInputElement>()
const proposedDay = ref<string | null>(null)
const manualDay = ref(false)
const kind = ref<OutingKind>('walk')
const search = ref('')
const dogs = ref<OutingDog[]>([])
const selected = ref<string[]>([])
const loading = ref(false)
const saving = ref(false)
const loadError = ref('')
const saveError = ref('')
const notice = ref('')
const unavailableDogs = ref<string[]>([])
const hasDraft = computed(() => selected.value.length > 0 || search.value !== '' ||
  kind.value !== 'walk' || day.value !== props.currentDay || unavailableDogs.value.length > 0)
function isValidDay(value: string) {
  return !!value && value <= props.currentDay
}
const validDay = computed(() => isValidDay(day.value))
const enteredDay = computed(() => proposedDay.value ?? day.value)
const chosen = computed(() =>
  dogs.value.filter((dog) => selected.value.includes(dog.stayId)),
)
const chosenAnimals = computed(
  () => new Set(chosen.value.map((dog) => dog.animalId)),
)
const shown = computed(() => {
  const query = search.value.trim().toLocaleLowerCase('pl')
  return dogs.value.filter((dog) => {
    const place = dog.inFosterCare ? fosterLocationLabel : dog.housing
    return [outingDogName(dog), dog.registryNumber, place].some((value) =>
      value?.toLocaleLowerCase('pl').includes(query),
    )
  })
})
const sameDates = computed(() => {
  const seen = new Set<string>()
  const repeated = new Set<string>()
  for (const dog of dogs.value) {
    const key = stayDatesKey(dog)
    if (seen.has(key)) repeated.add(key)
    seen.add(key)
  }
  return repeated
})
function stayDatesKey(dog: OutingDog) {
  return [dog.animalId, dog.admittedOn, dog.endedOn].join('/')
}
const canSave = computed(
  () =>
    props.active &&
    validDay.value &&
    proposedDay.value === null &&
    !loading.value &&
    !saving.value &&
    !loadError.value &&
    chosen.value.length > 0,
)

function requestDay(event: Event) {
  const value = (event.target as HTMLInputElement).value
  if (value !== day.value && selected.value.length) {
    proposedDay.value = value
    return
  }
  proposedDay.value = null
  manualDay.value = true
  day.value = value
}

async function finishDayChange(confirm: boolean) {
  if (confirm && proposedDay.value !== null && isValidDay(proposedDay.value)) {
    manualDay.value = true
    day.value = proposedDay.value
  }
  proposedDay.value = null
  await nextTick()
  dateField.value?.focus()
}

let generation = 0
let mounted = true
let previousRequest: { key: string; id: string } | undefined
onBeforeUnmount(() => {
  mounted = false
  generation++
})

async function loadDogs() {
  const request = ++generation
  loadError.value = ''
  loading.value = props.active && validDay.value
  if (!loading.value) return
  try {
    const rows = await listOutingDogs(day.value)
    if (request !== generation) return
    const eligible = new Set(rows.map((dog) => dog.stayId))
    const removed = chosen.value.filter((dog) => !eligible.has(dog.stayId))
    if (removed.length) {
      unavailableDogs.value = removed.map((dog) =>
        [outingDogName(dog), dog.registryNumber].filter(Boolean).join(' · '))
    }
    selected.value = selected.value.filter((id) => eligible.has(id))
    dogs.value = rows
  } catch (reason) {
    if (request === generation) loadError.value = errorMessage(reason)
  } finally {
    if (request === generation) loading.value = false
  }
}

watch(
  () => props.currentDay,
  (next, previous) => {
    if (
      day.value === previous &&
      !manualDay.value &&
      !saving.value &&
      !selected.value.length &&
      !search.value &&
      kind.value === 'walk'
    )
      day.value = next
  },
)

watch(
  day,
  () => {
    selected.value = []
    previousRequest = undefined
    search.value = ''
    saveError.value = ''
    notice.value = ''
    unavailableDogs.value = []
  },
  { flush: 'sync' },
)
watch([day, validDay, () => props.active], loadDogs, { immediate: true })

function clearDraft() {
  selected.value = []
  search.value = ''
  kind.value = 'walk'
  manualDay.value = false
  proposedDay.value = null
  previousRequest = undefined
  unavailableDogs.value = []
  saveError.value = ''
  notice.value = ''
  day.value = props.currentDay
}

async function save() {
  if (!canSave.value) return
  const on = day.value
  const stayIds = chosen.value.map((dog) => dog.stayId).sort()
  const key = JSON.stringify([on, kind.value, stayIds])
  if (previousRequest?.key !== key)
    previousRequest = { key, id: createRequestId() }
  saving.value = true
  emit('busy', true)
  saveError.value = ''
  notice.value = ''
  try {
    await saveOutingGroup(previousRequest.id, on, kind.value, stayIds)
    if (!mounted || on !== day.value) return
    const savedKind = kind.value
    clearDraft()
    notice.value =
      'Zapisano ' +
      (savedKind === 'walk' ? 'spacer' : 'wyjście na wybieg') +
      ' z dnia ' +
      dayLabel(on) +
      ' dla wybranych psów (' +
      stayIds.length +
      ').'
    if (day.value === on) void loadDogs()
  } catch (reason) {
    if (mounted && on === day.value) saveError.value = errorMessage(reason)
  } finally {
    saving.value = false
    if (mounted) emit('busy', false)
  }
}
</script>

<template>
  <form data-test="group-form" @submit.prevent="save">
    <fieldset :disabled="saving">
      <legend>Zarejestruj wyjście</legend>
      <div class="fields">
        <label
          >Data wyjścia
          <input
            ref="dateField"
            :value="enteredDay"
            type="date"
            name="outingDay"
            :max="currentDay"
            required
            @change="requestDay"
          />
        </label>
        <label
          >Rodzaj wyjścia
          <select v-model="kind" name="outingKind">
            <option
              v-for="(label, value) in outingKindLabel"
              :key="value"
              :value="value"
            >
              {{ label }}
            </option>
          </select>
        </label>
        <label class="wide"
          >Szukaj psa po imieniu, numerze ewidencyjnym lub miejscu pobytu
          <input v-model="search" type="search" name="dogSearch" />
        </label>
      </div>
      <p v-if="!isValidDay(enteredDay)" role="alert">
        Podaj datę wyjścia przypadającą najpóźniej dziś.
      </p>
      <p v-else-if="loading" role="status">
        Wczytywanie psów dla wybranej daty…
      </p>
      <div v-else-if="loadError">
        <p role="alert">{{ loadError }}</p>
        <button type="button" @click="loadDogs">Ponów wczytywanie psów</button>
      </div>
      <p v-else-if="!dogs.length">
        Brak pobytów psów w ewidencji na ten dzień.
      </p>
      <template v-else>
        <h2 class="dogs-heading">Które psy wyszły?</h2>
        <p class="form-note">
          Liczba wyjść obejmuje tydzień od poniedziałku do niedzieli, w którym
          przypada wybrana data.
        </p>
        <details class="field-explanation">
          <summary>Jak odczytać liczbę wyjść i oznaczenia przy psie?</summary>
          <p>
            Co do zasady każdy pies powinien wychodzić na spacer lub na wybieg
            co najmniej dwa razy w tygodniu. Oznaczenia przy psie pokazują
            kwarantannę lub inny odnotowany wyjątek w wybranym dniu. Wyjście,
            które się odbyło, można zapisać również przy takim oznaczeniu.
          </p>
          <p>
            § 6 ust. 1 rozporządzenia MRiRW z 7 lutego 2026 r. (Dz.U. poz. 154).
          </p>
        </details>
        <ul v-if="shown.length" class="dog-choices" aria-label="Psy do wyboru">
          <li v-for="dog in shown" :key="dog.stayId">
            <label>
              <input
                v-model="selected"
                type="checkbox"
                :value="dog.stayId"
                :disabled="
                  chosenAnimals.has(dog.animalId) &&
                  !selected.includes(dog.stayId)
                "
              />
              <span>
                <strong>{{ outingDogName(dog) }}</strong> ·
                {{ dog.registryNumber || 'Brak numeru ewidencyjnego' }}
                <small
                  >Pobyt od {{ dayLabel(dog.admittedOn) }}
                  {{ dog.endedOn ? 'do ' + dayLabel(dog.endedOn) : 'do dziś' }}
                  <template v-if="sameDates.has(stayDatesKey(dog))">
                    · ID pobytu {{ dog.stayId }}</template
                  >
                  <template v-if="dog.inFosterCare"> · {{ fosterLocationLabel }}</template>
                  <template v-else-if="dog.housing">
                    ·
                    {{
                      day < currentDay ? 'Miejsce z karty pobytu' : 'Miejsce'
                    }}
                    {{ dog.housing }}
                  </template>
                </small>
                <small
                  >Wyjścia w tygodniu · {{ dog.weeklyCount }}
                  <template v-if="dog.inQuarantine"> · Kwarantanna</template>
                  <template
                    v-for="reason in dog.exceptionReasons"
                    :key="reason"
                  >
                    · {{ outingReasonLabels[reason] }}</template
                  >
                </small>
                <small
                  v-if="
                    chosenAnimals.has(dog.animalId) &&
                    !selected.includes(dog.stayId)
                  "
                  >Wybrano inny pobyt tego psa.</small
                >
              </span>
            </label>
          </li>
        </ul>
        <p v-else role="status">Brak psów pasujących do wyszukiwania.</p>
        <p v-if="chosen.length" data-test="selected-dogs">
          <strong>Wybrane psy ({{ chosen.length }})</strong> ·
          {{
            chosen
              .map((dog) =>
                [outingDogName(dog), dog.registryNumber]
                  .filter(Boolean)
                  .join(' · '),
              )
              .join(', ')
          }}
        </p>
        <p v-if="chosen.some((dog) => !dog.registryNumber)" class="form-note">
          Wśród wybranych psów są psy bez numeru ewidencyjnego. Numer można
          uzupełnić w karcie psa.
        </p>
      </template>
      <p v-if="unavailableDogs.length" data-test="unavailable-dogs" role="status">
        Usunięto z wyboru psy bez pobytu w dniu {{ dayLabel(day) }}:
        {{ unavailableDogs.join(', ') }}. Sprawdź wybór przed zapisem.
      </p>
      <p v-if="saveError" role="alert">{{ saveError }}</p>
      <p v-if="notice" role="status" class="save-notice">{{ notice }}</p>
      <div class="actions">
        <button
          class="primary"
          data-test="save-group"
          type="submit"
          :disabled="!canSave"
        >
          {{ saving ? 'Zapisywanie…' : 'Zapisz wyjście' }}
        </button>
        <button v-if="hasDraft" type="button" data-test="clear-draft" @click="clearDraft">
          Wyczyść szkic
        </button>
      </div>
    </fieldset>
  </form>
  <ConfirmDialog
    v-if="active && proposedDay !== null && isValidDay(proposedDay)"
    :title="'Zmienić datę wyjścia na ' + dayLabel(proposedDay) + '?'"
    keep-label="Zachowaj datę i wybór"
    confirm-label="Zmień datę i wyczyść wybór"
    @cancel="finishDayChange(false)"
    @confirm="finishDayChange(true)"
  >
    Zmiana daty wyczyści wybór {{ selected.length }} {{ selected.length === 1 ? 'psa' : 'psów' }}
    i wyszukiwanie.
  </ConfirmDialog>
</template>

<style scoped>
.dogs-heading {
  margin: 22px 0 0;
  font-size: 1.15rem;
}
.form-note {
  margin: 6px 0 12px;
}
.dog-choices {
  list-style: none;
  margin: 0;
  padding: 0;
  max-height: 28rem;
  overflow: auto;
}
.dog-choices li {
  border-top: 1px solid var(--line);
}
.dog-choices label {
  display: flex;
  align-items: flex-start;
  gap: 12px;
  padding: 10px 6px;
  cursor: pointer;
}
.dog-choices label:has(input:checked) {
  background: var(--selected);
}
.dog-choices input {
  width: 1.15rem;
  height: 1.15rem;
  margin: 1px 0 0;
  accent-color: var(--burgundy);
  flex: none;
}
.dog-choices span {
  overflow-wrap: anywhere;
}
.dog-choices small {
  display: block;
  font-weight: normal;
  margin-top: 3px;
}
</style>
