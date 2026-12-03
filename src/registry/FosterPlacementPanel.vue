<script setup lang="ts">
import { computed, nextTick, ref, useId } from 'vue'
import {
  createRequestId,
  dayLabel,
  errorMessage,
  today,
  type Stay,
} from './api'
import { reportCardSave } from './cardEdits'
import ConfirmDialog from './ConfirmDialog.vue'
import {
  saveFosterPlacement,
  type FosterChange,
  type FosterPlacement,
} from './foster'
import { useFormLeave } from './useFormLeave'

const props = defineProps<{
  stay: Stay
  placements: FosterPlacement[]
  active: boolean
  currentDay?: string
}>()
const emit = defineEmits<{ saved: [change: FosterChange]; reload: [] }>()
const unreturned = computed(() =>
  props.placements.find((row) => !row.returnedOn),
)
const current = computed(() =>
  props.stay.endedOn ? undefined : unreturned.value,
)
const history = computed(() =>
  props.placements.filter((row) => row.id !== current.value?.id),
)
const latestDay = computed(
  () => props.stay.endedOn || props.currentDay || today(),
)
const retired = computed(() => !!props.stay.retention?.foster)
const historyOpen = ref(false)
const prefix = useId()
const heading = ref<HTMLElement>()
const form = ref<HTMLFormElement>()
type Action = 'add' | 'return' | 'correct'
const action = ref<Action>('add')
const titles = {
  add: 'Powierzenie zwierzęcia do domu tymczasowego',
  return: 'Powrót z domu tymczasowego',
  correct: 'Korekta wpisu o domu tymczasowym',
}
const saveLabels = {
  add: 'Zapisz powierzenie',
  return: 'Zapisz powrót',
  correct: 'Zapisz korektę',
}
const draft = ref<FosterPlacement>()
const original = ref<FosterPlacement>()
const withdrawing = ref(false)
const withdrawButton = ref<HTMLButtonElement>()
let opener = ''
const busy = ref(false)
const notice = ref('')
const error = ref('')
const earlier = computed(() => action.value === 'add' && unreturned.value)
const lastFormDay = computed(() =>
  earlier.value ? earlier.value.startedOn : latestDay.value,
)
const needsReturn = computed(() => action.value === 'return' || !!earlier.value)

async function edit(which: Action, event: MouseEvent, row?: FosterPlacement) {
  if (busy.value || draft.value || (which === 'add' && retired.value)) return
  opener = (event.currentTarget as HTMLElement).id
  action.value = which
  const entry = row
    ? { ...row }
    : {
        id: createRequestId(),
        revision: 0,
        stayId: props.stay.id,
        startedOn: lastFormDay.value,
        returnedOn: null,
        caregiverName: '',
        caregiverSurname: '',
        caregiverAddress: '',
      }
  if (which === 'return') entry.returnedOn = latestDay.value
  draft.value = entry
  original.value = { ...entry }
  error.value = ''
  notice.value = ''
  await nextTick()
  form.value?.querySelector<HTMLInputElement>('input')?.focus()
}
function closeDraft() {
  draft.value = undefined
  original.value = undefined
  error.value = ''
  void nextTick(() => {
    if (props.active)
      (document.getElementById(opener) ?? heading.value)?.focus()
  })
}
const { confirmLeave, requestLeave, keepEditing, discard } = useFormLeave(
  () =>
    !!draft.value &&
    JSON.stringify(draft.value) !== JSON.stringify(original.value),
  () => busy.value,
  closeDraft,
)
function reload(event: MouseEvent) {
  requestLeave(event.currentTarget as HTMLElement, () => {
    closeDraft()
    emit('reload')
  })
}
function keepPlacement() {
  withdrawing.value = false
  void nextTick(() => withdrawButton.value?.focus())
}
async function save(voided = false) {
  const source = voided ? original.value : draft.value
  if (!source || busy.value || !props.active) return
  if (
    voided
      ? !withdrawing.value || action.value !== 'correct'
      : !form.value?.reportValidity()
  )
    return
  withdrawing.value = false
  const row: FosterPlacement = {
    ...source,
    returnedOn: source.returnedOn || null,
    caregiverName: source.caregiverName?.trim() || null,
    caregiverSurname: source.caregiverSurname?.trim() || null,
    caregiverAddress: source.caregiverAddress?.trim() || null,
  }
  if (
    !voided &&
    !retired.value &&
    (!row.caregiverName || !row.caregiverSurname || !row.caregiverAddress)
  ) {
    error.value = 'Wpisz imię, nazwisko i adres domu tymczasowego.'
    return
  }
  busy.value = true
  error.value = ''
  try {
    const revision = await saveFosterPlacement(row, voided)
    if (voided) {
      emit('saved', { withdrawn: row.id })
      notice.value = 'Wycofano błędne powierzenie.'
    } else {
      emit('saved', { saved: { ...row, revision } })
      const messages = {
        return: 'Zapisano powrót do schroniska.',
        add: 'Zapisano powierzenie do domu tymczasowego.',
        correct: 'Zapisano korektę wpisu.',
      }
      notice.value = messages[action.value]
    }
    draft.value = undefined
    original.value = undefined
    await nextTick()
    if (props.active) heading.value?.focus()
  } catch (reason) {
    error.value = errorMessage(reason)
  } finally {
    busy.value = false
  }
}
reportCardSave(busy)
</script>

