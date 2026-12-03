<script setup lang="ts">
import {
  computed,
  nextTick,
  onBeforeUnmount,
  ref,
  shallowRef,
  watch,
} from 'vue'
import { dayLabel, errorMessage } from './api'
import {
  correctOuting,
  listOutings,
  outingDogName,
  outingKindLabel,
  previewOutingsPdf,
  saveOutingsPdf,
  type OutingEntry,
  type OutingKind,
} from './outings'
import { renderOutingsPdf } from './outingsPdf'

const props = defineProps<{ currentDay: string; active: boolean }>()
const emit = defineEmits<{ busy: [boolean] }>()
const from = ref(props.currentDay.slice(0, 7) + '-01')
const to = ref(props.currentDay)
const validPeriod = computed(
  () => !!from.value && !!to.value && from.value <= to.value,
)
const rows = shallowRef<OutingEntry[] | null>(null)
const page = ref(1)
const pageSize = 50
const pageCount = computed(() =>
  Math.max(1, Math.ceil((rows.value?.length || 0) / pageSize)),
)
const offset = computed(() => (page.value - 1) * pageSize)
const visibleRows = computed(
  () => rows.value?.slice(offset.value, offset.value + pageSize) ?? [],
)
const missingNumber = computed(() =>
  rows.value?.some((row) => !row.registryNumber),
)
const loading = ref(false)
const busy = ref(false)
const loadError = ref('')
const error = ref('')
const notice = ref('')
const editing = ref<OutingEntry>()
const correctedDay = ref('')
const correctedKind = ref<OutingKind>('walk')
const voidConfirm = ref(false)
const dateInput = ref<HTMLInputElement>()
const confirmButton = ref<HTMLButtonElement>()
const reportHeading = ref<HTMLHeadingElement>()
const ready = computed(
  () => props.active && validPeriod.value && rows.value !== null && !busy.value,
)
const validCorrection = computed(
  () =>
    !!correctedDay.value &&
    correctedDay.value <= props.currentDay &&
    (correctedDay.value !== editing.value?.day ||
      correctedKind.value !== editing.value?.kind),
)
let generation = 0
let mounted = true
onBeforeUnmount(() => {
  mounted = false
  generation++
})

async function loadReport(correctedId?: string, keepCorrection = false) {
  const request = ++generation
  if (!keepCorrection) editing.value = undefined
  rows.value = null
  loadError.value = ''
  error.value = ''
  loading.value = props.active && validPeriod.value
  if (!loading.value) return
  try {
    const result = await listOutings(from.value, to.value)
    if (request !== generation) return
    rows.value = result
    if (editing.value && !result.some(
      (row) => row.id === editing.value?.id && row.revision === editing.value.revision,
    )) {
      editing.value = undefined
      notice.value = 'Ten wpis został zmieniony. Sprawdź aktualną historię przed korektą.'
    }
    const index = correctedId
      ? result.findIndex((row) => row.id === correctedId)
      : -1
    page.value =
      index < 0
        ? Math.min(page.value, pageCount.value)
        : Math.floor(index / pageSize) + 1
  } catch (reason) {
    if (request === generation) loadError.value = errorMessage(reason)
  } finally {
    if (request === generation) loading.value = false
  }
}
watch([from, to], () => {
  page.value = 1
})
watch(
  [from, to, () => props.active],
  () => {
    notice.value = ''
    void loadReport(undefined, true)
  },
  { immediate: true },
)

function edit(row: OutingEntry) {
  editing.value = row
  correctedDay.value = row.day
  correctedKind.value = row.kind
  error.value = ''
  notice.value = ''
  voidConfirm.value = false
  nextTick(() => dateInput.value?.focus())
}
function cancel() {
  editing.value = undefined
  error.value = ''
  nextTick(() => reportHeading.value?.focus())
}
function requestVoid() {
  voidConfirm.value = true
  nextTick(() => confirmButton.value?.focus())
}

