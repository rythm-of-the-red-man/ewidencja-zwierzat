<script setup lang="ts">
import { computed, nextTick, provide, reactive, ref, shallowRef, useId, watch } from 'vue'
import { useCardEdits } from './cardEdits'
import ConfirmDialog from './ConfirmDialog.vue'
import AnimalPrintActions from './AnimalPrintActions.vue'
import AnimalProfile from './AnimalProfile.vue'
import { helpSpecies } from './fieldHelp'
import StayOutings from './StayOutings.vue'
import StayHandover from './StayHandover.vue'
import StayExit from './StayExit.vue'
import DischargePanel from './DischargePanel.vue'
import PaperDischarge from './PaperDischarge.vue'
import RetentionControl from './RetentionControl.vue'
import type { RetentionCategory, RetentionStatus } from './retention'
import CardStaySection from './CardStaySection.vue'
import ClinicalPanel from './ClinicalPanel.vue'
import StayDetails from './StayDetails.vue'
import HousingHistory from './HousingHistory.vue'
import FosterPlacementPanel from './FosterPlacementPanel.vue'
import { withoutCaregiver, type FosterChange, type FosterPlacement } from './foster'
import CarePanel from './CarePanel.vue'
import Vaccinations from './Vaccinations.vue'
import HealthPanel from './HealthPanel.vue'
import WorkList from './WorkList.vue'
import { dayLabel, stayStatusLabel, type Card, type Stay, type WorkItem } from './api'
const props = withDefaults(
  defineProps<{
    card: Card
    currentDay?: string
    allowReadmission?: boolean
    focus?: Pick<WorkItem, 'stayId' | 'target' | 'field' | 'year'> &
      Partial<Pick<WorkItem, 'kind' | 'label' | 'dueOn'>>
    focusSerial?: number
    items?: WorkItem[]
    issuesAvailable?: boolean
  }>(),
  { focusSerial: 0, items: () => [], allowReadmission: true, issuesAvailable: true },
)
const emit = defineEmits<{
  changed: [id: string, fosterChange?: FosterChange]
  busy: [saving: boolean]
  returnAnimal: []
}>()
provide(
  helpSpecies,
  computed(() => props.card.animal.species),
)
const hasDeath = computed(() =>
  props.card.exits?.some((exit) => exit.reason === 'death'),
)
const exitsByStay = computed(
  () => new Map(props.card.exits?.map((exit) => [exit.stayId, exit])),
)
// Hide retired fields and archived copies as soon as the command succeeds,
// including while a fresh card is loading or if that read fails.
const retiredHere = reactive(new Map<string, RetentionStatus>())
const printRevision = ref(0)
const visibleStays = computed(() =>
  props.card.stays.map((stay) => {
    const updated = retiredHere.get(stay.id)
    return updated
      ? { ...stay, retention: { ...stay.retention, ...updated } }
      : stay
  }),
)
function retired(stayId: string, category: RetentionCategory) {
  retiredHere.set(stayId, { ...retiredHere.get(stayId), [category]: true })
  printRevision.value++
  if (category === 'foster') emit('changed', props.card.animal.animalId, { retired: stayId })
  else emit('changed', props.card.animal.animalId)
}
const placementsByStay = computed(() => {
  const byStay = new Map<string, FosterPlacement[]>()
  const retiredIds = new Set(visibleStays.value.filter(stay => stay.retention?.foster).map(stay => stay.id))
  for (const row of props.card.fosterPlacements ?? []) {
    const entries = byStay.get(row.stayId) ?? []
    entries.push(retiredIds.has(row.stayId) ? withoutCaregiver(row) : row)
    byStay.set(row.stayId, entries)
  }
  return byStay
})
const dutiesByStay = computed(
  () => new Map(props.card.duties?.map((row) => [row.stayId, row])),
)
function openCareField(
  stay: Stay,
  target: 'description' | 'reproduction',
  field: string,
) {
  visitField({
    stayId: stay.id,
    target,
    field,
    label:
      target === 'description' ? 'Płeć zwierzęcia' : 'Kastracja i sterylizacja',
    kind: 'gap',
    dueOn: null,
  })
}
const tabs = [
  { id: 'general', label: 'Dane i pobyty' },
  { id: 'vet', label: 'Opieka weterynaryjna' },
  { id: 'issues', label: 'Sprawy' },
  { id: 'documents', label: 'Dokumenty' },
] as const
type CardTab = (typeof tabs)[number]['id']
const article = ref<HTMLElement>()
const heading = ref<HTMLElement>()
const tabPrefix = useId()
const focus = shallowRef(props.focus)
const documentKinds = ['full', 'vet'] as const
const issueOrigin = shallowRef<{ trigger: HTMLButtonElement; index: number; top: number }>()
const { saving, track, dirtyForm, confirmDiscard, requestLeave, revision, pending, keepEditing, discard } = useCardEdits(article)
watch(saving, (value) => emit('busy', value), { flush: 'sync' })
watch(revision, () => {
  focus.value = undefined
  issueOrigin.value = undefined
})
function focusHeading() { heading.value?.focus() }
defineExpose({ focusHeading, requestLeave })
const tabBar = ref<HTMLElement>()
const activeTab = ref<CardTab>('general')
const visitedTabs = reactive(new Set<CardTab>())
const selectedStay = ref('')
const selectedVisit = computed(() =>
  props.card.stays.find((stay) => stay.id === selectedStay.value),
)
const documentVisits = reactive(new Map<string, number>())
function isDocumentedRelease(stay: Stay): stay is Stay & { endedOn: string } {
  return !!stay.endedOn && props.card.animal.species !== 'other' &&
    exitsByStay.value.get(stay.id)?.reason === 'release'
}
function hasDocumentLink(stay: Stay): stay is Stay & { endedOn: string } {
  return !!stay.endedOn && (isDocumentedRelease(stay) || !!stay.hasStoredDischarge)
}
const documentStays = computed(() => visibleStays.value.filter(hasDocumentLink))
function documentsId(stayId: string) {
  return tabPrefix + '-documents-' + stayId
}
async function openDocuments(stayId: string) {
  if (saving.value) return
  const existing = dirtyForm([editorId('discharge', stayId), editorId('paperDischarge', stayId)])
  activate('general')
  selectedStay.value = stayId
  if (!existing) documentVisits.set(stayId, (documentVisits.get(stayId) ?? 0) + 1)
  await nextTick()
  const heading = existing?.querySelector<HTMLElement>('input:not(:disabled), textarea:not(:disabled)') ??
    document.getElementById(documentsId(stayId))
  heading?.focus({ preventScroll: true })
  heading?.scrollIntoView?.({ block: 'start' })
}
function activate(tab: CardTab) {
  visitedTabs.add(tab)
  activeTab.value = tab
}
function tabKey(event: KeyboardEvent) {
  if (saving.value) return
  const index = tabs.findIndex((entry) => entry.id === activeTab.value)
  let tab: CardTab
  switch (event.key) {
    case 'Home': tab = tabs[0].id; break
    case 'End': tab = tabs[tabs.length - 1].id; break
    case 'ArrowLeft': tab = tabs[(index - 1 + tabs.length) % tabs.length].id; break
    case 'ArrowRight': tab = tabs[(index + 1) % tabs.length].id; break
    default: return
  }
  event.preventDefault()
  activate(tab)
  tabBar.value?.querySelector<HTMLButtonElement>(`[data-tab="${tab}"]`)?.focus()
}
function issueTab(target?: WorkItem['target']): CardTab {
  return target &&
    [
      'vaccination',
      'clinical',
      'reproduction',
      'chip',
      'chipSubmission',
      'quarantine',
      'health',
    ].includes(target)
    ? 'vet'
    : 'general'
}
// A shortcut may reopen its editor while another tab or stay has an unfinished form.
const editorVisits = reactive(new Map<string, number>())
function editorId(target: WorkItem['target'], stayId = '') {
  switch (target) {
    case 'housing':
    case 'condition':
      return 'details/' + stayId
    case 'reproduction':
      return 'clinical/' + stayId
    case 'chipSubmission':
    case 'chip':
    case 'quarantine':
      return 'care/' + stayId
    case 'vaccination':
    case 'identity':
    case 'photo':
    case 'description':
      return target
    default:
      return target + '/' + stayId
  }
}
function editKey(target: WorkItem['target'], stayId = '') {
  const id = editorId(target, stayId)
  return id + ':' + (editorVisits.get(id) ?? 0)
}
function defaultStay() {
  return (
    props.card.stays.find((s) => !s.endedOn)?.id ||
    props.card.stays[0]?.id ||
    ''
  )
}
function selectIssueStay(issue?: typeof props.focus) {
  activate(issueTab(issue?.target))
  selectedStay.value =
    props.card.stays.find((stay) => stay.id === issue?.stayId)?.id || defaultStay()
}
function openField(issue?: typeof props.focus) {
  focus.value = issue
  if (issue) {
    const id = editorId(issue.target, issue.stayId)
    editorVisits.set(id, (editorVisits.get(id) ?? 0) + 1)
    if (issue.target === 'discharge' || issue.target === 'paperDischarge')
      documentVisits.delete(issue.stayId)
    if (issue.target === 'discharge' && issue.field === 'verifyCopy') {
      const paperId = editorId('paperDischarge', issue.stayId)
      editorVisits.set(paperId, (editorVisits.get(paperId) ?? 0) + 1)
    }
  }
  selectIssueStay(issue)
}
function visitField(issue: NonNullable<typeof props.focus>, trigger?: HTMLElement, begin?: () => void) {
  if (saving.value) return
  const editors = [editorId(issue.target, issue.stayId)]
  if (issue.target === 'discharge' && issue.field === 'verifyCopy')
    editors.push(editorId('paperDischarge', issue.stayId))
  const form = dirtyForm(editors)
  const current = focus.value
  if (form && current?.target === issue.target && current.stayId === issue.stayId &&
      current.field === issue.field && current.year === issue.year) {
    begin?.()
    selectIssueStay(issue)
    void nextTick(() => {
      const fields = Array.from(form.querySelectorAll<HTMLElement>('input:not(:disabled), select:not(:disabled), textarea:not(:disabled)'))
      const requested = issue.field || issue.target
      const control = fields.find((field) => field.dataset.field === requested || field.getAttribute('name') === requested)
      ;(control ?? fields[0])?.focus()
    })
    return
  }
  const go = () => { begin?.(); openField(issue) }
  if (form) confirmDiscard(trigger ?? (document.activeElement as HTMLElement), go)
  else go()
}
function localIssue(item: WorkItem, trigger: HTMLButtonElement) {
  const list = trigger.closest('ul')
  const rows = Array.from(list?.querySelectorAll<HTMLButtonElement>('[data-list-key]') ?? [])
  visitField(item, trigger, () => {
    issueOrigin.value = { trigger, index: rows.indexOf(trigger), top: window.scrollY }
  })
}
async function returnToIssues() {
  if (saving.value) return
  const origin = issueOrigin.value
  issueOrigin.value = undefined
  activate('issues')
  await nextTick()
  if (!origin) return
  const panel = document.getElementById(tabPrefix + '-panel-issues')
  const rows = panel?.querySelectorAll<HTMLButtonElement>('[data-list-key]')
  const target = panel?.contains(origin.trigger) ? origin.trigger :
    rows?.[Math.min(origin.index, rows.length - 1)] ?? panel?.querySelector<HTMLElement>('[tabindex="-1"]')
  if (window.scrollY !== origin.top) window.scrollTo(window.scrollX, origin.top)
  target?.focus({ preventScroll: true })
  const rect = target?.getBoundingClientRect()
  if (rect && (rect.top < 0 || rect.bottom > window.innerHeight)) target?.scrollIntoView?.({ block: 'nearest' })
}
watch(() => props.focusSerial, () => {
  issueOrigin.value = undefined
  openField(props.focus)
}, { immediate: true })
watch(
  () => props.card.animal.currentStayId,
  () => {
    if (
      !props.card.stays.some((s) => s.id === selectedStay.value) ||
      props.card.animal.currentStayId
    )
      selectedStay.value = defaultStay()
  },
)
const dateEditors = reactive(new Map<string, 'admission' | 'care'>())
function setDateEditor(
  id: string,
  editor: 'admission' | 'care',
  active: boolean,
) {
  if (active) dateEditors.set(id, editor)
  else if (dateEditors.get(id) === editor) dateEditors.delete(id)
}
function stayTarget(id: string) {
  return focus.value?.stayId === id ? focus.value.target : undefined
}
function detailsTarget(id: string) {
  const t = stayTarget(id)
  return t === 'housing' || t === 'condition' ? t : undefined
}
function careTarget(id: string) {
  const t = stayTarget(id)
  return t === 'chip' || t === 'quarantine' ? t : undefined
}
</script>
<template>
  <article ref="article" class="card-detail"
    @focusin.capture="track" @click.capture="track" @input.capture="track" @change.capture="track">
    <header class="card-context" aria-label="Zwierzę i wybrany pobyt">
      <div class="card-context-identity">
        <h1 ref="heading" tabindex="-1">{{ card.animal.name || 'Zwierzę bez imienia' }}</h1>
        <span>{{ card.animal.speciesLabel }}</span>
        <span>{{ card.animal.registryNumber || 'Karta ' + card.animal.animalId.slice(0, 8) }}</span>
        <span class="stay-status" :class="{ present: card.animal.currentStayId }">{{
          hasDeath ? 'Odnotowano śmierć' : stayStatusLabel(card.animal)
        }}</span>
      </div>
      <span v-if="selectedVisit && (activeTab === 'general' || activeTab === 'vet')" class="selected-period">
        {{ selectedVisit.endedOn ? 'Wybrany pobyt' : 'Bieżący pobyt' }} od
        {{ dayLabel(selectedVisit.admittedOn) }}{{ selectedVisit.endedOn ? ' do ' + dayLabel(selectedVisit.endedOn) : '' }}
      </span>
      <button
        v-if="issueOrigin && (activeTab === 'general' || activeTab === 'vet')"
        class="text-button"
        type="button"
        data-test="back-to-card-issues"
        :disabled="saving"
        @click="returnToIssues"
      >← Wróć do spraw tego zwierzęcia</button>
    </header>
    <button
      v-if="allowReadmission && !card.animal.currentStayId && !hasDeath"
      type="button"
      class="primary return-animal"
      :disabled="saving"
      @click="requestLeave($event.currentTarget as HTMLElement, () => emit('returnAnimal'))"
    >
      Przyjmij ponownie
    </button>
    <div
      role="tablist"
      aria-label="Zakładki karty zwierzęcia"
      class="card-tabs"
      ref="tabBar"
      @keydown="tabKey"
    >
      <button
        v-for="tab in tabs"
        :key="tab.id"
        type="button"
        role="tab"
        :id="tabPrefix + '-tab-' + tab.id"
        :data-tab="tab.id"
        :disabled="saving"
        :aria-controls="tabPrefix + '-panel-' + tab.id"
        :aria-selected="activeTab === tab.id"
        :tabindex="activeTab === tab.id ? 0 : -1"
        @click="tab.id === 'issues' && issueOrigin ? returnToIssues() : activate(tab.id)"
      >
        {{ tab.label }}<template v-if="tab.id === 'issues' && issuesAvailable"> ({{ items.length }})</template>
      </button>
    </div>
    <div
      v-for="tab in tabs"
      :key="tab.id + revision"
      role="tabpanel"
      class="card-tab-panel"
      :id="tabPrefix + '-panel-' + tab.id"
      :aria-labelledby="tabPrefix + '-tab-' + tab.id"
      :hidden="activeTab !== tab.id"
    >
      <template v-if="visitedTabs.has(tab.id)">
        <section v-if="tab.id === 'issues'" class="card-issues">
          <h2 tabindex="-1">Sprawy tego zwierzęcia</h2>
          <WorkList
            v-if="items.length"
            :items="items"
            :current-stay-id="card.animal.currentStayId"
            @open="localIssue"
          />
          <p v-else-if="issuesAvailable">Brak otwartych spraw.</p>
        </section>
        <section v-else-if="tab.id === 'documents'" class="card-documents">
          <h2>Dokumenty zwierzęcia</h2>
          <AnimalPrintActions
            v-for="kind in documentKinds"
            :key="kind + printRevision"
            :kind="kind"
            :animal-id="card.animal.animalId"
            :items="items"
            :active="tab.id === activeTab"
          />
          <template v-if="documentStays.length">
            <h3>Wypisy z wydań i skany</h3>
            <ul>
              <li v-for="release in documentStays" :key="release.id">
                {{ isDocumentedRelease(release) ? 'Wydanie z' : 'Pobyt zakończony' }} {{ dayLabel(release.endedOn) }} · przyjęcie {{ dayLabel(release.admittedOn) }}
                <span v-if="release.retention?.documents"> · Wypisy i skany usunięto.</span>
                <a v-else :href="'#' + documentsId(release.id)" @click.prevent="openDocuments(release.id)">
                  {{ isDocumentedRelease(release) ? 'Pokaż wypis i skany z tego wydania' : 'Pokaż archiwalne wypisy i skany' }}
                </a>
              </li>
            </ul>
          </template>
        </section>
        <template v-else>
          <AnimalProfile
            v-if="tab.id === 'general'"
            :card="card"
            :focus="focus"
            :identity-key="editKey('identity')"
            :description-key="editKey('description')"
            :photo-key="editKey('photo')"
            @changed="emit('changed', $event)"
          />
          <Vaccinations
            v-else
            :key="editKey('vaccination')"
            data-card-editor="vaccination"
            :animal-id="card.animal.animalId"
            :species="card.animal.species"
            :stays="card.stays"
            :data="card.vaccinations"
            :current-day="currentDay"
            :focus-field="focus?.target === 'vaccination' ? focus.field : null"
            :issue="focus?.target === 'vaccination' ? focus : undefined"
            @saved="emit('changed', card.animal.animalId)"
          />
          <CardStaySection
            :title="tab.id === 'general' ? 'Pobyty' : 'Opieka podczas pobytu'"
            :selected-stay="selectedStay"
            :saving="saving"
            :active="tab.id === activeTab"
            :stays="visibleStays"
            :exits="card.exits"
            @select="selectedStay = $event"
          >
            <template #stay-action="{ stay }">
              <a
                v-if="tab.id === 'general' && isDocumentedRelease(stay)"
                class="discharge-shortcut"
                :href="'#' + documentsId(stay.id)"
                :aria-label="'Wypis z tego wydania · ' + dayLabel(stay.endedOn)"
                @click.prevent="openDocuments(stay.id)"
              >Wypis z tego wydania</a>
            </template>
            <template #default="{ stay: s }">
              <template v-if="tab.id === 'general'">
                <p v-if="dateEditors.get(s.id) === 'care'" class="notice">
                  Aby zmienić datę przyjęcia, zakończ edycję kwarantanny lub
                  oznakowania w zakładce „Opieka weterynaryjna”.
                </p>
                <HousingHistory
                 :key="editKey('housingException', s.id)"
                  :stay="s"
                  :current-day="currentDay"
                  :in-foster-home="placementsByStay.get(s.id)?.some(row => !row.returnedOn)"
                  :initial-exception-id="stayTarget(s.id) === 'housingException' ? focus?.field : undefined"
                  @saved="emit('changed', card.animal.animalId)"
                />
                <FosterPlacementPanel
                  :key="s.id + ':' + !!s.retention?.foster"
                  :stay="s"
                  :placements="placementsByStay.get(s.id) ?? []"
                  :active="tab.id === activeTab && selectedStay === s.id"
                  :current-day="currentDay"
                  @saved="emit('changed', card.animal.animalId, $event)"
                  @reload="emit('changed', card.animal.animalId)"
                />
                <StayDetails
                 :key="editKey('housing', s.id)"
                  :stay="s"
                  :focus-target="detailsTarget(s.id)"
                  :date-locked="dateEditors.get(s.id) === 'care'"
                  @date-editing="setDateEditor(s.id, 'admission', $event)"
                  @saved="emit('changed', card.animal.animalId)"
                />
                <StayOutings
                  v-if="card.animal.species === 'dog'"
                  :stay="s"
                  :current-day="currentDay"
                />
                <h4>Dane przekazania</h4>
                <StayHandover
                  :data-card-editor="editorId('handover', s.id)"
                  :key="editKey('handover', s.id) + !!s.retention?.sender"
                  :initially-editing="stayTarget(s.id) === 'handover'"
                  :initial-field="focus?.field"
                  :stay="s"
                  @saved="emit('changed', card.animal.animalId)"
                />
                <StayExit
                  :data-card-editor="editorId('exit', s.id)"
                  :key="editKey('exit', s.id) + !!s.retention?.recipient"
                  :stay="s"
                  :species="card.animal.species"
                  :record="exitsByStay.get(s.id)"
                  :duty="dutiesByStay.get(s.id)"
                  @review-reproduction="openCareField(s, 'reproduction', $event)"
                  :current-day="currentDay"
                  :focus-field="
                    stayTarget(s.id) === 'exit' ? focus?.field : undefined
                  "
                  @saved="emit('changed', card.animal.animalId)"
                />
                <h4 v-if="hasDocumentLink(s)" :id="documentsId(s.id)" tabindex="-1">
                  {{ isDocumentedRelease(s) ? 'Dokumenty wydania z' : 'Archiwalne dokumenty pobytu zakończonego' }} {{ dayLabel(s.endedOn) }}
                </h4>
                <p v-if="s.retention?.documents" class="notice">
                  Archiwalne wypisy i skany z tego pobytu usunięto.
                </p>
                <template
                  v-else-if="
                    card.animal.species === 'dog' || card.animal.species === 'cat'
                  "
                >
                  <PaperDischarge
                    v-if="s.endedOn"
                    :data-card-editor="editorId('paperDischarge', s.id)"
                    :key="editKey('paperDischarge', s.id)"
                    :stay-id="s.id"
                    :ended-on="s.endedOn"
                    :active="tab.id === activeTab && selectedStay === s.id"
                    :open-request="documentVisits.get(s.id)"
                    :archived-only="exitsByStay.get(s.id)?.reason !== 'release'"
                    :open="
                      stayTarget(s.id) === 'paperDischarge' ||
                      (stayTarget(s.id) === 'discharge' &&
                        focus?.field === 'verifyCopy')
                    "
                    :focus-id="
                      stayTarget(s.id) === 'paperDischarge'
                        ? focus?.field
                        : undefined
                    "
                    @saved="emit('changed', card.animal.animalId)"
                  />
                  <DischargePanel
                    :data-card-editor="editorId('discharge', s.id)"
                    :key="editKey('discharge', s.id) + !!s.retention?.sender + !!s.retention?.recipient"
                    :stay-id="s.id"
                    :ended-on="s.endedOn"
                    :active="tab.id === activeTab && selectedStay === s.id"
                    :open-request="documentVisits.get(s.id)"
                    :archived-only="
                      !!s.endedOn && exitsByStay.get(s.id)?.reason !== 'release'
                    "
                    :open="stayTarget(s.id) === 'discharge'"
                    @saved="emit('changed', card.animal.animalId)"
                  />
                </template>
                <RetentionControl
                  v-if="s.endedOn"
                  :stay="s"
                  :active="tab.id === activeTab && selectedStay === s.id"
                  @retired="retired(s.id, $event)"
                />
              </template>
              <template v-else>
                <details
                  class="intake-section vet-section"
                  :data-card-editor="editorId('clinical', s.id)"
                  :key="editKey('clinical', s.id)"
                  :open="
                    stayTarget(s.id) === 'clinical' ||
                    stayTarget(s.id) === 'reproduction'
                  "
                >
                  <summary>
                    Badania, leczenie i zabiegi
                    <small>Odrobaczanie, kastracja, kontrole</small>
                  </summary>
                  <ClinicalPanel
                    :stay="s"
                    :entries="card.clinical ?? []"
                    :duty="dutiesByStay.get(s.id)"
                    :reproduction-field="
                      stayTarget(s.id) === 'reproduction'
                        ? focus?.field
                        : undefined
                    "
                    @sex="openCareField(s, 'description', 'sex')"
                    :current-day="currentDay"
                    :focus-entry="
                      stayTarget(s.id) === 'clinical' ? focus?.field : undefined
                    "
                    @saved="emit('changed', card.animal.animalId)"
                  />
                </details>
                <details
                  v-if="card.animal.species !== 'other'"
                  class="intake-section vet-section"
                  :data-card-editor="editorId('chip', s.id)"
                  :key="editKey('chip', s.id)"
                  :open="
                    !!careTarget(s.id) || stayTarget(s.id) === 'chipSubmission'
                  "
                >
                  <summary>Kwarantanna i oznakowanie</summary>
                  <p v-if="dateEditors.get(s.id) === 'admission'" class="notice">
                    Aby edytować kwarantannę lub oznakowanie, zakończ zmianę daty
                    przyjęcia w zakładce „Dane i pobyty”.
                  </p>
                  <CarePanel
                    :stay="s"
                    :animal-chip="card.animal.chip"
                    :duty="dutiesByStay.get(s.id)"
                    :focus-submission="stayTarget(s.id) === 'chipSubmission'"
                    :current-day="currentDay"
                    :focus-target="careTarget(s.id)"
                    :date-editing="dateEditors.get(s.id) === 'admission'"
                    @editing-care="setDateEditor(s.id, 'care', $event)"
                    :focus-field="
                      focus?.stayId === s.id
                        ? (focus.field ?? undefined)
                        : undefined
                    "
                    @saved="emit('changed', card.animal.animalId)"
                  />
                </details>
                <details
                  class="intake-section vet-section"
                  :data-card-editor="editorId('health', s.id)"
                  :key="editKey('health', s.id)"
                  :open="stayTarget(s.id) === 'health'"
                >
                  <summary>Masa ciała i kondycja</summary>
                  <HealthPanel
                    :stay="s"
                    :entries="card.health ?? []"
                    :species="card.animal.species"
                    :current-day="currentDay"
                    :focus-kind="
                      stayTarget(s.id) === 'health' &&
                      (focus?.field === 'weight' || focus?.field === 'assessment')
                        ? focus.field
                        : undefined
                    "
                    :focus-year="
                      stayTarget(s.id) === 'health' ? focus?.year : undefined
                    "
                    @saved="emit('changed', card.animal.animalId)"
                  />
                </details>
              </template>
            </template>
          </CardStaySection>
        </template>
      </template>
    </div>
    <ConfirmDialog
      v-if="pending"
      title="Porzucić niezapisane zmiany w karcie?"
      keep-label="Wróć do wpisywania"
      confirm-label="Porzuć zmiany"
      @cancel="keepEditing"
      @confirm="discard"
    />
  </article>
