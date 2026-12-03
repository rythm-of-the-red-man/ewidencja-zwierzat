<script setup lang="ts">
import { reportCardSave } from './cardEdits'
import { computed, nextTick, onMounted, ref } from 'vue'
import HandoverFields from './HandoverFields.vue'
import {
  registry,
  senderLabels,
  handoverOf,
  errorMessage,
  type Stay,
} from './api'
const props = defineProps<{ stay: Stay; initiallyEditing?: boolean; initialField?: string | null }>()
const emit = defineEmits<{ saved: [] }>()
function draftFromStay() {
  const data = handoverOf(props.stay)
  return props.stay.retention?.sender
    ? { ...data, senderName: null, senderLocation: null, senderAddress: null, arrivalNote: null }
    : data
}
const draft = ref(draftFromStay())
const form = ref<HTMLFormElement>()
const editing = ref(props.initiallyEditing),
  busy = ref(false),
  error = ref('')
const missingSenderField = computed(() => {
  const s = props.stay
  if (s.retention?.sender) return
  if (!s.senderKind || s.senderKind === 'unknown') return 'senderKind'
  if (!s.senderName?.trim()) return 'senderName'
  if (s.senderKind !== 'person' && !s.senderLocation?.trim())
    return 'senderLocation'
  if (!s.senderAddress?.trim()) return 'senderAddress'
})
const missingOriginField = computed(() => {
  if (!props.stay.originEstablishment) return
  if (!props.stay.originPlace?.trim()) return 'originPlace'
  if (!props.stay.originNumber?.trim()) return 'originNumber'
})
function focusMissingField(field?: string | null) {
  const name = field === 'originPlace' || field === 'originNumber'
    ? field
    : missingSenderField.value ?? missingOriginField.value ?? 'senderKind'
  const control = form.value?.elements.namedItem(name)
  if (control instanceof HTMLElement) control.focus()
}
onMounted(() => {
  if (props.initiallyEditing) focusMissingField(props.initialField)
})
async function edit() {
  draft.value = draftFromStay()
  error.value = ''
  editing.value = true
  await nextTick()
  focusMissingField()
}
async function save() {
  if (busy.value) return
  busy.value = true
  try {
    await registry.saveHandover(props.stay.id, draft.value)
    editing.value = false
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
  <form ref="form" v-if="editing" @submit.prevent="save">
    <fieldset :disabled="busy">
      <legend>Dane przekazania</legend>
      <HandoverFields v-model="draft" :sender-retired="stay.retention?.sender" />
    </fieldset>
    <p v-if="error" role="alert">{{ error }}</p>
    <div class="actions">
      <button class="primary" :disabled="busy">Zapisz dane</button>
      <button type="button" :disabled="busy" @click="editing = false">
        Anuluj
      </button>
    </div>
  </form>
  <div v-else>
    <dl>
      <dt>Kto przekazał zwierzę</dt>
      <dd>
        {{
          stay.senderKind
            ? senderLabels[stay.senderKind]
            : 'Brak informacji o rodzaju przekazującego'
        }}
      </dd>
      <template v-if="!stay.retention?.sender && stay.senderName"
        ><dt>
          {{
            stay.senderKind === 'person'
              ? 'Imię i nazwisko'
              : 'Nazwa przekazującego'
          }}
        </dt>
        <dd>{{ stay.senderName }}</dd></template
      >
      <template v-if="!stay.retention?.sender && stay.senderLocation"
        ><dt>Siedziba</dt>
        <dd>{{ stay.senderLocation }}</dd></template
      >
      <template v-if="!stay.retention?.sender && stay.senderAddress"
        ><dt>Adres przekazującego</dt>
        <dd>{{ stay.senderAddress }}</dd></template
      >
      <template v-if="stay.originEstablishment">
        <dt>Miejsce pochodzenia zwierzęcia z innego zakładu</dt>
        <dd>{{ stay.originPlace || 'Brak danych' }}</dd>
        <dt>Numer rejestracyjny lub numer zatwierdzenia zakładu pochodzenia</dt>
        <dd>{{ stay.originNumber || 'Brak danych' }}</dd>
      </template>
      <template v-if="!stay.retention?.sender && stay.arrivalNote"
        ><dt>Okoliczności przyjęcia</dt>
        <dd>{{ stay.arrivalNote }}</dd></template
      >
    </dl>
    <p v-if="stay.retention?.sender" class="notice">Dane identyfikujące przekazującego i opis okoliczności przyjęcia usunięto.</p>
    <p v-else-if="missingSenderField" class="notice">
      Dane przekazującego do uzupełnienia.
    </p>
    <p v-if="missingOriginField" class="notice">
      Dane zakładu pochodzenia do uzupełnienia.
    </p>
    <button
      type="button"
      data-test="edit-handover"
      class="field-action"
      @click="edit"
    >
      {{
        missingSenderField || missingOriginField ? 'Uzupełnij dane przekazania' : 'Edytuj dane przekazania'
      }}
    </button>
  </div>
</template>
