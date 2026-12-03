<script setup lang="ts">
import { reportCardSave } from './cardEdits'
import { computed, nextTick, onMounted, ref, watch } from 'vue'
import { dayLabel, errorMessage, today, type Stay } from './api'
import type { StayDuties } from './careDuties'
import ReproductionPanel from './ReproductionPanel.vue'
import HelpField from './HelpField.vue'
import {
  clinicalLabels,
  saveClinical,
  voidClinicalFollowup,
  type ClinicalEntry,
  type ClinicalInput,
  type ClinicalKind,
} from './clinical'

const props = withDefaults(
  defineProps<{
    stay: Stay
    entries: ClinicalEntry[]
    duty?: StayDuties
    reproductionField?: string | null
    currentDay?: string
    focusEntry?: string | null
  }>(),
  { currentDay: today },
)
const emit = defineEmits<{ saved: []; sex: [] }>()
const history = computed(() =>
  props.entries
    .filter((entry) => entry.stayId === props.stay.id)
    .sort((a, b) => b.on.localeCompare(a.on)),
)
const completed = computed(
  () =>
    new Map(
      history.value
        .filter((entry) => entry.followUpOf && !entry.voided)
        .map((entry) => [entry.followUpOf, entry]),
    ),
)
function hasUnrecordedFollowUp(entry: ClinicalEntry) {
  return !entry.voided && !!entry.dueOn && !completed.value.has(entry.id)
}
function deadlineStatus(entry: ClinicalEntry) {
  const followUp = completed.value.get(entry.id)
  if (followUp) return 'Wykonano ' + dayLabel(followUp.on)
  if (props.stay.endedOn) return 'Pobyt zakończony'
  if (entry.dueOn === props.currentDay) return 'Na dziś'
  return entry.dueOn! < props.currentDay ? 'Po terminie' : 'Zaplanowano'
}

