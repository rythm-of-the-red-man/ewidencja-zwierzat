<script setup lang="ts">
import { nextTick, ref, useId } from 'vue'
import HelpField from './HelpField.vue'
import { registry, errorMessage } from './api'
const props = withDefaults(
  defineProps<{ showName?: boolean; showNumber?: boolean }>(),
  { showName: true, showNumber: true },
)
const name = defineModel<string>('name', { required: true })
const number = defineModel<string>('number', { required: true })
const generated = defineModel<boolean>('generated', { required: true })
const pending = defineModel<boolean>('pending', { required: true })
const error = ref('')
const nameId = useId()
const nameInput = ref<HTMLInputElement>()
let numberRevision = 0
const names = [
  'Astra',
  'Bąbel',
  'Bajka',
  'Bingo',
  'Borys',
  'Bruno',
  'Chmurka',
  'Cynamon',
  'Figa',
  'Fred',
  'Frotka',
  'Gucio',
  'Iskra',
  'Jagoda',
  'Karmel',
  'Keks',
  'Klara',
  'Kropka',
  'Lila',
  'Luna',
  'Mango',
  'Mika',
  'Miłek',
  'Mokka',
  'Nela',
  'Niko',
  'Oliwka',
  'Orion',
  'Pestka',
  'Pikuś',
  'Pola',
  'Rufus',
  'Runa',
  'Tola',
  'Tofik',
  'Tymek',
  'Zefir',
  'Ziutek',
  'Zuzia',
  'Żwirek',
]
async function suggestName() {
  if (name.value.trim()) return
  name.value = names[Math.floor(Math.random() * names.length)]
  await nextTick()
  nameInput.value?.focus()
}
function editNumber() {
  ++numberRevision
  generated.value = false
  error.value = ''
}
async function suggestNumber() {
  if (pending.value) return
  const revision = numberRevision
  pending.value = true
  error.value = ''
  try {
    const suggestion = await registry.suggestNumber()
    if (numberRevision !== revision) return
    number.value = suggestion
    generated.value = true
  } catch (e) {
    if (numberRevision === revision) error.value = errorMessage(e)
  } finally {
    pending.value = false
  }
}
</script>
<template>
  <div v-if="props.showName">
    <label class="field-heading" :for="nameId">Imię</label>
    <input :id="nameId" ref="nameInput" v-model="name" name="name" />
    <button
      v-if="!name.trim()"
      type="button"
      class="text-button"
      data-test="generate-name"
      @click="suggestName"
    >
      Zaproponuj imię
    </button>
  </div>
  <div v-if="props.showNumber">
    <HelpField
      label="Numer ewidencyjny"
      topic="registryNumber"
      v-slot="{ id, description }"
    >
      <input
        :id="id"
        :aria-describedby="description"
        v-model="number"
        name="registryNumber"
        @input="editNumber"
      />
    </HelpField>
    <button
      type="button"
      class="text-button"
      data-test="generate-number"
      :disabled="pending"
      @click="suggestNumber"
    >
      {{ pending ? 'Pobieranie numeru…' :
        number.trim() && !generated ? 'Zastąp wpisany numer numerem z programu' : 'Zaproponuj numer' }}
    </button>
    <p v-if="error" role="alert">{{ error }}</p>
  </div>
</template>
