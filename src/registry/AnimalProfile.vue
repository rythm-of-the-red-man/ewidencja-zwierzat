<script setup lang="ts">
import { reportCardSave } from './cardEdits'
import { computed, nextTick, ref, watch } from 'vue'
import { registry, errorMessage, type Card, type WorkItem } from './api'
import HelpField from './HelpField.vue'
import AnimalDescription from './AnimalDescription.vue'
import MissingIdentity from './MissingIdentity.vue'
const props = defineProps<{
  card: Card
  focus?: Pick<WorkItem, 'target' | 'field'>
  identityKey: string
  descriptionKey: string
  photoKey: string
}>()
const emit = defineEmits<{ changed: [id: string] }>()
const firstAdmission = computed(
  () => props.card.stays.map((stay) => stay.admittedOn).sort()[0],
)
const busy = ref(false),
  error = ref('')
const photoButton = ref<HTMLButtonElement>()
const photoAction = computed(() =>
  props.card.photoPreview ? 'Zmień zdjęcie' : 'Dodaj zdjęcie',
)
watch(
  () => props.photoKey,
  async () => {
    if (props.focus?.target === 'photo') {
      await nextTick()
      photoButton.value?.focus()
    }
  },
  { immediate: true },
)
async function attach() {
  if (busy.value) return
  busy.value = true
  error.value = ''
  try {
    if ((await registry.attach(props.card.animal.animalId)) === 'saved')
      emit('changed', props.card.animal.animalId)
  } catch (e) {
    error.value = errorMessage(e)
  } finally {
    busy.value = false
  }
}
reportCardSave(busy)
</script>
<template>
  <section class="identity">
    <div>
      <h2>Dane zwierzęcia</h2>
      <dl>
        <dt>Numer czipa</dt>
        <dd>{{ card.animal.chip || 'Brak wpisu' }}</dd>
      </dl>
      <MissingIdentity
        v-if="!card.animal.name || !card.animal.registryNumber"
        :key="identityKey"
        data-card-editor="identity"
        :initially-editing="focus?.target === 'identity'"
        :focus-field="
          focus?.field === 'registryNumber' ? 'registryNumber' : 'name'
        "
        :animal="card.animal"
        @saved="emit('changed', card.animal.animalId)"
      />
    </div>
    <div class="photo">
      <img
        v-if="card.photoPreview"
        :src="card.photoPreview"
        alt="Fotografia zwierzęcia"
      />
      <HelpField
        label="Fotografia zwierzęcia"
        topic="photo"
        :rule-source="card.animal.missingPhoto?.source"
        v-slot="{ id, description }"
      >
        <button
          :id="id"
          :aria-describedby="description"
          :aria-label="photoAction"
          ref="photoButton"
          data-test="attach"
          :disabled="busy"
          @click="attach"
        >
          {{ photoAction }}
        </button>
      </HelpField>
      <small>JPEG lub PNG, do 24 MiB</small>
    </div>
  </section>
  <AnimalDescription
    :key="descriptionKey"
    data-card-editor="description"
    :animal-id="card.animal.animalId"
    :record="card.description"
    :first-admission="firstAdmission"
    :focus-field="focus?.target === 'description' ? focus.field : null"
    @saved="emit('changed', card.animal.animalId)"
  />
  <p v-if="error" role="alert">{{ error }}</p>
</template>
