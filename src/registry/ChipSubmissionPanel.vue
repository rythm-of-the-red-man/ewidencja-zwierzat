<script setup lang="ts">
import { reportCardSave } from './cardEdits'
import { nextTick, onMounted, ref } from 'vue'
import { dayLabel, errorMessage } from './api'
import {
  saveChipSubmission,
  withdrawChipSubmission,
  type ChipSubmission,
  type StayDuties,
} from './careDuties'

const props = defineProps<{
  duty: StayDuties
  currentDay: string
  focus?: boolean
}>()
const emit = defineEmits<{ saved: [] }>()
const draft = ref<ChipSubmission>()
const mode = ref<'edit' | 'withdraw'>()
const nameField = ref<HTMLInputElement>()
const error = ref('')
const busy = ref(false)
const source = ref<StayDuties>()
function edit() {
  source.value = props.duty
  draft.value = props.duty.chipSubmission
    ? { ...props.duty.chipSubmission }
    : {
        revision: props.duty.submissionRevision,
        databaseName: '',
        submittedOn: '',
      }
  mode.value = 'edit'
  error.value = ''
  nextTick(() => nameField.value?.focus())
}
function confirmWithdrawal() {
  source.value = props.duty
  error.value = ''
  mode.value = 'withdraw'
}
async function submit() {
  const saved = source.value
  if (busy.value || !saved) return
  const d = draft.value
  if (
    mode.value === 'edit' &&
    (!d?.databaseName.trim() ||
      !d.submittedOn ||
      d.submittedOn > props.currentDay ||
      d.submittedOn < saved.markedOn!)
  ) {
    error.value =
      'Podaj nazwę bazy i faktyczną datę udostępnienia, od dnia wszczepienia czipa do dziś.'
    return
  }
  busy.value = true
  error.value = ''
  try {
    if (mode.value === 'withdraw') await withdrawChipSubmission(saved)
    else if (d)
      await saveChipSubmission(saved, {
        ...d,
        databaseName: d.databaseName.trim(),
      })
    mode.value = undefined
    emit('saved')
  } catch (e) {
    error.value = errorMessage(e)
  } finally {
    busy.value = false
  }
}
onMounted(() => {
  if (props.focus) edit()
})
reportCardSave(busy)
</script>
<template>
  <section class="care-block" aria-label="Udostępnienie danych czipa">
    <h5>Udostępnienie danych czipa w zewnętrznej bazie</h5>
    <p>
      Czip {{ duty.markedNumber }} · wszczepiony {{ dayLabel(duty.markedOn!) }}
    </p>
    <p v-if="duty.chipSubmission">
      Potwierdzone udostępnienie · {{ duty.chipSubmission.databaseName }} ·
      {{ dayLabel(duty.chipSubmission.submittedOn) }}
    </p>
    <p v-else>
      Brak potwierdzenia. Udostępnij numer transpondera oraz nazwę, siedzibę i
      adres schroniska w co najmniej jednej bazie zwierząt towarzyszących. Po
      udostępnieniu zapisz tutaj jego datę i nazwę bazy (§ 12 ust. 3).
    </p>
    <template v-if="!mode">
      <button type="button" class="field-action" @click="edit">
        {{
          duty.chipSubmission
            ? 'Popraw potwierdzenie'
            : 'Odnotuj wykonane udostępnienie'
        }}
      </button>
      <button
        v-if="duty.chipSubmission"
        type="button"
        class="text-button"
        @click="confirmWithdrawal"
      >
        Wycofaj błędne potwierdzenie…
      </button>
    </template>
    <form v-else data-test="chip-submission-form" @submit.prevent="submit">
      <fieldset :disabled="busy">
        <legend>
          {{
            mode === 'withdraw'
              ? 'Wycofanie potwierdzenia'
              : 'Potwierdzenie wykonanego udostępnienia'
          }}
        </legend>
        <p v-if="mode === 'withdraw'">
          Wycofać ten wpis w ewidencji? Sprawa wróci na listę braków. Dane w
          zewnętrznej bazie zmienia się bezpośrednio u jej operatora.
        </p>
        <template v-else-if="draft">
          <label
            >Nazwa zewnętrznej bazy
            <input
              ref="nameField"
              v-model="draft.databaseName"
              name="databaseName"
              required
          /></label>
          <label
            >Faktyczna data udostępnienia danych
            <input
              v-model="draft.submittedOn"
              name="submittedOn"
              type="date"
              :min="duty.markedOn!"
              :max="currentDay"
              required
          /></label>
        </template>
        <p v-if="error" role="alert">{{ error }}</p>
        <div class="actions">
          <button type="submit" class="primary">
            {{
              mode === 'withdraw'
                ? 'Wycofaj potwierdzenie w ewidencji'
                : 'Zapisz potwierdzenie w ewidencji'
            }}
          </button>
          <button type="button" @click="mode = undefined">Anuluj</button>
        </div>
      </fieldset>
    </form>
  </section>
</template>
