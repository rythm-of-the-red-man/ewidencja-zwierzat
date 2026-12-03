<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref, useId } from 'vue'

defineProps<{ title: string; keepLabel: string; confirmLabel: string }>()
const emit = defineEmits<{ cancel: []; confirm: [] }>()
const id = useId()
const dialog = ref<HTMLDialogElement>()
const keep = ref<HTMLButtonElement>()

onMounted(() => {
  dialog.value?.showModal()
  keep.value?.focus()
})
onBeforeUnmount(() => dialog.value?.close())
</script>

<template>
  <dialog
    ref="dialog"
    :aria-labelledby="id + '-title'"
    :aria-describedby="$slots.default ? id + '-message' : undefined"
    @cancel.prevent="emit('cancel')"
    @keydown.esc.stop.prevent="emit('cancel')"
  >
    <h2 :id="id + '-title'">{{ title }}</h2>
    <div v-if="$slots.default" :id="id + '-message'"><slot /></div>
    <div class="actions">
      <button
        ref="keep"
        class="primary"
        type="button"
        autofocus
        @click="emit('cancel')"
      >
        {{ keepLabel }}
      </button>
      <button type="button" @click="emit('confirm')">
        {{ confirmLabel }}
      </button>
    </div>
  </dialog>
</template>

<style scoped>
dialog {
  width: min(32rem, calc(100% - 2rem));
  max-height: calc(100% - 2rem);
  overflow: auto;
  padding: 1.5rem;
  background: var(--paper);
  color: var(--ink);
  border: 1px solid var(--line);
  border-radius: 10px;
}
dialog::backdrop {
  background: rgb(37 31 33 / 45%);
}
</style>
