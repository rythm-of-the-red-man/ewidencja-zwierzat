<script setup lang="ts">
import { computed, reactive, useId, watch } from 'vue'
import { dayLabel, type Stay } from './api'
import { exitLabels, type ExitRecord } from './exitApi'

const props = defineProps<{
  title: string
  stays: Stay[]
  exits?: ExitRecord[]
  selectedStay: string
  active: boolean
  saving?: boolean
}>()
const emit = defineEmits<{ select: [id: string] }>()
const panelPrefix = useId()
const visitedStays = reactive(new Set<string>())
watch(
  () => [props.active, props.selectedStay],
  () => {
    if (props.active && props.selectedStay) visitedStays.add(props.selectedStay)
  },
  { immediate: true },
)
const exitsByStay = computed(
  () => new Map(props.exits?.map((e) => [e.stayId, e])),
)
function stayName(stay: Stay) {
  if (!stay.endedOn) return 'Bieżący pobyt'
  const exit = exitsByStay.value.get(stay.id)
  return exit ? exitLabels[exit.reason] : 'Zakończony pobyt'
}
</script>
<template>
  <section class="stays-section">
    <div class="stay-heading">
      <h2>{{ title }}</h2>
    </div>
    <div class="visit-layout" :class="{ 'has-history': stays.length > 1 }">
      <nav
        v-if="stays.length > 1"
        class="visit-index"
        aria-label="Wybór pobytu"
      >
        <div v-for="s in stays" :key="s.id" class="visit-options">
          <button
            class="visit-choice"
            type="button"
            :data-stay-choice="s.id"
            :disabled="saving"
            :aria-pressed="selectedStay === s.id"
            :aria-controls="panelPrefix + s.id"
            @click="emit('select', s.id)"
          >
            <strong>{{ stayName(s) }}</strong>
            <span>
              {{ dayLabel(s.admittedOn) }}{{ s.endedOn ? ' – ' + dayLabel(s.endedOn) : ' – obecnie' }}
            </span>
            <span v-if="s.municipality">{{ s.municipality }}</span>
          </button>
          <slot name="stay-action" :stay="s" />
        </div>
      </nav>
      <div class="visit-panels">
        <div
          v-for="s in stays"
          :key="s.id"
          :id="panelPrefix + s.id"
          :hidden="selectedStay !== s.id"
          class="stay"
        >
          <template v-if="visitedStays.has(s.id)">
            <h3>
              {{ s.endedOn ? 'Zakończony pobyt' : 'Bieżący pobyt' }} ·
              {{ dayLabel(s.admittedOn)
              }}{{ s.endedOn ? ' – ' + dayLabel(s.endedOn) : '' }}
            </h3>
            <slot v-if="stays.length === 1" name="stay-action" :stay="s" />
            <slot :stay="s" />
          </template>
        </div>
      </div>
    </div>
  </section>
</template>
<style scoped>
.visit-options {
  display: grid;
}
.stays-section :deep(.discharge-shortcut) {
  display: inline-flex;
  align-items: center;
  width: fit-content;
  min-height: 2.75rem;
  padding: .5rem 0;
  color: var(--burgundy);
}
</style>
