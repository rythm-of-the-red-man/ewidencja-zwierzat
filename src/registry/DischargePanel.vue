<script setup lang="ts">
import { reportCardSave } from './cardEdits'
import {
  computed, onBeforeUnmount, onMounted, ref, shallowRef, useId, watch,
} from 'vue'
import { dayLabel, errorMessage, today } from './api'
import {
  confirmDischarge,
  issueDischarge,
  listDischargeVersions,
  openDischargePdf,
  openDischargePreview,
  previewDischarge,
  saveDischargePdf,
  saveDischargePreview,
  type DischargeDocument,
  type DischargeVersion,
} from './discharge'
import { renderDischargePdf } from './dischargePdf'

const props = defineProps<{
  stayId: string
  endedOn: string | null
  open?: boolean
  openRequest?: number
  active?: boolean
  archivedOnly?: boolean
}>()
const emit = defineEmits<{ saved: [] }>()
const panelId = useId()
const heading = ref<HTMLElement>()
const handoffField = ref<HTMLInputElement>()
const expanded = ref(false)
const busy = ref(false)
const writing = ref(false)
const error = ref('')
const notice = ref('')
const offerPreviewSave = ref(false)
const versions = ref<DischargeVersion[]>([])
const selectedNumber = ref<number>()
const selected = computed(() =>
  versions.value.find((row) => row.version === selectedNumber.value),
)
interface Draft {
  document: DischargeDocument
  expectedVersion: number
  pdfBase64?: string
}
const draft = shallowRef<Draft>()
const shown = computed(() => draft.value?.document ?? selected.value?.document)
const handedOn = ref('')
const earliestHandoff = computed(() => {
  const created = selected.value?.createdOn ?? ''
  return props.endedOn && props.endedOn > created ? props.endedOn : created
})

// A response may arrive after changing the stay, closing the section, or leaving the card.
let generation = 0
let reloadOnReturn = false
let requestedDraft = false
onMounted(() => {
  if (props.open && !props.openRequest && props.active !== false)
    heading.value?.focus()
})
watch(
  [busy, handoffField],
  ([pending, field]) => {
    if (
      !pending && field && props.open && !props.openRequest &&
      props.active !== false && expanded.value && document.activeElement === heading.value
    ) field.focus()
  },
  { flush: 'post' },
)
watch(
  () => props.active,
  (active) => {
    if (active === false && busy.value) {
      generation++
      busy.value = false
      reloadOnReturn = true
    } else if (active && reloadOnReturn) {
      reloadOnReturn = false
      reload(requestedDraft)
    }
  },
)
onBeforeUnmount(() => {
  generation++
})
async function perform(action: (current: () => boolean) => Promise<void>, writesRecord = false) {
  if (busy.value) return
  const request = generation
  const current = () => generation === request
  busy.value = true
  writing.value = writesRecord
  error.value = ''
  notice.value = ''
  try {
    await action(current)
  } catch (reason) {
    if (current()) error.value = errorMessage(reason)
  } finally {
    if (current()) busy.value = false
    if (writesRecord) writing.value = false
  }
}
function showVersion(number?: number) {
  offerPreviewSave.value = false
  draft.value = undefined
  selectedNumber.value = number
  handedOn.value = ''
  error.value = ''
  notice.value = ''
}
function reload(requestDraft = false) {
  requestedDraft = requestDraft
  generation++
  busy.value = false
  showVersion()
  if (!expanded.value && (!props.archivedOnly || versions.value.length)) return
  const stayId = props.stayId
  void perform(async (current) => {
    const history = await listDischargeVersions(stayId)
    if (!current()) return
    versions.value = history
    if (!expanded.value) return
    if (props.archivedOnly || (!requestDraft && (history.length || props.endedOn))) {
      const handedCopy = props.openRequest ? history.find((copy) => copy.handedOn) : undefined
      showVersion((handedCopy ?? history[0])?.version)
      return
    }
    const document = await previewDischarge(stayId)
    if (current())
      draft.value = { document, expectedVersion: history[0]?.version ?? 0 }
  })
}
function toggle() {
  expanded.value = !expanded.value
  reload()
}
function retryRead() {
  heading.value?.focus()
  reload(requestedDraft)
}
watch(
  [() => props.stayId, () => props.endedOn, () => props.archivedOnly],
  ([id], previous) => {
    if (id !== previous?.[0]) expanded.value = !!(props.open || props.openRequest)
    versions.value = []
    reload()
  },
  { immediate: true },
)
watch(
  () => props.open,
  (open) => {
    if (open && !expanded.value) toggle()
  },
)
watch(() => props.openRequest, (request) => {
  if (!request) return
  expanded.value = true
  if (!busy.value) reload()
})