async function perform(action: (current: () => boolean) => Promise<void>) {
  if (!ready.value) return
  const request = generation
  const current = () => generation === request
  busy.value = true
  emit('busy', true)
  error.value = ''
  notice.value = ''
  try {
    await action(current)
  } catch (reason) {
    if (current()) error.value = errorMessage(reason)
  } finally {
    busy.value = false
    if (mounted) emit('busy', false)
  }
}
function saveCorrection(voided: boolean) {
  const row = editing.value
  if (
    !row ||
    (voided ? !voidConfirm.value : !validCorrection.value || voidConfirm.value)
  )
    return
  void perform(async (current) => {
    await correctOuting(
      row.id,
      row.revision,
      voided ? row.day : correctedDay.value,
      voided ? row.kind : correctedKind.value,
      voided,
    )
    if (!current()) return
    notice.value = voided ? 'Unieważniono wpis.' : 'Zapisano korektę wpisu.'
    await loadReport(voided ? undefined : row.id)
    if (mounted) reportHeading.value?.focus()
  })
}
function makePdf(save: boolean) {
  const entries = rows.value
  if (!entries || editing.value) return
  const start = from.value
  const end = to.value
  void perform(async (current) => {
    const pdf = await renderOutingsPdf(start, end, entries)
    if (!current()) return
    if (save) {
      const saved = await saveOutingsPdf(pdf, start, end)
      if (current() && saved) notice.value = 'Zapisano plik PDF.'
    } else {
      await previewOutingsPdf(pdf)
    }
  })
}
</script>

<template>
  <section class="register outing-report" aria-label="Historia wyjść">
    <div class="report-tools">
      <h2 tabindex="-1" ref="reportHeading">Historia wyjść</h2>
      <div class="fields">
        <label
          >Od dnia (włącznie)
          <input
            v-model="from"
            type="date"
            name="periodFrom"
            :max="to || undefined"
            :disabled="busy || !!editing"
            required
          />
        </label>
        <label
          >Do dnia (włącznie)
          <input
            v-model="to"
            type="date"
            name="periodTo"
            :min="from || undefined"
            :disabled="busy || !!editing"
            required
          />
        </label>
      </div>
      <p v-if="busy" role="status">Trwa przetwarzanie…</p>
      <p v-if="notice" role="status" class="save-notice">{{ notice }}</p>
      <p v-if="error && !editing" role="alert">{{ error }}</p>
      <p v-if="!validPeriod" role="alert">
        Podaj datę początkową i końcową w kolejności chronologicznej.
      </p>
      <p v-else-if="loading" role="status">Wczytywanie ewidencji…</p>
      <template v-else-if="loadError">
        <p role="alert">{{ loadError }}</p>
        <button type="button" @click="loadReport()">
          Ponów wczytywanie ewidencji
        </button>
      </template>
    </div>
    <template v-if="rows">
      <section class="report-document" aria-label="Dokument PDF za ten okres">
        <h3>Dokument PDF za ten okres</h3>
        <p data-test="pdf-scope">Od {{ dayLabel(from) }} do {{ dayLabel(to) }} włącznie.
          Liczba wpisów w dokumencie: {{ rows.length }}.</p>
        <div class="actions">
          <button type="button" data-test="print-outings" :disabled="!ready || !!editing" @click="makePdf(false)">
            Otwórz PDF do wydruku
          </button>
          <button type="button" class="text-button" data-test="save-outings-pdf" :disabled="!ready || !!editing" @click="makePdf(true)">
            Zapisz PDF…
          </button>
        </div>
      </section>
      <p v-if="!rows.length" class="empty">Brak wyjść w wybranym okresie.</p>
      <template v-else>
        <nav
          v-if="pageCount > 1"
          class="report-pages"
          aria-label="Strony ewidencji wyjść"
        >
          <button
            type="button"
            data-test="previous-page"
            :disabled="page === 1 || busy || !!editing"
            @click="page--"
          >
            Poprzednia strona
          </button>
          <span aria-live="polite"
            >Wpisy {{ offset + 1 }}–{{ offset + visibleRows.length }} z
            {{ rows.length }}</span
          >
          <button
            type="button"
            data-test="next-page"
            :disabled="page === pageCount || busy || !!editing"
            @click="page++"
          >
            Następna strona
          </button>
        </nav>
        <div class="report-table">
          <table>
            <caption>Wyjścia w wybranym okresie</caption>
            <thead>
              <tr>
                <th scope="col">Data</th>
                <th scope="col">Numer ewidencyjny</th>
                <th scope="col">Pies</th>
                <th scope="col">Rodzaj wyjścia</th>
                <th scope="col">Korekta</th>
              </tr>
            </thead>
            <tbody>
              <tr v-for="row in visibleRows" :key="row.id">
                <td data-column="Data">
                  <time :datetime="row.day">{{ dayLabel(row.day) }}</time>
                </td>
                <td data-column="Numer ewidencyjny">{{ row.registryNumber || 'Brak numeru ewidencyjnego' }}</td>
                <td data-column="Pies">{{ outingDogName(row) }}</td>
                <td data-column="Rodzaj wyjścia">{{ outingKindLabel[row.kind] }}</td>
                <td data-column="Korekta">
                  <button
                    type="button"
                    data-test="edit-outing"
                    :disabled="busy || !!editing"
                    :aria-label="
                      'Popraw wpis z ' +
                      dayLabel(row.day) +
                      ' · ' +
                      outingDogName(row) +
                      ' · ' +
                      outingKindLabel[row.kind]
                    "
                    @click="edit(row)"
                  >
                    Popraw
                  </button>
                </td>
              </tr>
            </tbody>
          </table>
        </div>
        <p v-if="missingNumber" class="report-note">
          Brakujący numer ewidencyjny można uzupełnić w karcie psa.
        </p>
      </template>
    </template>
    <form
      v-if="editing"
      class="correction"
      data-test="correction-form"
      @submit.prevent="saveCorrection(false)"
    >
      <fieldset :disabled="busy">
        <legend>Korekta wpisu</legend>
        <p>
          <strong>{{ outingDogName(editing) }}</strong> ·
          {{ editing.registryNumber || 'Brak numeru ewidencyjnego' }} ·
          {{ dayLabel(editing.day) }} · {{ outingKindLabel[editing.kind] }}
        </p>
        <template v-if="!voidConfirm">
          <div class="fields">
            <label
              >Poprawiona data wyjścia
              <input
                ref="dateInput"
                v-model="correctedDay"
                type="date"
                name="correctedDay"
                :max="currentDay"
                required
              />
            </label>
            <label
              >Poprawiony rodzaj wyjścia
              <select v-model="correctedKind" name="correctedKind">
                <option
                  v-for="(label, value) in outingKindLabel"
                  :key="value"
                  :value="value"
                >
                  {{ label }}
                </option>
              </select>
            </label>
          </div>
          <div class="actions">
            <button type="submit" class="primary" :disabled="!validCorrection">
              Zapisz korektę
            </button>
            <button type="button" @click="cancel">Anuluj</button>
            <button type="button" data-test="request-void" @click="requestVoid">
              Unieważnij wpis…
            </button>
          </div>
        </template>
        <template v-else>
          <p>
            Unieważnić ten wpis? Zniknie z ewidencji, wydruku i liczby wyjść
            psa. Historia zmiany pozostanie zapisana.
          </p>
          <div class="actions">
            <button
              type="button"
              ref="confirmButton"
              @click="voidConfirm = false"
            >
              Wróć do korekty
            </button>
            <button
              type="button"
              data-test="confirm-void"
              @click="saveCorrection(true)"
            >
              Potwierdź unieważnienie
            </button>
          </div>
        </template>
        <template v-if="error">
          <p role="alert">{{ error }}</p>
          <button type="button" @click="loadReport()">Odśwież ewidencję</button>
        </template>
      </fieldset>
    </form>
  </section>
