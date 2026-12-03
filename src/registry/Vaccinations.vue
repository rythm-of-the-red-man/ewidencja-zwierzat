<script setup lang="ts">
import { reportCardSave } from './cardEdits'
import { computed, nextTick, onMounted, ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import {
  createRequestId,
  dayLabel,
  errorMessage,
  today,
  type Species,
  type Stay,
  type WorkItem,
} from './api'
import {
  diseasesBySpecies,
  diseaseLabels,
  diseaseNames,
  kindLabels,
  type Disease,
  type EntryKind,
  type VaccinationData,
  type VaccinationEntry,
} from './vaccination'

const props = defineProps<{
  animalId: string
  species: Species
  stays: Pick<Stay, 'id' | 'admittedOn' | 'endedOn'>[]
  data?: VaccinationData
  currentDay?: string
  focusField?: string | null
  issue?: Partial<Pick<WorkItem, 'kind' | 'label' | 'dueOn'>>
}>()
const emit = defineEmits<{ saved: [] }>()
const options = computed(() => diseasesBySpecies[props.species])
const currentDay = computed(() => props.currentDay || today())
const deadlines = computed(() =>
  (props.data?.schedule ?? [])
    .filter((r): r is typeof r & { dueOn: string } => r.dueOn !== null)
    .sort((a, b) => a.dueOn.localeCompare(b.dueOn)),
)
const draft = ref<VaccinationEntry | null>(null)
const kindSelect = ref<HTMLSelectElement>()
const addButton = ref<HTMLButtonElement>()
const busy = ref(false),
  error = ref(''),
  notice = ref('')
const stay = computed(() =>
  props.stays.find((s) => s.id === draft.value?.stayId),
)
const lastDay = computed(() =>
  stay.value?.endedOn && stay.value.endedOn < currentDay.value
    ? stay.value.endedOn
    : currentDay.value,
)
const historyKind = computed(
  () => draft.value?.kind === 'first' || draft.value?.kind === 'unknown',
)
const custom = computed(() => draft.value?.diseases.includes('custom'))
const available = computed(() =>
  options.value.filter((d) => d !== 'custom' || draft.value?.kind === 'given'),
)
function originLabel(id: string | null) {
  const s = props.stays.find((s) => s.id === id)
  return s ? 'Pobyt od ' + dayLabel(s.admittedOn) : 'Dokumentacja zewnętrzna'
}
const fromIssue = ref(false)
function edit(entry?: VaccinationEntry, openIssue = false) {
  error.value = ''
  notice.value = ''
  fromIssue.value = openIssue
  const lookup = openIssue && props.issue?.kind === 'gap'
  const current = lookup ? undefined : props.stays.find((s) => !s.endedOn)
  const field = openIssue && options.value.find((d) => d === props.focusField)
  draft.value = entry
    ? { ...entry, diseases: [...entry.diseases] }
    : {
        id: createRequestId(),
        revision: 0,
        stayId: current?.id || null,
        kind: 'given',
        on: current ? currentDay.value : '',
        diseases: field ? [field] : props.species === 'other' ? ['custom'] : [],
        dueOn: null,
        note: null,
      }
  nextTick(() => kindSelect.value?.focus())
}
function changeKind(kind: EntryKind) {
  const row = draft.value
  if (!row) return
  row.kind = kind
  if (kind === 'first' || kind === 'unknown') {
    row.diseases = ['rabies']
    row.dueOn = null
  }
  if (kind === 'plan') row.diseases = row.diseases.filter((d) => d !== 'custom')
  error.value = ''
}
function changeOrigin(id: string) {
  const row = draft.value
  if (!row) return
  row.stayId = id || null
  if (!row.revision)
    row.on = props.stays.some((s) => s.id === id && !s.endedOn)
      ? currentDay.value
      : ''
}
function toggleDisease(code: Disease, checked: boolean) {
  const row = draft.value
  if (!row) return
  if (code === 'custom' && checked) {
    row.diseases = ['custom']
    row.dueOn = null
    return
  }
  row.diseases = row.diseases.filter((d) => d !== code && d !== 'custom')
  if (checked) row.diseases.push(code)
}
function close() {
  draft.value = null
  error.value = ''
  nextTick(() => addButton.value?.focus())
}
onMounted(() => {
  if (props.focusField) edit(undefined, true)
})
async function save() {
  if (busy.value || !draft.value) return
  const row = draft.value
  error.value = ''
  if (!row.diseases.length) {
    error.value = 'Wybierz przynajmniej jedną chorobę.'
    return
  }
  busy.value = true
  try {
    await invoke('save_vaccination', {
      animalId: props.animalId,
      input: {
        ...row,
        diseases: [...row.diseases],
        dueOn: row.dueOn || null,
        note: row.note?.trim() || null,
      },
    })
    close()
    notice.value =
      row.kind === 'plan'
        ? 'Zapisano zalecenie lekarza.'
        : 'Zapisano wpis w historii szczepień.'
    emit('saved')
  } catch (e) {
    error.value = errorMessage(e)
  } finally {
    busy.value = false
  }
}
reportCardSave(busy)
</script>
<template>
  <details class="intake-section animal-description" :open="!!focusField">
    <summary>Szczepienia · wszystkie pobyty</summary>
    <div class="description-body">
      <p>Historia szczepień obejmuje wszystkie pobyty tego zwierzęcia i wpisy z dokumentacji zewnętrznej.</p>
      <template v-if="!draft">
        <p v-if="notice" role="status">{{ notice }}</p>
        <button
          ref="addButton"
          type="button"
          class="field-action"
          @click="edit()"
        >
          Dodaj wpis o szczepieniu
        </button>
        <h3>Historia szczepień</h3>
        <p v-if="!data?.entries.length">
          Nie dodano jeszcze wpisów o szczepieniach.
        </p>
        <ul v-else class="work-items" aria-label="Historia szczepień">
          <li v-for="row in data.entries" :key="row.id">
            <div>
              <strong
                >{{ dayLabel(row.on) }} · {{ kindLabels[row.kind] }}</strong
              >
              <p v-if="row.kind === 'given' || row.kind === 'plan'">
                {{ diseaseNames(row.diseases) }}
              </p>
              <small>{{ originLabel(row.stayId) }}</small>
              <p v-if="row.note">{{ row.note }}</p>
              <p v-if="row.dueOn">
                {{
                  row.kind === 'plan'
                    ? 'Zalecony termin szczepienia'
                    : 'Zalecony termin kolejnej dawki'
                }}
                · {{ dayLabel(row.dueOn) }}
              </p>
            </div>
            <button
              type="button"
              class="field-action"
              :aria-label="'Popraw wpis z ' + dayLabel(row.on)"
              @click="edit(row)"
            >
              Popraw
            </button>
          </li>
        </ul>
        <details v-if="deadlines.length" class="card-work">
          <summary>Terminy szczepień ({{ deadlines.length }})</summary>
          <ul class="work-items" aria-label="Terminy szczepień">
            <li
              v-for="r in deadlines"
              :key="[r.label, r.diseases, r.dueOn].join('/')"
            >
              <div>
                <strong>{{ diseaseNames(r.diseases) }}</strong>
                <p>{{ r.label }}</p>
                <small>{{ r.source }}</small>
              </div>
              <time
                :datetime="r.dueOn"
                :class="{ overdue: r.dueOn < currentDay }"
                >{{ dayLabel(r.dueOn) }}</time
              >
            </li>
          </ul>
        </details>
      </template>
      <form v-else @submit.prevent="save">
        <p v-if="fromIssue && issue?.label">
          {{ issue.label
          }}<span v-if="issue.dueOn"> · {{ dayLabel(issue.dueOn) }}</span>
        </p>
        <fieldset class="vaccination-form" :disabled="busy">
          <legend>
            {{ draft.revision ? 'Korekta wpisu' : 'Nowy wpis o szczepieniu' }}
          </legend>
          <label
            >Rodzaj wpisu
            <select
              ref="kindSelect"
              name="entryKind"
              :value="draft.kind"
              @change="
                changeKind(
                  ($event.target as HTMLSelectElement).value as EntryKind,
                )
              "
            >
              <option
                v-for="(label, kind) in kindLabels"
                v-show="species !== 'other' || kind === 'given'"
                :disabled="species === 'other' && kind !== 'given'"
                :key="kind"
                :value="kind"
              >
                {{ label }}
              </option>
            </select>
          </label>
          <fieldset
            class="disease-options"
            v-if="!historyKind && species !== 'other'"
          >
            <legend>Choroby objęte wpisem</legend>
            <label v-for="code in available" :key="code" class="check">
              <input
                type="checkbox"
                :value="code"
                :checked="draft.diseases.includes(code)"
                @change="
                  toggleDisease(
                    code,
                    ($event.target as HTMLInputElement).checked,
                  )
                "
              />
              {{ diseaseLabels[code] }}
            </label>
          </fieldset>
          <label
            >Źródło wpisu
            <select
              name="origin"
              :value="draft.stayId || ''"
              @change="changeOrigin(($event.target as HTMLSelectElement).value)"
            >
              <option value="">
                Dokumentacja zewnętrzna (np. książeczka zdrowia)
              </option>
              <option v-for="visit in stays" :key="visit.id" :value="visit.id">
                Pobyt od {{ dayLabel(visit.admittedOn)
                }}{{
                  visit.endedOn
                    ? ' do ' + dayLabel(visit.endedOn)
                    : ' (bieżący)'
                }}
              </option>
            </select>
          </label>
          <label
            >{{
              draft.kind === 'given'
                ? 'Data wykonania szczepienia'
                : draft.kind === 'plan'
                  ? 'Kiedy lekarz zalecił szczepienie?'
                  : 'Data ustalenia historii'
            }}
            <input
              type="date"
              name="occurredOn"
              v-model="draft.on"
              :min="stay?.admittedOn"
              :max="lastDay"
              required
            />
          </label>
          <label v-if="!historyKind && !custom"
            >{{
              draft.kind === 'plan'
                ? 'Na kiedy lekarz zalecił szczepienie?'
                : 'Zalecony termin kolejnej dawki (jeśli podano)'
            }}
            <input
              name="dueOn"
              type="date"
              :min="draft.on"
              v-model="draft.dueOn"
              :required="draft.kind === 'plan'"
            />
          </label>
          <p v-if="draft.kind === 'plan'">
            Zalecony termin pojawi się w sekcji „Terminy szczepień”. Po podaniu
            dawki dodaj wpis „Wykonane szczepienie”.
          </p>
          <label
            >{{
              custom
                ? 'Nazwa szczepienia i szczegóły'
                : 'Uwagi lub dane z dokumentu (opcjonalnie)'
            }}
            <textarea
              v-model="draft.note"
              name="note"
              :required="custom"
              rows="2"
            ></textarea>
          </label>
          <p v-if="error" role="alert">{{ error }}</p>
          <div class="actions">
            <button type="submit" class="primary">
              {{
                draft.kind === 'plan' ? 'Zapisz zalecenie' : 'Zapisz wpis'
              }}</button
            ><button type="button" @click="close">Anuluj</button>
          </div>
        </fieldset>
      </form>
      <details v-if="species !== 'other'" class="field-explanation">
        <summary>Jak wyznaczane są terminy?</summary>
        <p v-if="species === 'dog'">
          Pierwszą dawkę przeciw wściekliźnie trzeba podać w ciągu 30 dni od
          ukończenia 3. miesiąca życia. Do obliczenia tej daty potrzebne są
          znana data urodzenia i potwierdzony brak wcześniejszej dawki. Po
          udokumentowanym szczepieniu termin kolejnej dawki przypada najpóźniej
          12 miesięcy później. Wpis o wcześniejszej dawce podanej przed
          ukończeniem 3. miesiąca życia oznaczamy do sprawdzenia z lekarzem.
          Art. 44 ust. 1–2 ustawy o zdrowiu zwierząt.
        </p>
        <p v-else>
          U kota w schronisku szczepienie przeciw wściekliźnie aktualizuje się
          co 12 miesięcy. Przepis nie wyznacza liczby dni od przyjęcia do
          pierwszej dawki. § 9 ust. 1 pkt 2 lit. b rozporządzenia MRiRW z 7
          lutego 2026 r.
        </p>
        <p>
          Przy pozostałych szczepieniach wymienionych w § 9 ust. 1 pkt 2 lit. b
          tego rozporządzenia wpisz termin, który podał lekarz. Wykonane
          szczepienia są częścią dokumentacji zwierzęcia (§ 11 pkt 5).
        </p>
      </details>
    </div>
  </details>
</template>
