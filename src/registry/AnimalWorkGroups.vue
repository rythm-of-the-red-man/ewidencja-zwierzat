<script setup lang="ts">
import { computed, useId } from 'vue'
import { workAnimalLabel, type AnimalRow, type WorkItem } from './api'
import WorkList from './WorkList.vue'

const props = defineProps<{ items: WorkItem[]; animals: AnimalRow[] }>()
const expanded = defineModel<Set<string>>('expanded', { required: true })
const emit = defineEmits<{ open: [issue: WorkItem] }>()
const prefix = useId()
const collator = new Intl.Collator('pl', { numeric: true })
const plural = new Intl.PluralRules('pl')

const groups = computed(() => {
  const animals = new Map(
    props.animals.map((animal) => [animal.animalId, animal]),
  )
  const itemsByAnimal = new Map<string, WorkItem[]>()
  for (const item of props.items) {
    const group = itemsByAnimal.get(item.animalId)
    if (group) group.push(item)
    else itemsByAnimal.set(item.animalId, [item])
  }
  return Array.from(itemsByAnimal, ([id, items]) => ({
    id,
    items,
    currentStayId: animals.get(id)?.currentStayId,
    label: workAnimalLabel(id, animals.get(id)),
  })).sort(
    (a, b) =>
      collator.compare(a.label, b.label) || collator.compare(a.id, b.id),
  )
})

function countLabel(count: number) {
  switch (plural.select(count)) {
    case 'one':
      return '1 sprawa'
    case 'few':
      return count + ' sprawy'
    default:
      return count + ' spraw'
  }
}

function toggle(id: string) {
  const next = new Set(expanded.value)
  if (next.has(id)) next.delete(id)
  else next.add(id)
  expanded.value = next
}
</script>

<template>
  <ul class="animal-groups">
    <li v-for="group in groups" :key="group.id" data-test="animal-group">
      <button
        type="button"
        class="group-toggle"
        :data-list-key="'group:' + group.id"
        :data-work-group="group.id"
        :aria-expanded="expanded.has(group.id)"
        :aria-controls="prefix + '-' + group.id"
        @click="toggle(group.id)"
      >
        <span aria-hidden="true">{{ expanded.has(group.id) ? '▾' : '▸' }}</span>
        <strong>{{ group.label }}</strong>
        <span class="count">{{ countLabel(group.items.length) }}</span>
      </button>
      <div
        :id="prefix + '-' + group.id"
        :hidden="!expanded.has(group.id)"
        class="group-items"
      >
        <WorkList
          v-if="expanded.has(group.id)"
          :items="group.items"
          :current-stay-id="group.currentStayId"
          @open="emit('open', $event)"
        />
      </div>
    </li>
  </ul>
</template>

<style scoped>
.animal-groups {
  list-style: none;
  padding: 0;
  margin: 0;
}
.group-toggle {
  display: grid;
  grid-template-columns: auto minmax(0, 1fr) auto;
  align-items: baseline;
  gap: 0.65rem;
  text-align: left;
  border: 0;
  border-top: 1px solid var(--line);
  border-radius: 0;
  width: 100%;
  padding: 14px 20px;
}
.group-toggle strong {
  overflow-wrap: anywhere;
}
.group-toggle:focus-visible {
  outline-offset: -3px;
}
.count {
  font-weight: 400;
  color: var(--muted);
}
.group-items {
  margin-left: 1.4rem;
  border-left: 2px solid var(--line);
}
</style>
