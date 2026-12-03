<script setup lang="ts">
import { reportCardSave } from './cardEdits'
import { computed, nextTick, onMounted, ref } from 'vue'
import IdentityFields from './IdentityFields.vue'
import { registry, errorMessage, type AnimalRow } from './api'
const props = defineProps<{
  animal: AnimalRow
  initiallyEditing?: boolean
  focusField?: 'name' | 'registryNumber'
}>()
const emit = defineEmits<{ saved: [] }>()
const form = ref<HTMLFormElement>()
const editing = ref(props.initiallyEditing),
  name = ref(''),
  number = ref(''),
  generated = ref(false),
  pending = ref(false),
  busy = ref(false),
  error = ref('')
const hasNewValue = computed(() =>
  Boolean(
    (!props.animal.name && name.value.trim()) ||
      (!props.animal.registryNumber && number.value.trim()),
  ),
)
function focusMissingField() {
  const fallback = !props.animal.name ? 'name' : 'registryNumber'
  const field =
    form.value?.elements.namedItem(props.focusField ?? fallback) ??
    form.value?.elements.namedItem(fallback)
  if (field instanceof HTMLInputElement) field.focus()
}
onMounted(() => {
  if (props.initiallyEditing) focusMissingField()
})
async function startEditing() {
  name.value = ''
  number.value = ''
  generated.value = false
  error.value = ''
  editing.value = true
  await nextTick()
  focusMissingField()
}
async function save() {
  if (busy.value || pending.value || !hasNewValue.value) return
  busy.value = true
  try {
    await registry.fillIdentity(
      props.animal.animalId,
      props.animal.name ? null : name.value.trim() || null,
      props.animal.registryNumber ? null : number.value.trim() || null,
      generated.value,
    )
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
      <legend>Uzupełnij kartę</legend>
      <div class="fields">
        <IdentityFields
          v-model:name="name"
          v-model:number="number"
          v-model:generated="generated"
          v-model:pending="pending"
          :show-name="!animal.name"
          :show-number="!animal.registryNumber"
        />
      </div>
    </fieldset>
    <p v-if="error" role="alert">{{ error }}</p>
    <div class="actions">
      <button class="primary" :disabled="busy || pending || !hasNewValue">
        Zapisz dane
      </button>
      <button
        type="button"
        :disabled="busy || pending"
        @click="editing = false"
      >
        Anuluj
      </button>
    </div>
  </form>
  <button v-else class="field-action" type="button" @click="startEditing">
    {{
      !animal.name && !animal.registryNumber
        ? 'Uzupełnij imię i numer'
        : !animal.name
          ? 'Uzupełnij imię'
          : 'Uzupełnij numer ewidencyjny'
    }}
  </button>
</template>