</template>
<style scoped>
.card-context {
  position: sticky;
  top: 0;
  z-index: 2;
  max-height: 25vh;
  overflow: auto;
  overflow-wrap: anywhere;
  background: var(--paper);
  border-bottom: 1px solid var(--line);
  padding: .5rem 0;
  margin-bottom: .75rem;
}
.card-context-identity {
  display: flex;
  align-items: baseline;
  flex-wrap: wrap;
  gap: .15rem .65rem;
}
.card-context h1 {
  margin: 0;
  font-size: clamp(1.3rem, 3vw, 1.8rem);
}
.card-documents li {
  margin-block: .75rem;
}
.card-documents li a {
  display: inline-flex;
  align-items: center;
  min-height: 2.75rem;
  color: var(--burgundy);
}
.selected-period {
  display: block;
  color: var(--muted);
  font-size: .9rem;
}
.card-detail :deep(:is(a, button, input, select, textarea, summary, [tabindex])) {
  scroll-margin-block-start: calc(25vh + .5rem);
}
@media (max-height: 430px) {
  .card-context {
    display: flex;
    flex-direction: column;
    padding-block: .25rem;
  }
  .selected-period {
    order: -1;
    color: var(--ink);
  }
}
.return-animal {
  margin-bottom: .75rem;
}
</style>
