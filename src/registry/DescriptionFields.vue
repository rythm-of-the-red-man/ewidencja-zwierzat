<script setup lang="ts">
import { nextTick, onMounted, ref } from 'vue'
import { today } from './api'
import { sexLabels, type Description } from './description'
import HelpField from './HelpField.vue'
const props = defineProps<{
  firstAdmission?: string
  focusField?: string | null
}>()
const model = defineModel<Description>({ required: true })
type AgeMode = 'unknown' | 'known' | 'estimated'
const emit = defineEmits<{ 'age-mode-change': [mode: AgeMode] }>()
const mode = ref<AgeMode>(
  model.value.bornOn
    ? 'known'
    : model.value.estimatedAge
      ? 'estimated'
      : 'unknown',
)
const root = ref<HTMLElement>()
function changeMode(event: Event) {
  mode.value = (event.target as HTMLSelectElement).value as AgeMode
  emit('age-mode-change', mode.value)
  if (mode.value !== 'known') model.value.bornOn = null
  if (mode.value !== 'estimated') {
    model.value.estimatedAge = null
    model.value.estimatedOn = null
  }
}
onMounted(async () => {
  await nextTick()
  if (!props.focusField || !root.value) return
  const fields = root.value.querySelectorAll<HTMLElement>('[name]')
  Array.from(fields)
    .find((f) => f.getAttribute('name') === props.focusField)
    ?.focus()
})
</script>
<template>
  <div class="fields" ref="root">
    <HelpField label="Wiek zwierzęcia" topic="age" v-slot="{ id, description }">
      <select
        :id="id"
        :aria-describedby="description"
        name="age"
        :value="mode"
        @change="changeMode"
      >
        <option value="unknown">Jeszcze nie ustalono</option>
        <option value="known">Znana data urodzenia</option>
        <option value="estimated">
          Wiek oszacowany przez lekarza lub technika weterynarii
        </option>
      </select>
    </HelpField>
    <HelpField
      v-if="mode === 'known'"
      label="Data urodzenia"
      topic="age"
      v-slot="{ id, description }"
    >
      <input
        :id="id"
        :aria-describedby="description"
        name="bornOn"
        required
        type="date"
        :max="firstAdmission || today()"
        v-model="model.bornOn"
      />
    </HelpField>
    <template v-if="mode === 'estimated'">
      <HelpField
        label="Wiek w chwili oszacowania"
        topic="age"
        v-slot="{ id, description }"
      >
        <input
          :id="id"
          :aria-describedby="description"
          name="estimatedAge"
          required
          placeholder="np. 8–10 tygodni"
          v-model="model.estimatedAge"
        />
      </HelpField>
      <HelpField
        label="Data oszacowania (jeśli znana)"
        topic="estimatedOn"
        v-slot="{ id, description }"
      >
        <input
          :id="id"
          :aria-describedby="description"
          name="estimatedOn"
          type="date"
          :max="today()"
          v-model="model.estimatedOn"
        />
      </HelpField>
    </template>
    <HelpField label="Płeć" topic="sex" v-slot="{ id, description }">
      <select
        :id="id"
        :aria-describedby="description"
        name="sex"
        v-model="model.sex"
      >
        <option :value="null">Jeszcze nie ustalono</option>
        <option v-for="(label, key) in sexLabels" :key="key" :value="key">
          {{ label }}
        </option>
      </select>
    </HelpField>
    <HelpField
      label="Rasa lub typ rasy"
      topic="breed"
      v-slot="{ id, description }"
    >
      <input
        :id="id"
        :aria-describedby="description"
        name="breed"
        v-model="model.breed"
      />
    </HelpField>
    <HelpField label="Umaszczenie" topic="coat" v-slot="{ id, description }">
      <input
        :id="id"
        :aria-describedby="description"
        name="coat"
        v-model="model.coat"
      />
    </HelpField>
    <HelpField
      label="Znaki szczególne"
      topic="marks"
      class="wide"
      v-slot="{ id, description }"
    >
      <input
        :id="id"
        :aria-describedby="description"
        name="marks"
        v-model="model.marks"
        placeholder="np. blizna przy lewym uchu"
      />
      <button
        v-if="!model.marks?.trim()"
        type="button"
        class="field-action"
        data-test="no-marks"
        @click="model.marks = 'Nie stwierdzono'"
      >
        Nie stwierdzono znaków szczególnych
      </button>
    </HelpField>
  </div>
</template>
