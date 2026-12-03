<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { errorMessage } from './api'
import ConfirmDialog from './ConfirmDialog.vue'
import { useFormLeave } from './useFormLeave'

interface Issuer {
  name: string
  details: string
  revision: number
}
const original = ref<Issuer>()
const emit = defineEmits<{ busy: [boolean]; back: [] }>()
const name = ref('')
const details = ref('')
const busy = ref(false)
const error = ref('')
const saved = ref(false)
const dirty = computed(() => !!original.value &&
  (original.value.name !== name.value || original.value.details !== details.value))
const { confirmLeave, requestLeave, keepEditing, discard } = useFormLeave(
  () => dirty.value,
  () => busy.value,
  () => emit('back'),
)
defineExpose({ requestLeave })

function setBusy(value: boolean) {
  busy.value = value
  emit('busy', value)
}

function apply(issuer: Issuer) {
  original.value = issuer
  name.value = issuer.name
  details.value = issuer.details
}
async function load() {
  setBusy(true)
  error.value = ''
  try {
    apply(await invoke<Issuer>('get_discharge_issuer'))
  } catch (reason) {
    error.value = errorMessage(reason)
  } finally {
    setBusy(false)
  }
}
async function save() {
  if (!original.value || !dirty.value || busy.value || confirmLeave.value) return
  setBusy(true)
  error.value = ''
  saved.value = false
  try {
    apply(
      await invoke<Issuer>('save_discharge_issuer', {
        name: name.value.trim(),
        details: details.value.trim(),
        expectedRevision: original.value.revision,
      }),
    )
    saved.value = true
  } catch (reason) {
    error.value = errorMessage(reason)
  } finally {
    setBusy(false)
  }
}
onMounted(load)
</script>
<template>
  <section class="register issuer-settings">
    <p>
      Te dane pojawią się na nowych wypisach PDF. Nazwa podmiotu identyfikuje
      też placówkę na wydrukach karty i w podsumowaniu eksportu. Możesz
      pozostawić oba pola puste.
    </p>
    <p v-if="error" role="alert">{{ error }}</p>
    <p v-if="busy && !original" role="status">Wczytywanie danych…</p>
    <button v-if="error && !original" type="button" @click="load">
      Ponów wczytywanie
    </button>
    <form v-if="original" @submit.prevent="save" @input="saved = false">
      <label
        >Nazwa podmiotu prowadzącego schronisko
        <input
          v-model="name"
          name="issuerName"
          :required="!!details.trim()"
          maxlength="250"
          :disabled="busy"
        />
      </label>
      <label
        >Dane adresowe i rejestrowe do wydruku
        <textarea
          v-model="details"
          name="issuerDetails"
          rows="5"
          maxlength="2000"
          :disabled="busy"
          aria-describedby="issuer-help"
        />
      </label>
      <small id="issuer-help"
        >Wpisz siedzibę i adres. Dla podmiotu wpisanego do KRS możesz tu podać
        również formę prawną, NIP, sąd rejestrowy i numer KRS.</small
      >
      <div class="actions">
        <button
          type="submit"
          class="primary"
          :disabled="busy || !dirty"
        >
          Zapisz dane placówki
        </button>
        <span v-if="saved" role="status">Zapisano dane placówki.</span>
      </div>
    </form>
    <ConfirmDialog
      v-if="confirmLeave"
      title="Opuścić dane placówki?"
      keep-label="Wróć do wpisywania"
      confirm-label="Opuść bez zapisu"
      @cancel="keepEditing"
      @confirm="discard"
    >Wprowadzone zmiany w danych placówki zostaną utracone.</ConfirmDialog>
  </section>
</template>
<style scoped>
.issuer-settings {
  padding: 20px;
  max-width: 46rem;
}
.issuer-settings p {
  margin-top: 0;
}
.issuer-settings form {
  display: grid;
  gap: 12px;
}
</style>
