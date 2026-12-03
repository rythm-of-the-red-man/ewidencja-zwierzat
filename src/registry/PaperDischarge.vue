<script setup lang="ts">
import { reportCardSave } from './cardEdits'
import { computed, onBeforeUnmount, onMounted, ref, useId, watch } from 'vue'
import { createRequestId, dayLabel, errorMessage, today } from './api'
import {
  attachPaperScans,
  listPaperDischarges,
  openPaperScan,
  recordPaperDischarge,
  savePaperScan,
  setPaperDischargeDate,
  type PaperDischarge,
} from './paperDischarge'

const props = withDefaults(
  defineProps<{
    stayId: string
    endedOn: string
    archivedOnly?: boolean
    open?: boolean
    openRequest?: number
    active?: boolean
    focusId?: string | null
  }>(),
  { active: true },
)
const emit = defineEmits<{ saved: [] }>()
const panelId = useId()
const heading = ref<HTMLElement>()
const recordSummary = ref<HTMLElement>()
const fileHint =
  'Możesz wybrać kilka plików PDF, JPG lub PNG. Limit wynosi 32 MiB na plik i 64 MiB łącznie.'
const expanded = ref(false)
const history = ref<PaperDischarge[]>([])
const selectedId = ref('')
const selected = computed(() =>
  history.value.find((row) => row.id === selectedId.value),
)
const loaded = ref(false)
const loading = ref(false)
const working = ref(false)
const busy = computed(() => loading.value || working.value)
const error = ref('')
const notice = ref('')
const adding = ref(false)
const handedOn = ref('')
const unknownDate = ref(false)
const scanLater = ref(false)
const note = ref('')
const missingDate = ref('')
let draftId: string | undefined
let context = 0
let readRequest = 0
onMounted(() => {
  if (props.focusId && !props.openRequest && props.active) heading.value?.focus()
})
watch(
  recordSummary,
  (summary) => {
    if (
      summary && props.focusId === selected.value?.id && props.active &&
      !props.openRequest && expanded.value && document.activeElement === heading.value
    ) summary.focus()
  },
  { flush: 'post' },
)

function resetDraft() {
  draftId = undefined
  handedOn.value = ''
  unknownDate.value = false
  scanLater.value = false
  note.value = ''
  adding.value = false
  error.value = ''
  notice.value = ''
}

function addAnother() {
  resetDraft()
  adding.value = true
}

function selectRecord(id: string) {
  selectedId.value = id
  missingDate.value = ''
  adding.value = false
  error.value = ''
  notice.value = ''
}

async function load(preferredId = selectedId.value) {
  if (!props.active || (!expanded.value && !props.archivedOnly)) return
  const request = ++readRequest
  loading.value = true
  error.value = ''
  try {
    const rows = await listPaperDischarges(props.stayId)
    if (request !== readRequest) return
    history.value = rows
    const id =
      rows.find((row) => row.id === preferredId)?.id ?? rows[0]?.id ?? ''
    if (id !== selectedId.value) missingDate.value = ''
    selectedId.value = id
    loaded.value = true
  } catch (reason) {
    if (request === readRequest) {
      loaded.value = false
      error.value = errorMessage(reason)
    }
  } finally {
    if (request === readRequest) loading.value = false
  }
}

function toggle() {
  expanded.value = !expanded.value
  if (expanded.value && !loaded.value) void load()
}
function retryRead() {
  heading.value?.focus()
  void load()
}

watch(
  [() => props.stayId, () => props.endedOn, () => props.archivedOnly],
  () => {
    context++
    readRequest++
    working.value = false
    loading.value = false
    loaded.value = false
    history.value = []
    resetDraft()
    selectRecord(props.focusId ?? '')
    expanded.value = !!(props.open || props.focusId || props.openRequest)
    void load()
  },
  { immediate: true },
)

watch([() => props.open, () => props.focusId], () => {
  if (!props.open && !props.focusId) return
  expanded.value = true
  if (props.focusId) selectRecord(props.focusId)
  if (!loaded.value || (props.focusId && !selected.value)) void load()
})

watch(() => props.openRequest, (request) => {
  if (!request) return
  expanded.value = true
  if (!loaded.value && !busy.value) void load()
})

watch(
  () => props.active,
  (active) => {
    if (!active) {
      readRequest++
      loading.value = false
    } else if (!busy.value) {
      void load()
    }
  },
)
onBeforeUnmount(() => {
  context++
  readRequest++
})

async function run(action: (current: () => boolean) => Promise<void>) {
  if (!props.active || busy.value) return
  const request = context
  const current = () => context === request
  working.value = true
  error.value = ''
  notice.value = ''
  try {
    await action(current)
  } catch (reason) {
    if (current()) error.value = errorMessage(reason)
  } finally {
    if (current()) working.value = false
  }
}