type Draft = Omit<ClinicalInput, 'kind'> & { kind: ClinicalKind | '' }
const draft = ref<Draft>()
const scheduled = ref(false)
const confirmingVoid = ref(false)
const voidButton = ref<HTMLButtonElement>()
const cancelVoidButton = ref<HTMLButtonElement>()
const editedEntry = computed(() =>
  history.value.find((entry) => entry.id === draft.value?.id),
)
const canVoid = computed(() => {
  const row = editedEntry.value
  return (
    !!draft.value?.revision &&
    row?.kind === 'checkup' &&
    !!row.followUpOf &&
    !row.voided &&
    !completed.value.has(row.id)
  )
})
async function showVoidConfirmation(show: boolean) {
  confirmingVoid.value = show
  error.value = ''
  await nextTick()
  if (show) cancelVoidButton.value?.focus()
  else voidButton.value?.focus()
}
const saving = ref(false)
const error = ref('')
const notice = ref('')
const kindSelect = ref<HTMLSelectElement>()
const noteInput = ref<HTMLTextAreaElement>()
const addButton = ref<HTMLButtonElement>()
const parent = computed(() =>
  history.value.find((entry) => entry.id === draft.value?.followUpOf),
)
const firstDay = computed(() => {
  if (draft.value?.external) return undefined
  return parent.value && parent.value.on > props.stay.admittedOn
    ? parent.value.on
    : props.stay.admittedOn
})
const lastDay = computed(() => {
  const boundary = draft.value?.external
    ? props.stay.admittedOn
    : props.stay.endedOn
  return boundary && boundary < props.currentDay ? boundary : props.currentDay
})
const earliestDue = computed(() => {
  if (draft.value?.on.length !== 10) return undefined
  const day = new Date(draft.value.on + 'T00:00:00Z')
  day.setUTCDate(day.getUTCDate() + 1)
  return day.toISOString().slice(0, 10)
})
function changeOrigin(external: boolean) {
  const row = draft.value
  if (!row) return
  row.external = external
  if (row.on > lastDay.value || (firstDay.value && row.on < firstDay.value))
    row.on = ''
}
const noteLabels: Record<ClinicalKind, string> = {
  exam: 'Opis badania lub wynik',
  treatment: 'Przebieg leczenia',
  deworming: 'Opis odrobaczenia (np. podany preparat)',
  externalParasites: 'Opis zabiegu (np. podany preparat)',
  prevention: 'Rodzaj i przebieg zabiegu',
  sterilization: 'Uwagi do zabiegu (opcjonalnie)',
  contraindication: 'Przeciwwskazania stwierdzone przez lekarza weterynarii',
  checkup: 'Wynik kontroli lub opis powtórzonego zabiegu',
}
async function edit(existing?: ClinicalEntry, followUp?: ClinicalEntry) {
  if (existing) {
    const { stayId: _, voided: _voided, ...input } = existing
    draft.value = input
  } else {
    draft.value = {
      id: Array.from(crypto.getRandomValues(new Uint8Array(16)), (byte) =>
        byte.toString(16).padStart(2, '0'),
      ).join(''),
      revision: 0,
      kind: followUp ? 'checkup' : '',
      on: props.stay.endedOn ? '' : props.currentDay,
      note: '',
      external: false,
      dueOn: null,
      followUpOf: followUp?.id ?? null,
    }
  }
  confirmingVoid.value = false
  scheduled.value = !!draft.value.dueOn
  error.value = ''
  notice.value = ''
  await nextTick()
  if (draft.value?.followUpOf) noteInput.value?.focus()
  else kindSelect.value?.focus()
}
async function editProcedure(kind: 'sterilization' | 'contraindication') {
  await edit()
  if (draft.value) draft.value.kind = kind
}
onMounted(() => {
  if (props.reproductionField === 'procedure')
    void editProcedure('sterilization')
})
function close() {
  draft.value = undefined
  error.value = ''
  nextTick(() => addButton.value?.focus())
}
watch(
  () => props.stay.id,
  () => {
    draft.value = undefined
    error.value = ''
    notice.value = ''
    saving.value = false
  },
)
const focusEntry = computed(() =>
  history.value.find((entry) => entry.id === props.focusEntry),
)
watch(
  () => focusEntry.value?.id,
  () => {
    const entry = focusEntry.value
    if (entry && !props.stay.endedOn && hasUnrecordedFollowUp(entry))
      void edit(undefined, entry)
  },
  { immediate: true },
)

async function save() {
  const row = draft.value
  if (!row || saving.value || confirmingVoid.value) return
  error.value = ''
  if (row.followUpOf && !row.revision) {
    const recorded = completed.value.get(row.followUpOf)
    if (recorded && recorded.id !== row.id) {
      error.value =
        'Wykonanie tej kontroli już zapisano. Sprawdź wpis w historii pobytu.'
      return
    }
    if (!parent.value?.dueOn || parent.value.voided) {
      error.value =
        'Termin tej kontroli nie jest już aktywny. Sprawdź historię pobytu.'
      return
    }
  }
  if (!row.kind) {
    error.value = 'Wybierz rodzaj czynności.'
    return
  }
  if (
    !row.on ||
    (firstDay.value && row.on < firstDay.value) ||
    row.on > lastDay.value
  ) {
    error.value = row.external
      ? 'Podaj datę z dokumentacji zewnętrznej przypadającą najpóźniej w dniu przyjęcia.'
      : parent.value
        ? 'Podaj datę wykonania kontroli w trakcie pobytu, od ' +
          dayLabel(firstDay.value!) +
          ' do ' +
          dayLabel(lastDay.value) +
          '.'
        : 'Podaj datę czynności w trakcie pobytu, najpóźniej dzisiaj.'
    return
  }
  if (!row.note.trim() && row.kind !== 'sterilization') {
    error.value =
      row.kind === 'contraindication'
        ? 'Wpisz przeciwwskazania stwierdzone przez lekarza weterynarii.'
        : 'Opisz wykonaną czynność lub jej wynik.'
    return
  }
  if (scheduled.value && (!row.dueOn || row.dueOn <= row.on)) {
    error.value = 'Zalecony termin musi być późniejszy od daty czynności.'
    return
  }
  const input = {
    ...row,
    kind: row.kind,
    note: row.note.trim(),
    dueOn: scheduled.value ? row.dueOn : null,
  }
  await persist(
    (stayId) => saveClinical(stayId, input),
    row.followUpOf ? 'Zapisano wykonanie kontroli.' : 'Zapisano czynność.',
  )
}

