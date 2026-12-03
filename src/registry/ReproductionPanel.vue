<script setup lang="ts">
import { reportCardSave } from './cardEdits'
import { computed, nextTick, onMounted, ref } from 'vue'
import { dayLabel, errorMessage, type Stay } from './api'
import {
  maturityLabels,
  reproductionLabels,
  reproductiveStatusLabels,
  saveAssessment,
  type ReproductionAssessment,
  type StayDuties,
} from './careDuties'
const props = defineProps<{
  duty: StayDuties
  stay: Stay
  currentDay: string
  focus?: string | null
}>()
const emit = defineEmits<{
  saved: []
  sex: []
  procedure: [kind: 'sterilization' | 'contraindication']
}>()
const draft = ref<ReproductionAssessment>()
const maturityField = ref<HTMLSelectElement>()
const sexButton = ref<HTMLButtonElement>()
const busy = ref(false)
const error = ref('')
const lastDay = computed(() =>
  props.stay.endedOn && props.stay.endedOn < props.currentDay
    ? props.stay.endedOn
    : props.currentDay,
)
const reviewKey = ref<string | null>()
function edit() {
  reviewKey.value = props.duty.contraindicationKey
  draft.value = props.duty.assessment
    ? { ...props.duty.assessment }
    : { revision: 0, assessedOn: '', maturity: 'unknown', status: 'unknown' }
  if (
    draft.value.status === 'cleared' &&
    draft.value.reviewedContraindication !== reviewKey.value
  )
    draft.value.status = 'unknown'
  error.value = ''
  nextTick(() => maturityField.value?.focus())
}
async function save() {
  const input = draft.value
  if (!input || busy.value) return
  if (
    !input.assessedOn ||
    input.assessedOn < props.stay.admittedOn ||
    input.assessedOn > lastDay.value
  ) {
    error.value = 'Podaj faktyczną datę oceny w trakcie tego pobytu.'
    return
  }
  busy.value = true
  error.value = ''
  try {
    const { reviewedContraindication: _, ...assessment } = input
    await saveAssessment(
      props.stay.id,
      input.status === 'cleared'
        ? { ...assessment, reviewedContraindication: reviewKey.value }
        : assessment,
    )
    draft.value = undefined
    emit('saved')
  } catch (e) {
    error.value = errorMessage(e)
  } finally {
    busy.value = false
  }
}
onMounted(() => {
  if (props.focus === 'assessment') edit()
  if (props.focus === 'sex') nextTick(() => sexButton.value?.focus())
})
reportCardSave(busy)
</script>
<template>
  <section class="care-block" aria-label="Kastracja i sterylizacja">
    <h5>Kastracja i sterylizacja</h5>
    <p>
      <strong>{{ reproductionLabels[duty.reproductionState] }}</strong
      ><template v-if="duty.evidenceOn">
        · wpis z {{ dayLabel(duty.evidenceOn) }}</template
      >
    </p>
    <p
      v-if="
        duty.reproductionState === 'window' && duty.windowStart && duty.dueOn
      "
    >
      Od zakończenia kwarantanny {{ dayLabel(duty.windowStart) }} do
      {{ dayLabel(duty.dueOn) }} (8 miesięcy od przyjęcia, § 9 ust. 5 pkt 1).
    </p>
    <p
      v-if="
        duty.reproductionState === 'quarantineConflict' &&
        duty.dueOn &&
        duty.windowStart
      "
    >
      Data zakończenia kwarantanny w ewidencji to
      {{ dayLabel(duty.windowStart) }}. Osiem miesięcy od przyjęcia upływa
      {{ dayLabel(duty.dueOn) }}. Sprawdź datę kwarantanny i ustalenia lekarza.
    </p>
    <p v-if="duty.reproductionState === 'beforeRelease'">
      Sprawdź dokumentację zabiegu lub przeciwwskazań wskazanych przez lekarza
      przed wydaniem (§ 9 ust. 5 pkt 2 i § 11 pkt 6).
    </p>
    <p v-if="duty.assessment">
      Ocena z {{ dayLabel(duty.assessment.assessedOn) }} ·
      {{ maturityLabels[duty.assessment.maturity] }} ·
      {{ reproductiveStatusLabels[duty.assessment.status] }}
    </p>
    <div v-if="!draft" class="actions">
      <button type="button" class="field-action" @click="edit">
        {{
          duty.assessment
            ? 'Zaktualizuj ocenę'
            : 'Zapisz ocenę dojrzałości i stanu po zabiegu'
        }}
      </button>
      <button
        v-if="duty.reproductionState === 'sexNeeded'"
        ref="sexButton"
        type="button"
        @click="emit('sex')"
      >
        Uzupełnij płeć w opisie zwierzęcia
      </button>
      <button
        type="button"
        class="text-button"
        @click="emit('procedure', 'sterilization')"
      >
        Odnotuj wykonany zabieg
      </button>
      <button
        type="button"
        class="text-button"
        @click="emit('procedure', 'contraindication')"
      >
        Odnotuj przeciwwskazania lekarza
      </button>
    </div>
    <form v-else data-test="reproduction-form" @submit.prevent="save">
      <fieldset :disabled="busy">
        <legend>Ocena dojrzałości i stanu po zabiegu</legend>
        <label
          >Dojrzałość płciowa
          <select ref="maturityField" v-model="draft.maturity" name="maturity">
            <option
              v-for="(label, value) in maturityLabels"
              :key="value"
              :value="value"
            >
              {{ label }}
            </option>
          </select></label
        >
        <label
          >Ustalenia dotyczące niewykonanego zabiegu
          <select v-model="draft.status" name="reproductiveStatus">
            <option
              v-for="(label, value) in reproductiveStatusLabels"
              :key="value"
              :value="value"
              :disabled="value === 'cleared' && !reviewKey"
            >
              {{ label }}
            </option>
          </select></label
        >
        <p>
          Wykonany zabieg, także potwierdzony wcześniejszą dokumentacją, lub
          informację lekarza o przeciwwskazaniach zapisz jako czynność
          weterynaryjną z datą.
        </p>
        <label
          >Data oceny
          <input
            v-model="draft.assessedOn"
            type="date"
            name="assessedOn"
            :min="stay.admittedOn"
            :max="lastDay"
            required
        /></label>
        <p v-if="error" role="alert">{{ error }}</p>
        <div class="actions">
          <button type="submit" class="primary">Zapisz ocenę</button
          ><button type="button" @click="draft = undefined">Anuluj</button>
        </div>
      </fieldset>
    </form>
  </section>
</template>