async function draftPdf(review: Draft) {
  if (!review.pdfBase64)
    review.pdfBase64 = await renderDischargePdf(
      review.document,
      review.expectedVersion + 1,
    )
  return review.pdfBase64
}
function previewPdf() {
  const review = draft.value
  if (!review || props.archivedOnly) return
  void perform(async (current) => {
    const pdf = await draftPdf(review)
    if (!current()) return
    try {
      await openDischargePreview(pdf)
    } catch (reason) {
      if (current()) offerPreviewSave.value = true
      throw reason
    }
  })
}
function savePreview() {
  const pdf = draft.value?.pdfBase64
  if (!pdf) return
  void perform(async (current) => {
    if ((await saveDischargePreview(pdf)) && current())
      notice.value = 'Zapisano podgląd PDF.'
  })
}
function issue() {
  const review = draft.value
  const stayId = props.stayId
  if (!review || !props.endedOn || props.archivedOnly) return
  void perform(async (current) => {
    const pdf = await draftPdf(review)
    if (!current()) return
    const copy = await issueDischarge(
      stayId,
      review.expectedVersion,
      review.document,
      pdf,
    )
    emit('saved')
    if (!current()) return
    versions.value = [
      copy,
      ...versions.value.filter((row) => row.version !== copy.version),
    ]
    showVersion(copy.version)
    notice.value = `Zachowano kopię wypisu w wersji ${copy.version}.`
  }, true)
}
function openCopy() {
  const copy = selected.value
  if (copy) void perform(() => openDischargePdf(props.stayId, copy.version))
}
function saveCopy() {
  const copy = selected.value
  if (!copy) return
  void perform(async (current) => {
    const saved = await saveDischargePdf(props.stayId, copy.version)
    if (saved && current()) notice.value = 'Zapisano plik PDF.'
  })
}
function confirm() {
  const copy = selected.value
  const date = handedOn.value
  if (!copy || copy.handedOn || !props.endedOn || props.archivedOnly) return
  if (!date || date < earliestHandoff.value || date > today()) {
    error.value = `Podaj rzeczywistą datę przekazania od ${dayLabel(earliestHandoff.value)} do dzisiaj.`
    return
  }
  void perform(async (current) => {
    await confirmDischarge(props.stayId, copy.version, date)
    emit('saved')
    if (!current()) return
    copy.handedOn = date
    handedOn.value = ''
    notice.value = `Potwierdzono przekazanie wersji ${copy.version}.`
  }, true)
}
reportCardSave(writing)
</script>