async function withdraw() {
  const row = draft.value
  if (!row || saving.value || !confirmingVoid.value) return
  if (!canVoid.value) {
    confirmingVoid.value = false
    error.value = 'Wpis uległ zmianie. Sprawdź aktualną historię kontroli.'
    return
  }
  await persist(
    (stayId) => voidClinicalFollowup(stayId, row.id, row.revision),
    'Wycofano zapis wykonania kontroli.',
  )
}

async function persist(
  operation: (stayId: string) => Promise<void>,
  message: string,
) {
  saving.value = true
  error.value = ''
  const stayId = props.stay.id
  try {
    await operation(stayId)
    if (stayId !== props.stay.id) return
    close()
    notice.value = message
    emit('saved')
  } catch (reason) {
    if (stayId === props.stay.id) error.value = errorMessage(reason)
  } finally {
    if (stayId === props.stay.id) saving.value = false
  }
}
reportCardSave(saving)
</script>

<template>
  <div class="clinical-panel">
    <ReproductionPanel
      v-if="duty && !draft"
      :duty="duty"
      :stay="stay"
      :current-day="currentDay"
      :focus="reproductionField"
      @sex="emit('sex')"
      @saved="emit('saved')"
      @procedure="editProcedure"
    />
    <button
      v-if="!draft"
      type="button"
      ref="addButton"
      data-test="add-clinical"
      @click="edit()"
    >
      Dodaj czynność
    </button>
    <p v-if="notice" role="status">{{ notice }}</p>
    <form v-if="draft" @submit.prevent="save">
      <fieldset class="vaccination-form" :disabled="saving">
        <legend>
          {{
            draft.revision
              ? 'Korekta czynności'
              : parent
                ? 'Wykonanie kontroli lub powtórzenia'
                : 'Nowa czynność'
          }}
        </legend>
        <p v-if="parent" class="notice">
          {{ clinicalLabels[parent.kind] }} · {{ dayLabel(parent.on) }}
          <span v-if="parent.note">· {{ parent.note }}</span>
          <small v-if="parent.dueOn"
            >Zalecony termin · {{ dayLabel(parent.dueOn) }}</small
          >
        </p>
        <template v-if="!confirmingVoid">
          <HelpField
            v-if="!draft.followUpOf"
            label="Rodzaj czynności"
            :topic="
              draft.kind === 'sterilization' ||
              draft.kind === 'contraindication'
                ? 'reproductionProcedure'
                : 'clinicalProcedure'
            "
            v-slot="{ id, description }"
          >
            <select
              :id="id"
              :aria-describedby="description"
              ref="kindSelect"
              v-model="draft.kind"
              name="kind"
              required
            >
              <option disabled value="">Wybierz rodzaj czynności</option>
              <option
                v-for="(label, kind) in clinicalLabels"
                :key="kind"
                :value="kind"
              >
                {{ label }}
              </option>
            </select>
          </HelpField>
          <div v-if="!draft.followUpOf" class="disease-options">
            <label class="check">
              <input
                :checked="draft.external"
                name="external"
                type="checkbox"
                @change="
                  changeOrigin(($event.target as HTMLInputElement).checked)
                "
              />
              Dokumentacja zewnętrzna z dnia przyjęcia lub wcześniejsza
            </label>
          </div>
          <label>
            {{
              draft.kind === 'contraindication'
                ? 'Data stwierdzenia przeciwwskazań'
                : 'Data wykonania czynności'
            }}
            <input
              v-model="draft.on"
              name="on"
              type="date"
              :min="firstDay"
              :max="lastDay"
              required
            />
          </label>
          <label>
            {{ draft.kind ? noteLabels[draft.kind] : 'Opis czynności' }}
            <textarea
              ref="noteInput"
              v-model="draft.note"
              name="note"
              :required="draft.kind !== 'sterilization'"
              rows="3"
            ></textarea>
          </label>
          <div class="disease-options">
            <label class="check">
              <input v-model="scheduled" name="schedule" type="checkbox" />
              Dodaj termin kontroli lub powtórzenia
            </label>
          </div>
          <label v-if="scheduled">
            Termin zalecony przez lekarza weterynarii
            <input
              v-model="draft.dueOn"
              name="dueOn"
              type="date"
              :min="earliestDue"
              required
            />
          </label>
        </template>
        <p v-else class="notice">
          Wycofać zapis wykonania kontroli<span v-if="editedEntry">
            z dnia {{ dayLabel(editedEntry.on) }}</span
          >? Wpis pozostanie w historii. Pierwotny termin znów będzie można
          uzupełnić.
        </p>
        <p v-if="error" role="alert">{{ error }}</p>
        <div v-if="confirmingVoid" class="actions">
          <button
            type="button"
            ref="cancelVoidButton"
            data-test="cancel-void"
            @click="showVoidConfirmation(false)"
          >
            Wróć do korekty
          </button>
          <button type="button" data-test="confirm-void" @click="withdraw">
            Wycofaj zapis wykonania
          </button>
        </div>
        <div v-else class="actions">
          <button type="submit" class="primary">
            {{
              draft.followUpOf && !draft.revision
                ? 'Zapisz wykonanie kontroli'
                : 'Zapisz czynność'
            }}
          </button>
          <button
            v-if="canVoid"
            ref="voidButton"
            type="button"
            class="text-button"
            data-test="void-followup"
            @click="showVoidConfirmation(true)"
          >
            Wycofaj zapis wykonania…
          </button>
          <button type="button" data-test="cancel-clinical" @click="close">
            Anuluj
          </button>
        </div>
      </fieldset>
    </form>
    <ul
      v-if="history.length"
      data-test="clinical-history"
      class="health-history"
      aria-label="Czynności weterynaryjne w tym pobycie"
    >
      <li v-for="item in history" :key="item.id">
        <time :datetime="item.on">{{ dayLabel(item.on) }}</time>
        <div>
          <strong>{{
            item.voided
              ? 'Wykonanie kontroli wycofane'
              : clinicalLabels[item.kind]
          }}</strong>
          <div v-if="item.external">Dokumentacja zewnętrzna</div>
          <div v-if="item.note" class="health-value">{{ item.note }}</div>
          <div v-if="item.dueOn">
            {{
              item.voided
                ? 'Wycofany termin kontroli lub powtórzenia'
                : 'Termin kontroli lub powtórzenia'
            }}
            ·
            <time :datetime="item.dueOn">{{ dayLabel(item.dueOn) }}</time>
            <span v-if="!item.voided"> · {{ deadlineStatus(item) }}</span>
          </div>
          <button
            v-if="hasUnrecordedFollowUp(item) && !draft"
            type="button"
            class="field-action"
            data-test="complete-clinical"
            @click="edit(undefined, item)"
          >
            {{
              stay.endedOn
                ? 'Uzupełnij wykonanie kontroli z dokumentacji pobytu'
                : 'Zapisz wykonanie kontroli'
            }}
          </button>
        </div>
        <button
          v-if="!draft && !item.voided"
          type="button"
          class="text-button"
          data-test="edit-clinical"
          :aria-label="
            'Popraw wpis z ' +
            dayLabel(item.on) +
            ' · ' +
            clinicalLabels[item.kind]
          "
          @click="edit(item)"
        >
          Popraw
        </button>
      </li>
    </ul>
    <p v-else-if="!draft">
      Brak wpisów o czynnościach weterynaryjnych w tym pobycie.
    </p>
  </div>
</template>
