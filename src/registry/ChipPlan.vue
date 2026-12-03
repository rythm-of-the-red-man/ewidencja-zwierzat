<script setup lang="ts">
import { computed } from 'vue'
import { dayLabel, type Stay } from './api'
import type { Care, CareInput } from './careApi'

const props = defineProps<{
  care: Care
  stay: Stay
  lastActualDay: string
  editing?: boolean
  focusField?: string
}>()
const model = defineModel<CareInput>({ required: true })
const hasAdvice = computed(() => Boolean(model.value.vetNote?.trim()))
const effectiveDue = computed(() =>
  hasAdvice.value ? model.value.vetDueOn : props.care.standardDueOn,
)
const plannedDay = computed(
  () => model.value.bookedOn || effectiveDue.value || '',
)
function changePlannedDay(event: Event) {
  const field = event.target as HTMLInputElement
  if (field.validity.badInput) return
  model.value.bookedOn =
    field.value && field.value !== effectiveDue.value ? field.value : null
  field.value = plannedDay.value
}
const planLabel = computed(() => {
  if (props.care.plannedOn) return dayLabel(props.care.plannedOn)
  return hasAdvice.value
    ? 'Według zalecenia lekarza, bez ustalonej daty'
    : '7 dni po zakończeniu kwarantanny'
})
const deadlineLabel = computed(() => {
  if (hasAdvice.value) {
    return model.value.vetDueOn
      ? dayLabel(model.value.vetDueOn) + ' · według zalecenia lekarza'
      : 'Lekarz zalecił inne postępowanie, bez daty czipowania.'
  }
  if (props.care.standardDueOn && model.value.endedOn)
    return (
      dayLabel(props.care.standardDueOn) +
      ' · 7 dni od zakończenia kwarantanny (' +
      dayLabel(model.value.endedOn) +
      '), chyba że lekarz weterynarii zaleci inaczej.'
    )
  return 'Uzupełnij datę zakończenia kwarantanny, aby wyliczyć termin czipowania.'
})
const hasResult = computed(() =>
  Boolean(model.value.markedOn || model.value.markedNumber),
)
const resultLabel = computed(() => {
  const { markedOn, markedNumber } = model.value
  if (markedOn)
    return (
      dayLabel(markedOn) +
      ' · ' +
      (markedNumber || 'numer czipa do uzupełnienia')
    )
  if (markedNumber) return markedNumber + ' · data czipowania do uzupełnienia'
  return 'Brak wpisu o wykonaniu'
})
const lateBooking = computed(
  () =>
    !hasResult.value &&
    model.value.bookedOn &&
    effectiveDue.value &&
    model.value.bookedOn > effectiveDue.value,
)
function useStandardDeadline() {
  model.value.vetNote = null
  model.value.vetDueOn = null
  model.value.awaitingVet = false
}
</script>

<template>
  <div class="wide chip-plan">
    <div v-if="editing" class="plan-field">
      <label>
        Planowany termin czipowania
        <input
          type="date"
          name="bookedOn"
          :value="plannedDay"
          :min="stay.admittedOn"
          @change="changePlannedDay"
        />
      </label>
      <button
        v-if="model.bookedOn"
        type="button"
        class="text-button"
        data-test="restore-auto-plan"
        @click="model.bookedOn = null"
      >
        Przywróć termin automatyczny
      </button>
    </div>
    <dl>
      <template v-if="!editing">
        <dt>Planowany termin czipowania</dt>
        <dd data-test="planned-day">
          <strong :data-test="model.bookedOn ? 'booked-day' : undefined">{{
            planLabel
          }}</strong>
          <small>{{
            model.bookedOn ? 'Termin ustawiony ręcznie' : 'Termin automatyczny'
          }}</small>
        </dd>
      </template>
      <dt>
        {{
          hasAdvice
            ? 'Termin zalecony przez lekarza'
            : 'Najpóźniejszy termin (§ 10 ust. 2)'
        }}
      </dt>
      <dd data-test="marking-due">{{ deadlineLabel }}</dd>
    </dl>
    <p
      v-if="lateBooking && effectiveDue"
      class="notice"
      data-test="late-booking"
      role="status"
    >
      Wybrana data przypada po obowiązującym terminie czipowania ({{
        dayLabel(effectiveDue)
      }}).
    </p>
    <p
      v-if="model.awaitingVet && !hasAdvice && !hasResult"
      data-test="consultation-status"
    >
      Oczekuje na konsultację z lekarzem. Do czasu innego zalecenia obowiązuje
      zwykły termin.
    </p>
    <details
      v-if="editing"
      class="consultation"
      :open="
        !!(
          care.input.vetNote ||
          care.input.vetDueOn ||
          model.awaitingVet ||
          focusField === 'vetNote' ||
          focusField === 'vetDueOn'
        )
      "
    >
      <summary>Odmienne zalecenie lekarza weterynarii</summary>
      <div class="fields">
        <label
          >Jakie inne postępowanie zalecił lekarz?
          <textarea
            v-model.trim="model.vetNote"
            name="vetNote"
            rows="2"
            :required="!!model.vetDueOn"
          ></textarea>
        </label>
        <label
          >Termin wskazany przez lekarza (jeśli podał datę)
          <input
            v-model="model.vetDueOn"
            name="vetDueOn"
            type="date"
            :min="stay.admittedOn"
          />
        </label>
      </div>
      <button
        type="button"
        class="text-button"
        v-if="model.awaitingVet || hasAdvice || model.vetDueOn"
        data-test="keep-standard-deadline"
        @click="useStandardDeadline"
      >
        {{
          hasAdvice || model.vetDueOn
            ? 'Usuń odmienne zalecenie i wróć do zwykłego terminu'
            : 'Lekarz potwierdził zwykły termin'
        }}
      </button>
    </details>
    <dl v-else-if="model.vetNote">
      <dt>Zalecenie lekarza</dt>
      <dd>{{ model.vetNote }}</dd>
    </dl>
    <h5>Wykonanie czipowania</h5>
    <p data-test="marking-result">{{ resultLabel }}</p>
    <div v-if="editing" class="fields">
      <label
        >Faktyczna data czipowania
        <input
          v-model="model.markedOn"
          name="markedOn"
          type="date"
          :min="stay.admittedOn"
          :max="lastActualDay"
        />
      </label>
      <label
        >Numer wszczepionego czipa
        <input v-model.trim="model.markedNumber" name="markedNumber" />
      </label>
    </div>
  </div>
</template>

<style scoped>
.chip-plan dl,
.chip-plan h5,
.consultation,
.plan-field {
  margin-top: 0.85rem;
}
.chip-plan h5,
.chip-plan p {
  margin-bottom: 0.45rem;
}
.chip-plan small {
  display: block;
}
.chip-plan p {
  margin-top: 0.35rem;
}
.plan-field label {
  max-width: 20rem;
}
.consultation > button {
  display: block;
}
</style>
