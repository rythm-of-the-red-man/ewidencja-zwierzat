<script setup lang="ts">
import { computed, inject, ref, useId } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { euSources, explanation, helpSpecies, type HelpTopic } from './fieldHelp'
import { errorMessage } from './api'

const props = defineProps<{
  topic: HelpTopic
  label: string
  ruleSource?: string
  hint?: string
  disclosure?: string
}>()
const id = useId()
const panelId = id + '-help'
const trigger = ref<HTMLButtonElement>()
const expanded = ref(false)
const sourceError = ref('')
const species = inject(helpSpecies, ref('' as const))
const help = computed(() => explanation(props.topic))
const description = computed(() => [
  props.hint && id + '-hint',
  expanded.value && panelId,
].filter(Boolean).join(' ') || undefined)
function toggle() {
  sourceError.value = ''
  expanded.value = !expanded.value
  if (!expanded.value) trigger.value?.focus()
}
function close(event: KeyboardEvent) {
  if (!expanded.value) return
  event.preventDefault()
  event.stopPropagation()
  expanded.value = false
  trigger.value?.focus()
}
async function openSource() {
  sourceError.value = ''
  try {
    if (help.value.euRegulation)
      await invoke('open_shelter_regulation', {
        regulation: help.value.euRegulation,
      })
    else await invoke('open_shelter_regulation')
  } catch (error) {
    sourceError.value = errorMessage(error)
  }
}
</script>

<template>
  <div class="help-field" @keydown.esc="close">
    <div class="field-heading">
      <label :for="id">{{ label }}</label>
      <button v-if="!disclosure"
        ref="trigger"
        type="button"
        class="help-toggle"
        :aria-label="'Pomoc: ' + label"
        :aria-expanded="expanded"
        :aria-controls="panelId"
        @click="toggle"
      >
        <span class="help-symbol" aria-hidden="true">?</span>
      </button>
    </div>
    <slot :id="id" :description="description" />
    <small v-if="hint" :id="id + '-hint'" class="help-hint">{{ hint }}</small>
    <button
      v-if="disclosure"
      ref="trigger"
      type="button"
      class="text-button"
      :aria-expanded="expanded"
      :aria-controls="panelId"
      @click="toggle"
    >{{ disclosure }}</button>
    <div v-show="expanded" :id="panelId" class="field-explanation">
      <p>{{ help.text }}</p>
      <template v-if="help.euRegulation">
        <p class="source">
          Rozporządzenie (UE) {{ help.euRegulation }}, {{ help.provision }}.
        </p>
        <a :href="euSources[help.euRegulation]" @click.prevent="openSource">
          Tekst w EUR-Lex
        </a>
      </template>
      <template v-else-if="help.provision && species !== 'other'">
        <p v-if="help.legalNote">{{ help.legalNote }}</p>
        <p class="source">
          Dla psów i kotów ·
          {{
            ruleSource ??
            help.provision +
              ' rozporządzenia MRiRW z 7 lutego 2026 r. (Dz.U. 2026 poz. 154).'
          }}
        </p>
        <a
          href="https://eli.gov.pl/api/acts/DU/2026/154/text.pdf#page=5"
          @click.prevent="openSource"
          >Tekst w Dzienniku Ustaw (PDF)</a
        >
      </template>
      <small v-else-if="help.provision"
        >Dla innego gatunku to informacja ewidencyjna schroniska. Przywoływane w
        aplikacji rozporządzenie dotyczy psów i kotów.</small
      >
      <small v-else>Pole pomocnicze schroniska.</small>
      <p v-if="sourceError" role="alert">{{ sourceError }}</p>
    </div>
  </div>
</template>
