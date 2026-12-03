<script setup lang="ts">
import { ref, useId } from 'vue'
import OutingGroupForm from './OutingGroupForm.vue'
import OutingsReport from './OutingsReport.vue'

withDefaults(defineProps<{ currentDay: string; active?: boolean }>(), { active: true })
const emit = defineEmits<{ busy: [boolean] }>()
const mode = ref<'group' | 'report'>('group')
const busy = ref(false)
const prefix = useId()

function setBusy(value: boolean) {
  busy.value = value
  emit('busy', value)
}
</script>

<template>
  <nav class="outing-views" aria-label="Widoki spacerów i wybiegu">
    <button
      type="button"
      :class="{ selected: mode === 'group' }"
      :aria-pressed="mode === 'group'"
      :aria-controls="prefix + '-group'"
      :disabled="busy"
      @click="mode = 'group'"
    >
      Zarejestruj wyjście
    </button>
    <button
      type="button"
      data-test="show-report"
      :class="{ selected: mode === 'report' }"
      :aria-pressed="mode === 'report'"
      :aria-controls="prefix + '-report'"
      :disabled="busy"
      @click="mode = 'report'"
    >
      Historia wyjść
    </button>
  </nav>
  <div :id="prefix + '-group'" v-show="mode === 'group'">
    <OutingGroupForm
      :current-day="currentDay"
      :active="active && mode === 'group'"
      @busy="setBusy"
    />
  </div>
  <div :id="prefix + '-report'" v-show="mode === 'report'">
    <OutingsReport
      :current-day="currentDay"
      :active="active && mode === 'report'"
      @busy="setBusy"
    />
  </div>
</template>
<style scoped>
.outing-views {
  display: flex;
  flex-wrap: wrap;
  gap: .25rem .75rem;
  margin-bottom: 1rem;
  border-bottom: 1px solid var(--line);
}
.outing-views button {
  padding: .5rem .25rem;
  border: 0;
  border-bottom: 3px solid transparent;
  border-radius: 0;
  background: transparent;
}
.outing-views .selected {
  color: var(--burgundy);
  border-bottom-color: currentColor;
  font-weight: 700;
}
</style>
