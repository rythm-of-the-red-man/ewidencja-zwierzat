<script setup lang="ts">
import { computed } from 'vue'
import { dayLabel, isCardWideIssue, workAnimalLabel, type AnimalRow, type WorkItem } from './api'
const props = defineProps<{
  items: WorkItem[]
  animals?: AnimalRow[]
  currentStayId?: string | null
}>()
const emit = defineEmits<{ open: [item: WorkItem, trigger: HTMLButtonElement] }>()
const byId = computed(() => new Map(props.animals?.map((a) => [a.animalId, a])))
function issueKey(item: WorkItem) {
  return JSON.stringify([
    item.animalId,
    item.stayId,
    item.target,
    item.field,
    item.year,
    item.label,
  ])
}
function stayLabel(item: WorkItem) {
  const current =
    props.currentStayId !== undefined
      ? props.currentStayId
      : byId.value.get(item.animalId)?.currentStayId
  if (current === undefined) return 'Pobyt od'
  return current === item.stayId ? 'Bieżący pobyt od' : 'Zakończony pobyt od'
}
function dateLabel(item: WorkItem) {
  const past = item.kind === 'overdue'
  if (item.field === 'bookedOn')
    return past ? 'Minął planowany termin' : 'Planowany termin'
  return past ? 'Po terminie' : 'Termin'
}
</script>
<template>
  <ul class="work-items">
    <li v-for="issue in items" :key="issueKey(issue)" data-test="work-item">
      <div>
        <template v-if="animals">
          <strong>{{
            workAnimalLabel(issue.animalId, byId.get(issue.animalId))
          }}</strong>
          <span> · </span>
        </template>
        <span
          v-if="isCardWideIssue(issue)"
          >Cała karta</span
        >
        <span v-else
          >{{ stayLabel(issue) }} {{ dayLabel(issue.admittedOn) }}</span
        >
        <p>
          <button
            :data-list-key="issueKey(issue)"
            class="text-button"
            @click="emit('open', issue, $event.currentTarget as HTMLButtonElement)"
          >
            {{ issue.label }}
          </button>
        </p>
        <small>{{ issue.source }}</small>
      </div>
      <strong v-if="issue.dueOn" :class="{ overdue: issue.kind === 'overdue' }">
        {{ dateLabel(issue) }} ·
        {{ dayLabel(issue.dueOn) }}
      </strong>
    </li>
  </ul>
</template>
