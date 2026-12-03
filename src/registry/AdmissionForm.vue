<script setup lang="ts">
import { computed, nextTick, provide, reactive, ref, useId } from 'vue'
import AdmissionLookup from './AdmissionLookup.vue'
import ConfirmDialog from './ConfirmDialog.vue'
import HelpField from './HelpField.vue'
import { helpSpecies } from './fieldHelp'
import HandoverFields from './HandoverFields.vue'
import DescriptionFields from './DescriptionFields.vue'
import { emptyDescription } from './description'
import IdentityFields from './IdentityFields.vue'
import { useFormLeave } from './useFormLeave'
import {
  registry,
  createRequestId,
  emptyHandover,
  today,
  errorMessage,
  type AnimalRow,
  type Species,
} from './api'
const props = defineProps<{ animal?: AnimalRow }>()
const speciesId = useId()
const emit = defineEmits<{
  saved: [id: string]
  cancel: []
  busy: [saving: boolean]
  'open-existing': [id: string]
  'dismiss-preview': []
  'selected-animal': [animal: AnimalRow]
}>()
const animal = ref(props.animal)
const requestId = createRequestId().replaceAll('-', '')
const form = reactive({
  species: '' as Species | '',
  speciesName: '',
  registryNumber: '',
  name: '',
  chip: '',
  admittedOn: today(),
  condition: '',
  housing: '',
  municipality: '',
})
const species = computed(() => animal.value?.species ?? form.species)
provide(helpSpecies, species)
const handover = ref(emptyHandover())
const description = ref(emptyDescription())
const ageMode = ref('unknown')
const generateNumber = ref(false),
  pendingNumber = ref(false)
const error = ref(''),
  busy = ref(false)
const lookupQuery = ref<string>()
const lookup = ref<InstanceType<typeof AdmissionLookup>>()
const firstGroup = ref<HTMLLegendElement>()
const lookupTrigger = ref<HTMLElement>()
const duplicateSearches = ref<{ label: string; query: string }[]>([])
const draft = computed(() =>
  JSON.stringify(
    [
      animal.value?.animalId,
      form,
      handover.value,
      description.value,
      ageMode.value,
      generateNumber.value,
    ],
    (_key, value) => (value === null ? '' : value),
  ),
)
const initialDraft = draft.value