<template>
  <section
    class="foster"
    data-test="foster"
    :aria-labelledby="prefix + '-title'"
    :data-card-editor="'foster/' + stay.id"
  >
    <h4 :id="prefix + '-title'" ref="heading" tabindex="-1">Dom tymczasowy</h4>
    <template v-if="active">
      <template v-if="current">
        <p>
          <strong
            >W domu tymczasowym od {{ dayLabel(current.startedOn) }}</strong
          >
        </p>
        <dl v-if="!retired">
          <dt>Osoba prowadząca</dt>
          <dd>{{ current.caregiverName }} {{ current.caregiverSurname }}</dd>
          <dt>Adres domu</dt>
          <dd>{{ current.caregiverAddress }}</dd>
        </dl>
        <div v-if="!draft" class="actions">
          <button
            :id="prefix + '-return'"
            type="button"
            data-test="foster-return"
            @click="edit('return', $event, current)"
          >
            Odnotuj powrót
          </button>
          <button
            :id="prefix + '-correct-current'"
            type="button"
            class="text-button"
            data-test="foster-correct"
            @click="edit('correct', $event, current)"
          >
            Popraw powierzenie
          </button>
        </div>
      </template>
      <button
        v-else-if="!draft && !retired"
        :id="prefix + '-add'"
        class="field-action"
        type="button"
        data-test="foster-add"
        @click="edit('add', $event)"
      >
        {{
          stay.endedOn
            ? 'Dodaj powierzenie z tego pobytu'
            : 'Odnotuj powierzenie do domu tymczasowego'
        }}
      </button>
      <p v-if="retired">
        Dane osób prowadzących i adresy domów tymczasowych usunięto.
      </p>
      <button
        v-if="history.length || current"
        class="text-button history-toggle"
        type="button"
        data-test="foster-history"
        :aria-expanded="historyOpen"
        :aria-controls="prefix + '-history'"
        :disabled="!!draft"
        @click="historyOpen = !historyOpen"
      >
        Wcześniejsze powierzenia ({{ history.length }})
      </button>
      <div
        v-if="history.length || current"
        :id="prefix + '-history'"
        :hidden="!historyOpen"
      >
        <template v-if="historyOpen">
          <p v-if="!history.length">Brak wcześniejszych powierzeń.</p>
          <ul v-else>
            <li v-for="entry in history" :key="entry.id">
              <strong>Powierzenie {{ dayLabel(entry.startedOn) }}</strong>
              <span v-if="entry.returnedOn">
                · powrót {{ dayLabel(entry.returnedOn) }}</span
              >
              <span v-else-if="stay.endedOn">
                · pobyt zakończony {{ dayLabel(stay.endedOn) }} bez odnotowanego
                powrotu</span
              >
              <p v-if="!retired">
                {{ entry.caregiverName }} {{ entry.caregiverSurname }} ·
                {{ entry.caregiverAddress }}
              </p>
              <button
                v-if="!draft"
                :id="prefix + '-correct-' + entry.id"
                class="text-button"
                type="button"
                data-test="foster-correct"
                :aria-label="
                  'Popraw powierzenie z ' + dayLabel(entry.startedOn)
                "
                @click="edit('correct', $event, entry)"
              >
                Popraw powierzenie
              </button>
            </li>
          </ul>
          <button
            v-if="current && !draft && !retired"
            :id="prefix + '-earlier'"
            data-test="foster-earlier"
            type="button"
            @click="edit('add', $event)"
          >
            Dodaj wcześniejsze powierzenie
          </button>
        </template>
      </div>
    </template>
    <form v-if="draft" ref="form" autocomplete="off" @submit.prevent="save()">
      <fieldset :disabled="busy">
        <legend>{{ titles[action] }}</legend>
        <p>
          Pobyt od {{ dayLabel(stay.admittedOn)
          }}{{ stay.endedOn ? ' do ' + dayLabel(stay.endedOn) : '' }}
        </p>
        <p v-if="action === 'return'">
          Powierzenie od {{ dayLabel(draft.startedOn) }} ·
          {{ draft.caregiverName }} {{ draft.caregiverSurname }}
        </p>
        <div class="fields">
          <template v-if="action !== 'return'">
            <label
              >Data powierzenia<input
                v-model="draft.startedOn"
                name="startedOn"
                type="date"
                :min="stay.admittedOn"
                :max="lastFormDay"
                required
            /></label>
            <template v-if="!retired">
              <label
                >Imię osoby prowadzącej dom<input
                  v-model="draft.caregiverName"
                  name="caregiverName"
                  required
              /></label>
              <label
                >Nazwisko osoby prowadzącej dom<input
                  v-model="draft.caregiverSurname"
                  name="caregiverSurname"
                  required
              /></label>
              <label class="wide"
                >Adres domu tymczasowego (z miejscowością)<textarea
                  v-model="draft.caregiverAddress"
                  name="caregiverAddress"
                  rows="2"
                  required
                />
              </label>
            </template>
          </template>
          <label
            >Data powrotu do schroniska{{
              needsReturn ? '' : ' (jeśli zwierzę wróciło)'
            }}<input
              v-model="draft.returnedOn"
              name="returnedOn"
              type="date"
              :min="draft.startedOn || stay.admittedOn"
              :max="lastFormDay"
              :required="needsReturn"
          /></label>
        </div>
        <p v-if="error" role="alert">
          {{ error }}
          <button type="button" @click="reload">Odśwież kartę</button>
        </p>
        <div class="actions">
          <button type="submit" class="primary">
            {{ busy ? 'Zapisywanie…' : saveLabels[action] }}
          </button>
          <button
            type="button"
            @click="requestLeave($event.currentTarget as HTMLElement)"
          >
            Anuluj
          </button>
          <button
            v-if="action === 'correct'"
            ref="withdrawButton"
            type="button"
            class="text-button"
            data-test="foster-withdraw"
            @click="withdrawing = true"
          >
            Wycofaj błędne powierzenie
          </button>
        </div>
      </fieldset>
    </form>
    <p v-if="notice" role="status">{{ notice }}</p>
    <ConfirmDialog
      v-if="withdrawing && original"
      title="Wycofać błędne powierzenie?"
      keep-label="Zachowaj wpis"
      confirm-label="Wycofaj powierzenie"
      @cancel="keepPlacement"
      @confirm="save(true)"
    >
      <p>
        Powierzenie z {{ dayLabel(original.startedOn) }} zniknie z historii
        pobytu rozpoczętego {{ dayLabel(stay.admittedOn) }}.
      </p>
    </ConfirmDialog>
    <ConfirmDialog
      v-if="confirmLeave"
      title="Porzucić zmiany we wpisie o domu tymczasowym?"
      keep-label="Wróć do wpisywania"
      confirm-label="Porzuć zmiany"
      @cancel="keepEditing"
      @confirm="discard"
    />
  </section>
</template>

<style scoped>
.foster {
  margin-block: 0.75rem;
  overflow-wrap: anywhere;
}
.foster h4,
.foster p {
  margin-block: 0.35rem;
}
.history-toggle {
  display: block;
}
.foster li + li {
  margin-top: 0.75rem;
}
</style>
