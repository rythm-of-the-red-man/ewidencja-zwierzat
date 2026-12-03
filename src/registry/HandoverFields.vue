<script setup lang="ts">
import { computed } from 'vue'
import HelpField from './HelpField.vue'
import { type Handover, type SenderKind, senderLabels } from './api'
const model = defineModel<Handover>({ required: true })
defineProps<{ senderRetired?: boolean }>()
const nameLabel = computed(() => {
  switch (model.value.senderKind) {
    case 'person':
      return 'Imię i nazwisko'
    case 'shelter':
      return 'Nazwa schroniska'
    case 'organization':
      return 'Nazwa firmy, instytucji lub organizacji'
    default:
      return 'Dane przekazującego ze starszej karty'
  }
})
const nameHelp = computed(() => {
  if (!model.value.senderKind) return 'legacySenderName'
  return model.value.senderKind === 'person' ? 'personName' : 'senderName'
})
function changeKind(event: Event) {
  const kind = ((event.target as HTMLSelectElement).value ||
    null) as SenderKind | null
  const next = { ...model.value, senderKind: kind }
  if (kind === 'unknown') {
    next.senderName = null
    next.senderAddress = null
  }
  if (kind === 'person' || kind === 'unknown') next.senderLocation = null
  model.value = next
}
function changeOrigin(event: Event) {
  const declared = (event.target as HTMLInputElement).checked
  model.value = {
    ...model.value,
    originEstablishment: declared,
    originPlace: declared ? model.value.originPlace : null,
    originNumber: declared ? model.value.originNumber : null,
  }
}
</script>
<template>
  <div class="fields">
    <HelpField
      label="Kto przekazał zwierzę do schroniska?"
      topic="senderKind"
      class="wide"
      v-slot="{ id, description }"
    >
      <select
        :id="id"
        :aria-describedby="description"
        name="senderKind"
        :value="model.senderKind || ''"
        @change="changeKind"
      >
        <option value="" disabled>Wybierz, jeśli wiadomo</option>
        <option v-for="(label, key) in senderLabels" :key="key" :value="key">
          {{ label }}
        </option>
      </select>
    </HelpField>
    <template
      v-if="
        !senderRetired && model.senderKind !== 'unknown' &&
        (model.senderKind ||
          model.senderName ||
          model.senderLocation ||
          model.senderAddress)
      "
    >
      <HelpField
        :label="nameLabel"
        :topic="nameHelp"
        v-slot="{ id, description }"
      >
        <input
          :id="id"
          :aria-describedby="description"
          v-model="model.senderName"
          name="senderName"
        />
      </HelpField>
      <HelpField
        label="Siedziba (miejscowość)"
        topic="senderLocation"
        v-if="model.senderKind !== 'person'"
        v-slot="{ id, description }"
      >
        <input
          :id="id"
          :aria-describedby="description"
          v-model="model.senderLocation"
          name="senderLocation"
        />
      </HelpField>
      <HelpField
        label="Adres przekazującego"
        topic="senderAddress"
        v-slot="{ id, description }"
      >
        <input
          :id="id"
          :aria-describedby="description"
          v-model="model.senderAddress"
          name="senderAddress"
        />
      </HelpField>
    </template>
    <p v-if="!senderRetired && model.senderKind === 'unknown'" class="wide notice">
      Możesz zapisać przyjęcie. Dane przekazującego uzupełnisz w karcie pobytu.
    </p>
    <label class="wide origin-choice">
      <input
        type="checkbox"
        name="originEstablishment"
        :checked="model.originEstablishment"
        @change="changeOrigin"
      />
      Przyjęcie z innego zakładu
    </label>
    <template v-if="model.originEstablishment">
      <p class="wide form-note">
        Wpisz dane zakładu, z którego przyjechało zwierzę.
        <template v-if="!senderRetired">Dane przewoźnika możesz podać wyżej, w części o przekazującym.</template>
      </p>
      <HelpField
        label="Miejsce pochodzenia (nazwa i lokalizacja zakładu)"
        topic="originPlace"
        v-slot="{ id, description }"
      >
        <input
          :id="id"
          :aria-describedby="description"
          v-model="model.originPlace"
          name="originPlace"
        />
      </HelpField>
      <HelpField
        label="Numer rejestracyjny lub numer zatwierdzenia zakładu pochodzenia"
        topic="originNumber"
        v-slot="{ id, description }"
      >
        <input
          :id="id"
          :aria-describedby="description"
          v-model="model.originNumber"
          name="originNumber"
        />
      </HelpField>
    </template>
    <HelpField
      v-if="!senderRetired"
      label="Okoliczności przyjęcia (opcjonalnie)"
      topic="arrivalNote"
      class="wide"
      v-slot="{ id, description }"
    >
      <textarea
        :id="id"
        :aria-describedby="description"
        v-model="model.arrivalNote"
        name="arrivalNote"
        rows="2"
        placeholder="Np. miejsce odłowienia lub numer interwencji"
      ></textarea>
    </HelpField>
  </div>
</template>

<style scoped>
.origin-choice {
  display: flex;
  align-items: center;
  gap: 0.5rem;
}
.origin-choice input {
  width: 1.1rem;
  height: 1.1rem;
  margin: 0;
}
</style>