const { confirmLeave, requestLeave, keepEditing, discard } = useFormLeave(
  () => draft.value !== initialDraft,
  () => busy.value,
  () => emit('cancel'),
  () => emit('dismiss-preview'),
)
function openLookup(event: Event, term?: string) {
  lookupTrigger.value = event.currentTarget as HTMLElement
  lookupQuery.value = term ?? (form.chip.trim() || form.registryNumber.trim() || form.name.trim())
}
async function closeLookup() {
  emit('dismiss-preview')
  lookupQuery.value = undefined
  await nextTick()
  lookupTrigger.value?.focus()
}
async function selectAnimal(row: AnimalRow) {
  emit('dismiss-preview')
  animal.value = row
  lookupQuery.value = undefined
  error.value = ''
  duplicateSearches.value = []
  emit('selected-animal', row)
  await nextTick()
  firstGroup.value?.focus()
}
defineExpose({ requestLeave, focusAfterCard: () => lookup.value?.focusAfterCard() })
async function submit() {
  if (busy.value || pendingNumber.value || confirmLeave.value || lookupQuery.value !== undefined)
    return
  error.value = ''
  duplicateSearches.value = []
  if (!animal.value && !form.species) {
    error.value = 'Wybierz gatunek.'
    return
  }
  if (!animal.value && form.species === 'other' && !form.speciesName.trim()) {
    error.value = 'Wpisz nazwę gatunku.'
    return
  }
  if (!form.admittedOn) {
    error.value = 'Podaj datę przyjęcia.'
    return
  }
  busy.value = true
  emit('busy', true)
  try {
    const receipt = await registry.admit({
      ...form,
      ...handover.value,
      description: animal.value ? null : description.value,
      generateNumber: !animal.value && generateNumber.value,
      requestId,
      animalId: animal.value?.animalId ?? null,
      name: animal.value ? null : form.name,
      registryNumber: animal.value ? null : form.registryNumber,
      chip: animal.value ? null : form.chip,
      species: animal.value ? null : form.species || null,
      speciesName:
        !animal.value && form.species === 'other'
          ? form.speciesName.trim()
          : null,
    })
    emit('saved', receipt.animalId)
  } catch (e) {
    error.value = errorMessage(e)
    if (!animal.value && error.value.includes('już w kartotece')) {
      duplicateSearches.value = [
        { label: 'czip', query: form.chip.trim() },
        {
          label: 'numer ewidencyjny',
          query: generateNumber.value ? '' : form.registryNumber.trim(),
        },
      ].filter((item) => item.query)
    }
  } finally {
    busy.value = false
    emit('busy', false)
  }
}
</script>
<template>
  <AdmissionLookup
    v-if="lookupQuery !== undefined"
    ref="lookup"
    :initial-query="lookupQuery"
    @back="closeLookup"
    @select="selectAnimal"
    @open-existing="emit('open-existing', $event)"
    @dismiss-preview="emit('dismiss-preview')"
  />
  <form v-show="lookupQuery === undefined" class="admission-form" @submit.prevent="submit">
    <fieldset :disabled="busy" class="intake-required">
      <legend ref="firstGroup" tabindex="-1">
        {{ animal ? 'Kolejny pobyt' : 'Dane potrzebne do zapisu' }}
      </legend>
      <p v-if="animal">
        {{ animal.name || 'Zwierzę bez imienia' }} · {{ animal.speciesLabel }} ·
        {{ animal.registryNumber || 'Karta ' + animal.animalId.slice(0, 8) }}
        <template v-if="animal.chip"> · Czip {{ animal.chip }}</template>
      </p>
      <div class="fields">
        <template v-if="!animal">
          <div>
            <label class="field-heading" :for="speciesId">Gatunek</label>
            <select
              :id="speciesId"
              v-model="form.species"
              name="species"
              required
            >
              <option disabled value="">Wybierz gatunek</option>
              <option value="dog">Pies</option>
              <option value="cat">Kot</option>
              <option value="other">Inny gatunek</option>
            </select>
          </div>
          <HelpField
            label="Nazwa gatunku"
            topic="speciesName"
            v-if="form.species === 'other'"
            v-slot="{ id, description }"
          >
            <input
              :id="id"
              :aria-describedby="description"
              v-model="form.speciesName"
              name="speciesName"
              required
              placeholder="np. królik"
            />
          </HelpField>
        </template>
        <HelpField
          label="Data przyjęcia"
          topic="admittedOn"
          hint="Wpisz dzień, w którym zwierzę trafiło do schroniska."
          disclosure="Jak ustalić datę przyjęcia?"
          v-slot="{ id, description }"
        >
          <input
            :id="id"
            :aria-describedby="description"
            v-model="form.admittedOn"
            type="date"
            name="admittedOn"
            :max="today()"
            required
          />
        </HelpField>
      </div>
      <p class="form-note" v-if="species === 'dog' || species === 'cat'">
        Od dnia przyjęcia program wyznaczy 15 dni kwarantanny. Obie daty możesz
        zmienić w karcie pobytu.
      </p>
    </fieldset>
    <p class="optional-note">
      Pozostałe dane możesz wpisać teraz lub uzupełnić później w karcie.
    </p>
    <details v-if="!animal" class="intake-section" open>
      <summary>Imię, numer ewidencyjny i czip</summary>
      <fieldset
        :disabled="busy"
        class="fields"
        aria-label="Identyfikacja zwierzęcia"
      >
        <IdentityFields
          v-model:name="form.name"
          v-model:number="form.registryNumber"
          v-model:generated="generateNumber"
          v-model:pending="pendingNumber"
        />
        <HelpField
          label="Numer czipa"
          topic="chip"
          v-slot="{ id, description }"
        >
          <input
            :id="id"
            :aria-describedby="description"
            v-model="form.chip"
            name="chip"
          />
        </HelpField>
        <div class="wide">
          <button type="button" :disabled="pendingNumber" @click="openLookup($event)">
            Sprawdź w kartotece
          </button>
        </div>
      </fieldset>
    </details>
    <details v-if="!animal" class="intake-section">
      <summary>Wiek i cechy rozpoznawcze</summary>
      <fieldset :disabled="busy" aria-label="Wiek i cechy rozpoznawcze">
        <DescriptionFields
          v-model="description"
          :first-admission="form.admittedOn"
          @age-mode-change="ageMode = $event"
        />
      </fieldset>
    </details>
    <details class="intake-section">
      <summary>Miejsce i kondycja przy przyjęciu</summary>
      <fieldset
        :disabled="busy"
        class="fields"
        aria-label="Miejsce i kondycja przy przyjęciu"
      >
        <HelpField
          label="Identyfikator pomieszczenia, kojca lub klatki"
          topic="housing"
          v-slot="{ id, description }"
        >
          <input
            :id="id"
            :aria-describedby="description"
            placeholder="Np. K-12"
            v-model="form.housing"
            name="housing"
          />
        </HelpField>
        <HelpField
          label="Kondycja przy przyjęciu"
          topic="condition"
          class="wide"
          v-slot="{ id, description }"
        >
          <textarea
            :id="id"
            :aria-describedby="description"
            v-model="form.condition"
            name="condition"
            rows="2"
          ></textarea>
        </HelpField>
      </fieldset>
    </details>
    <details class="intake-section">
      <summary>Przekazujący, miejsce pochodzenia i gmina</summary>
      <fieldset
        :disabled="busy"
        aria-label="Przekazujący, miejsce pochodzenia i gmina"
      >
        <HandoverFields v-model="handover" />
        <div class="fields municipality">
          <HelpField
            label="Gmina związana z pobytem"
            topic="municipality"
            v-slot="{ id, description }"
          >
            <input
              :id="id"
              :aria-describedby="description"
              v-model="form.municipality"
              name="municipality"
            />
          </HelpField>
        </div>
      </fieldset>
    </details>
    <div v-if="error" role="alert">
      {{ error }}
      <div v-if="duplicateSearches.length" class="actions">
        <button
          v-for="item in duplicateSearches" :key="item.label" type="button"
          @click="openLookup($event, item.query)"
        >Sprawdź w kartotece · {{ item.label }} {{ item.query }}</button>
      </div>
    </div>
    <div class="actions">
      <button class="primary" :disabled="busy || pendingNumber">
        {{ busy ? 'Zapisywanie…' : 'Zapisz przyjęcie' }}</button
      ><button type="button" :disabled="busy" @click="requestLeave($event.currentTarget as HTMLElement)">
        Anuluj
      </button>
    </div>
  </form>
  <ConfirmDialog
    v-if="confirmLeave"
    title="Opuścić formularz przyjęcia?"
    keep-label="Wróć do wpisywania"
    confirm-label="Opuść bez zapisu"
    @cancel="keepEditing"
    @confirm="discard"
  >Wpisane dane przyjęcia zostaną utracone.</ConfirmDialog>
</template>