<template>
  <section
    v-if="!archivedOnly || versions.length || error"
    data-test="discharge-panel"
    class="intake-section discharge-panel"
  >
    <h4 ref="heading" tabindex="-1">
      <button
        type="button"
        class="disclosure"
        data-test="toggle-discharge"
        :disabled="busy"
        :aria-expanded="expanded"
        :aria-controls="panelId"
        @click="toggle"
      >
        <span aria-hidden="true">{{ expanded ? '▾' : '▸' }}</span>
        Wypis dla odbiorcy
      </button>
    </h4>
    <div
      v-show="expanded"
      :id="panelId"
      class="discharge-body"
      :aria-busy="busy"
    >
      <p v-if="busy && !shown" role="status">Wczytywanie wypisu…</p>
      <p v-if="error" role="alert">{{ error }}</p>
      <p v-if="notice" class="save-notice" role="status">{{ notice }}</p>
      <button
        v-if="error && !shown"
        type="button"
        @click="retryRead"
      >
        Ponów wczytywanie
      </button>
      <template v-if="endedOn && !archivedOnly && !versions.length && !draft && !busy && !error">
        <p>Brak zachowanej kopii PDF z tego wydania.</p>
        <button type="button" data-test="new-discharge-preview" @click="reload(true)">
          Przygotuj podgląd wypisu z aktualnych danych
        </button>
      </template>

      <template v-if="versions.length">
        <h5>Zachowane wersje</h5>
        <ul class="version-list">
          <li v-for="copy in versions" :key="copy.version">
            <button
              type="button"
              :data-version="copy.version"
              :aria-pressed="copy.version === selectedNumber"
              :disabled="busy"
              @click="showVersion(copy.version)"
            >
              Wersja {{ copy.version }}
            </button>
            <span
              >Utworzono {{ dayLabel(copy.createdOn) }} ·
              {{
                copy.handedOn
                  ? 'Przekazano ' + dayLabel(copy.handedOn)
                  : 'Brak potwierdzenia przekazania'
              }}</span
            >
          </li>
        </ul>
      </template>

      <div v-if="selected && !draft" class="actions">
        <button
          type="button"
          data-test="open-pdf"
          :disabled="busy"
          @click="openCopy"
        >
          Otwórz PDF do wydruku · wersja {{ selected.version }}
        </button>
        <button
          type="button"
          data-test="save-pdf"
          :disabled="busy"
          @click="saveCopy"
        >
          Zapisz PDF jako…
        </button>
      </div>
      <article
        v-if="shown"
        :data-test="draft ? 'discharge-preview' : 'discharge-copy'"
      >
        <h5>
          {{
            draft
              ? 'Podgląd z aktualnych danych'
              : `Zachowana kopia · wersja ${selectedNumber}`
          }}
        </h5>
        <div v-if="shown.missing.length" class="notice">
          <strong>{{ draft ? 'Brakujące dane' : 'Braki w tej wersji' }}</strong>
          <ul>
            <li v-for="field in shown.missing" :key="field">{{ field }}</li>
          </ul>
        </div>
        <section
          v-for="(section, index) in shown.sections"
          :key="index"
          class="discharge-section"
        >
          <h6>{{ section.title }}</h6>
          <dl>
            <template v-for="(row, rowIndex) in section.rows" :key="rowIndex">
              <dt>{{ row.label }}</dt>
              <dd>{{ row.value }}</dd>
            </template>
          </dl>
        </section>
      </article>
      <template v-if="draft">
        <p v-if="!endedOn">
          Kopię wypisu można zachować po zapisaniu wydania zwierzęcia.
        </p>
        <div class="actions">
          <button
            type="button"
            data-test="preview-pdf"
            :disabled="busy"
            @click="previewPdf"
          >
            Otwórz podgląd PDF
          </button>
          <button
            v-if="offerPreviewSave"
            type="button"
            data-test="save-preview-pdf"
            :disabled="busy"
            @click="savePreview"
          >
            Zapisz podgląd PDF jako…
          </button>
          <button type="button" :disabled="busy" @click="reload(true)">
            Odśwież podgląd
          </button>
          <button
            v-if="endedOn && !archivedOnly"
            type="button"
            class="primary"
            data-test="issue-discharge"
            :disabled="busy"
            @click="issue"
          >
            {{
              draft.expectedVersion
                ? 'Wystaw poprawioną wersję i zachowaj kopię'
                : 'Wystaw wypis i zachowaj kopię'
            }}
          </button>
        </div>
      </template>
      <template v-else-if="selected">
        <button
          v-if="!archivedOnly"
          type="button"
          data-test="new-discharge-preview"
          :disabled="busy"
          @click="reload(true)"
        >
          Przygotuj korektę z aktualnych danych
        </button>
        <form
          v-if="!archivedOnly && endedOn && !selected.handedOn"
          @submit.prevent="confirm"
        >
          <label
            >Data faktycznego przekazania wersji {{ selected.version }} odbiorcy
            <input
              v-model="handedOn"
              ref="handoffField"
              type="date"
              name="handedOn"
              :min="earliestHandoff"
              :max="today()"
              required
              :disabled="busy"
            />
          </label>
          <button type="submit" :disabled="busy">
            Potwierdź przekazanie wersji {{ selected.version }}
          </button>
        </form>
      </template>
    </div>
  </section>
</template>

<style scoped>
.discharge-panel > h4 {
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
.discharge-body {
  padding: 0 16px 16px;
}
.discharge-body h5 {
  font-size: 1.05rem;
  margin: 1.2rem 0 0.6rem;
}
.discharge-section {
  border-top: 1px solid var(--line);
  margin-top: 1rem;
}
.discharge-section h6 {
  font-size: 1rem;
  margin: 0.8rem 0 0.4rem;
}
.discharge-section dd {
  white-space: pre-wrap;
  overflow-wrap: anywhere;
}
.version-list {
  list-style: none;
  padding: 0;
}
.version-list li,
.discharge-body form {
  display: flex;
  align-items: baseline;
  flex-wrap: wrap;
  gap: 8px;
  margin: 0.5rem 0;
}
.version-list [aria-pressed='true'] {
  background: var(--selected);
  border-color: var(--burgundy);
}
.discharge-body .actions {
  flex-wrap: wrap;
}
.discharge-body form {
  align-items: end;
  margin-top: 1.2rem;
}
.discharge-body form label {
  margin: 0;
}
</style>