</template>

<style scoped>
.report-tools {
  padding: 20px 24px;
}
.report-document {
  margin: 0 24px 20px;
  padding-block: .75rem;
  border-block: 1px solid var(--line);
}
.report-document h3, .report-document p {
  margin: 0 0 .4rem;
}
.report-document h3 { font-size: 1rem; }
.actions {
  flex-wrap: wrap;
}
.report-pages {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 10px 16px;
  margin: 0 24px 16px;
}
.report-table {
  overflow-x: auto;
}
caption {
  padding: 0 24px 12px;
  text-align: left;
  color: var(--muted);
}
.report-note,
.correction {
  margin: 16px 24px;
}
.correction .actions {
  gap: 8px;
}
.correction p:first-of-type {
  margin-top: 0;
}
.empty {
  margin: 0;
}
@media (max-width: 680px) {
  .report-table thead {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
  }
  .report-table tbody, .report-table tr { display: block; }
  .report-table tbody tr { padding: .5rem 1rem; border-top: 1px solid var(--line); }
  .report-table td {
    display: grid;
    grid-template-columns: minmax(0, .8fr) minmax(0, 1.2fr);
    gap: .5rem;
    align-items: baseline;
    padding: .15rem 0;
    border: 0;
  }
  .report-table td::before { content: attr(data-column); color: var(--muted); }
}
</style>