function latestDay(record: PaperDischarge) {
  const localDay = today()
  return record.recordedOn < localDay ? record.recordedOn : localDay
}

function validDate(date: string, lastDay: string) {
  if (date && date >= props.endedOn && date <= lastDay) return true
  error.value =
    'Podaj datę przekazania od ' +
    dayLabel(props.endedOn) +
    ' do ' +
    dayLabel(lastDay) +
    '.'
  return false
}

function mutate(
  id: string,
  action: () => Promise<boolean | void>,
  message: string,
  afterSave?: () => void,
) {
  if (props.archivedOnly) return
  void run(async (current) => {
    if ((await action()) === false) return
    emit('saved')
    if (!current()) return
    afterSave?.()
    missingDate.value = ''
    selectedId.value = id
    loaded.value = false
    notice.value = message
    void load(id)
  })
}

function record() {
  const date = unknownDate.value ? null : handedOn.value
  if (date !== null && !validDate(date, today())) return
  const id = (draftId ??= createRequestId())
  mutate(
    id,
    () =>
      recordPaperDischarge(
        props.stayId,
        id,
        date,
        scanLater.value ? note.value.trim() || null : null,
        !scanLater.value,
      ),
    'Zapisano przekazanie papierowego wypisu.',
    resetDraft,
  )
}

function fillDate(record: PaperDischarge) {
  const date = missingDate.value
  if (validDate(date, latestDay(record))) {
    mutate(
      record.id,
      () => setPaperDischargeDate(props.stayId, record.id, date),
      'Zapisano datę przekazania.',
    )
  }
}

function attach(id: string) {
  mutate(
    id,
    () => attachPaperScans(props.stayId, id),
    'Dołączono skany do wypisu.',
  )
}

function openScan(id: string, scanId: string) {
  void run(() => openPaperScan(props.stayId, id, scanId))
}

function saveCopy(id: string, scanId: string) {
  void run(async (current) => {
    const saved = await savePaperScan(props.stayId, id, scanId)
    if (saved && current()) notice.value = 'Zapisano kopię skanu.'
  })
}
reportCardSave(working)
</script>

