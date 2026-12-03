<script setup lang="ts">
import { reportCardSave } from './cardEdits'
import { computed, nextTick, onBeforeUnmount, ref, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import HelpField from './HelpField.vue'
import { errorMessage, today, type Stay } from './api'

type Detail = 'housing' | 'condition' | 'municipality'
const props = defineProps<{
  stay: Stay
  focusTarget?: Detail
  dateLocked?: boolean
}>()
const emit = defineEmits<{ saved: []; dateEditing: [active: boolean] }>()
const labels = {
  housing: 'Miejsce przy przyjęciu',
  condition: 'Kondycja przy przyjęciu',
  municipality: 'Gmina związana z pobytem',
}
const baseline = computed(() =>
  props.stay.baselineHousing === undefined
    ? props.stay.housing
    : props.stay.baselineHousing,
)
function fieldLabel(field: Detail) {
  return field === 'housing' && props.stay.legacyHousing
    ? 'Miejsce ze starszej ewidencji'
    : labels[field]
}
const editing = ref<Detail | 'admittedOn'>()
const value = ref('')
const error = ref('')
const busy = ref(false)
const control = ref<HTMLInputElement | HTMLTextAreaElement>()

const canSave = computed(
  () => editing.value === 'municipality' || !!value.value.trim(),
)

function actionLabel(field: Detail) {
  if (field === 'condition') return 'Uzupełnij kondycję'
  if (field === 'municipality')
    return props.stay.municipality ? 'Zmień gminę' : 'Uzupełnij gminę'
  if (props.stay.legacyHousing) return 'Popraw miejsce ze starszej ewidencji'
  return baseline.value ? 'Popraw miejsce przy przyjęciu' : 'Uzupełnij miejsce przy przyjęciu'
}

async function edit(field: Detail | 'admittedOn') {
  editing.value = field
  value.value = (field === 'housing' ? baseline.value : props.stay[field]) ?? ''
  error.value = ''
  await nextTick()
  control.value?.focus()
}

watch(
  () => props.focusTarget,
  (field) => {
    if (field) void edit(field)
  },
  { immediate: true },
)

watch(
  () => editing.value === 'admittedOn',
  (active) => emit('dateEditing', active),
  { flush: 'sync' },
)
onBeforeUnmount(() => {
  if (editing.value === 'admittedOn') emit('dateEditing', false)
})

async function save() {
  if (busy.value || !editing.value || !canSave.value) return
  busy.value = true
  error.value = ''
  try {
    await invoke('save_stay_detail', {
      stayId: props.stay.id,
      field: editing.value,
      value: value.value.trim(),
    })
    editing.value = undefined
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
  <button
    v-if="!editing"
    type="button"
    class="field-action"
    data-test="edit-admittedOn"
    :disabled="dateLocked"
    @click="edit('admittedOn')"
  >
    Zmień datę przyjęcia
  </button>
  <dl>
    <template v-for="(_, field) in labels" :key="field">
      <dt>{{ fieldLabel(field) }}</dt>
      <dd>
        {{ (field === 'housing' ? baseline : stay[field]) || 'Brak wpisu' }}
        <button
          v-if="!editing && (field !== 'condition' || !stay.condition)"
          type="button"
          class="field-action"
          :data-test="'edit-' + field"
          @click="edit(field)"
        >
          {{ actionLabel(field) }}
        </button>
      </dd>
    </template>
  </dl>
  <form v-if="editing" :data-card-editor="'details/' + stay.id" @submit.prevent="save">
    <fieldset :disabled="busy">
      <legend>Dane pobytu</legend>
      <HelpField
        :label="
          editing === 'admittedOn' ? 'Data przyjęcia' : fieldLabel(editing)
        "
        :topic="editing"
        v-slot="{ id, description }"
      >
        <input
          v-if="editing !== 'condition'"
          ref="control"
          :id="id"
          :aria-describedby="description"
          :name="editing"
          :type="editing === 'admittedOn' ? 'date' : 'text'"
          :required="editing === 'admittedOn'"
          :max="editing === 'admittedOn' ? stay.endedOn || today() : undefined"
          v-model="value"
          :placeholder="editing === 'housing' ? 'Np. K-12' : undefined"
        />
        <textarea
          v-else
          ref="control"
          :id="id"
          :aria-describedby="description"
          name="condition"
          v-model="value"
          rows="2"
        ></textarea>
      </HelpField>
      <p v-if="editing === 'admittedOn'">
        Korekta przeliczy automatyczne terminy tego pobytu. Ręcznie ustawione
        daty i zapisane czynności zachowają swoje daty.
      </p>
    </fieldset>
    <p v-if="error" role="alert">{{ error }}</p>
    <div class="actions">
      <button class="primary" :disabled="busy || !canSave">Zapisz dane</button>
      <button type="button" :disabled="busy" @click="editing = undefined">
        Anuluj
      </button>
    </div>
  </form>
</template>
