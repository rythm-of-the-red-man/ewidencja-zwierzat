<script setup lang="ts">
import { reportCardSave } from './cardEdits'
import { ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import DescriptionFields from './DescriptionFields.vue'
import { dayLabel, errorMessage } from './api'
import {
  emptyDescription,
  sexLabels,
  type DescriptionRecord,
} from './description'
const props = defineProps<{
  animalId: string
  record?: DescriptionRecord | null
  firstAdmission?: string
  focusField?: string | null
}>()
const emit = defineEmits<{ saved: [] }>()
const editing = ref(false)
const draft = ref(emptyDescription())
const version = ref(0)
const busy = ref(false),
  error = ref(''),
  notice = ref('')
function edit() {
  if (props.record) {
    const { revision, ...description } = props.record
    draft.value = { ...description }
    version.value = revision
  } else {
    draft.value = emptyDescription()
    version.value = 0
  }
  editing.value = true
  error.value = ''
  notice.value = ''
}
if (props.focusField) edit()
async function save() {
  if (busy.value) return
  busy.value = true
  error.value = ''
  try {
    await invoke('save_description', {
      animalId: props.animalId,
      expectedRevision: version.value,
      input: { ...draft.value },
    })
    editing.value = false
    notice.value = 'Zapisano opis zwierzęcia.'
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
  <details class="intake-section animal-description" :open="!!focusField">
    <summary>Wiek i cechy rozpoznawcze</summary>
    <div class="description-body">
      <form v-if="editing" data-test="description-form" @submit.prevent="save">
        <fieldset :disabled="busy" aria-label="Wiek i cechy rozpoznawcze">
          <DescriptionFields
            v-model="draft"
            :first-admission="firstAdmission"
            :focus-field="focusField || 'age'"
          />
          <p v-if="error" role="alert">{{ error }}</p>
          <div class="actions">
            <button type="submit" class="primary">Zapisz opis</button>
            <button type="button" @click="editing = false">Anuluj</button>
          </div>
        </fieldset>
      </form>
      <template v-else>
        <dl
          v-if="
            record &&
            (record.bornOn ||
              record.estimatedAge ||
              record.sex ||
              record.breed ||
              record.coat ||
              record.marks)
          "
        >
          <dt>{{ record.bornOn ? 'Data urodzenia' : 'Wiek oszacowany' }}</dt>
          <dd>
            {{
              record.bornOn
                ? dayLabel(record.bornOn)
                : record.estimatedAge || 'Brak wpisu'
            }}<span v-if="record.estimatedOn">
              (ocena z {{ dayLabel(record.estimatedOn) }})</span
            >
          </dd>
          <dt>Płeć</dt>
          <dd>{{ record.sex ? sexLabels[record.sex] : 'Brak wpisu' }}</dd>
          <dt>Rasa lub typ rasy</dt>
          <dd>{{ record.breed || 'Brak wpisu' }}</dd>
          <dt>Umaszczenie</dt>
          <dd>{{ record.coat || 'Brak wpisu' }}</dd>
          <dt>Znaki szczególne</dt>
          <dd>{{ record.marks || 'Brak wpisu' }}</dd>
        </dl>
        <p v-else>Brak opisu w karcie zwierzęcia.</p>
        <p v-if="notice" role="status">{{ notice }}</p>
        <button type="button" class="field-action" @click="edit">
          {{ record ? 'Edytuj opis' : 'Uzupełnij opis' }}
        </button>
      </template>
    </div>
  </details>
</template>