<template>
  <section
    v-if="!archivedOnly || history.length || error"
    data-test="paper-discharge"
    class="intake-section paper-discharge"
  >
    <h4 ref="heading" tabindex="-1">
      <button
        type="button"
        class="disclosure"
        data-test="toggle-paper-discharge"
        :aria-expanded="expanded"
        :aria-controls="panelId"
        @click="toggle"
      >
        <span aria-hidden="true">{{ expanded ? '▾' : '▸' }}</span>
        Wypis przekazany na papierze
      </button>
    </h4>
    <div v-if="expanded" :id="panelId" class="body" :aria-busy="busy">
      <p v-if="loading && !loaded" role="status">
        Wczytywanie wypisów papierowych…
      </p>
      <p v-if="error" role="alert">{{ error }}</p>
      <p v-if="notice" role="status" class="save-notice">{{ notice }}</p>
      <button v-if="error && !loaded" type="button" @click="retryRead">
        Ponów wczytywanie
      </button>
      <template v-if="loaded">
        <template v-if="selected && !adding">
          <label v-if="history.length > 1"
            >Wybierz wypis papierowy
            <select
              :value="selected.id"
              :disabled="busy"
              @change="selectRecord(($event.target as HTMLSelectElement).value)"
            >
              <option
                v-for="(row, index) in history"
                :key="row.id"
                :value="row.id"
              >
                Wpis {{ history.length - index }} ·
                {{
                  row.handedOn
                    ? 'przekazano ' + dayLabel(row.handedOn)
                    : 'data przekazania nieznana'
                }}
              </option>
            </select>
          </label>
          <article>
            <p ref="recordSummary" tabindex="-1">
              <strong>{{
                selected.handedOn
                  ? 'Przekazano odbiorcy ' + dayLabel(selected.handedOn)
                  : 'Data przekazania nieznana'
              }}</strong
              ><br />
              <small
                >Wpis w ewidencji z {{ dayLabel(selected.recordedOn) }}</small
              >
            </p>
            <p v-if="selected.note" class="note">{{ selected.note }}</p>
            <form
              v-if="!selected.handedOn && !archivedOnly"
              class="missing-date"
              @submit.prevent="fillDate(selected)"
            >
              <label
                >Data faktycznego przekazania
                <input
                  v-model="missingDate"
                  name="missingHandedOn"
                  type="date"
                  :min="endedOn"
                  :max="latestDay(selected)"
                  :disabled="busy"
                  required
                />
              </label>
              <button type="submit" :disabled="busy">
                Zapisz datę przekazania
              </button>
            </form>
            <h5>Skany papierowego wypisu</h5>
            <ul v-if="selected.scans.length" class="scans">
              <li v-for="scan in selected.scans" :key="scan.id">
                <strong>{{ scan.name }}</strong>
                <div class="actions">
                  <button
                    type="button"
                    :disabled="busy"
                    :aria-label="'Otwórz skan ' + scan.name"
                    @click="openScan(selected.id, scan.id)"
                  >
                    Otwórz
                  </button>
                  <button
                    type="button"
                    :disabled="busy"
                    :aria-label="'Zapisz kopię skanu ' + scan.name"
                    @click="saveCopy(selected.id, scan.id)"
                  >
                    Zapisz kopię jako…
                  </button>
                </div>
              </li>
            </ul>
            <p v-else>Brak skanu w ewidencji.</p>
            <p v-if="!archivedOnly">
              <small>{{ fileHint }}</small>
            </p>
            <button
              v-if="!archivedOnly"
              type="button"
              data-test="attach-paper-scans"
              :disabled="busy"
              @click="attach(selected.id)"
            >
              {{
                selected.scans.length
                  ? 'Dołącz kolejne pliki…'
                  : 'Dołącz skany…'
              }}
            </button>
          </article>
          <button
            v-if="!archivedOnly"
            type="button"
            :disabled="busy"
            data-test="add-paper-discharge"
            @click="addAnother"
          >
            Dodaj kolejny wypis papierowy
          </button>
        </template>

        <template v-else-if="!adding && !archivedOnly">
          <p>Brak wpisu o przekazaniu papierowego wypisu.</p>
          <button type="button" data-test="add-paper-discharge" @click="addAnother">
            Odnotuj przekazanie papierowego wypisu
          </button>
        </template>
        <form v-else-if="!archivedOnly" @submit.prevent="record">
          <fieldset :disabled="busy">
            <legend>Odnotuj przekazanie papierowego wypisu odbiorcy</legend>
            <label
              >Data faktycznego przekazania
              <input
                v-model="handedOn"
                name="handedOn"
                type="date"
                :min="endedOn"
                :max="today()"
                :required="!unknownDate"
                :disabled="unknownDate"
              />
            </label>
            <label class="check"
              ><input
                v-model="unknownDate"
                name="unknownDate"
                type="checkbox"
              />Nie znam daty przekazania</label
            >
            <label class="check"
              ><input
                v-model="scanLater"
                name="scanLater"
                type="checkbox"
              />Dołączę skan później</label
            >
            <label v-if="scanLater"
              >Uwagi do przekazania (opcjonalnie)
              <textarea v-model="note" name="paperNote" rows="2"></textarea>
            </label>
            <p v-else class="form-note">{{ fileHint }}</p>
            <div class="actions">
              <button type="submit" class="primary">
                {{
                  scanLater
                    ? 'Zapisz przekazanie bez skanu'
                    : 'Wybierz skany i zapisz…'
                }}
              </button>
              <button type="button" @click="resetDraft">
                Anuluj
              </button>
            </div>
          </fieldset>
        </form>
      </template>
    </div>
  </section>
</template>

<style scoped>
.paper-discharge h4 {
  margin: 0;
}
.disclosure {
  width: 100%;
  padding: 13px 16px;
  text-align: left;
  border: 0;
  background: transparent;
}
.disclosure span {
  display: inline-block;
  width: 0.9em;
}
.body {
  padding: 0 16px 16px;
}
.body fieldset {
  padding: 0;
}
.body legend,
.body h5 {
  font-weight: 600;
  font-size: 1rem;
  margin: 0 0 12px;
}
.body h5 {
  margin-top: 1rem;
}
.body input[type='date'] {
  max-width: 13rem;
}
.body .check {
  display: flex;
  align-items: center;
  gap: 0.5rem;
  margin: 12px 0;
}
.body .check input {
  width: 1.1rem;
  height: 1.1rem;
  margin: 0;
}
.body .actions,
.missing-date {
  display: flex;
  flex-wrap: wrap;
  align-items: end;
  gap: 8px;
}
.body fieldset .actions {
  margin-top: 12px;
}
.body article {
  margin-bottom: 16px;
}
.note {
  white-space: pre-wrap;
  overflow-wrap: anywhere;
}
.scans {
  list-style: none;
  padding: 0;
}
.scans li {
  display: flex;
  align-items: center;
  justify-content: space-between;
  flex-wrap: wrap;
  gap: 8px;
  padding: 0.5rem 0;
  border-top: 1px solid #d8e1d8;
}
.scans strong {
  overflow-wrap: anywhere;
}
</style>
