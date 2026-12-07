<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue'
import AdmissionForm from './registry/AdmissionForm.vue'
import AnimalCard from './registry/AnimalCard.vue'
import { applyFosterChange, type FosterChange } from './registry/foster'
import OutingsView from './registry/OutingsView.vue'
import DataTransfer from './registry/DataTransfer.vue'
import RegistryRecovery from './registry/RegistryRecovery.vue'
import IssuerSettings from './registry/IssuerSettings.vue'
import WorkList from './registry/WorkList.vue'
import AnimalWorkGroups from './registry/AnimalWorkGroups.vue'
import {
  registry,
  errorMessage,
  workAnimalLabel,
  stayStatusLabel,
  today,
  type Card,
  type WorkItem,
  type AnimalRow,
} from './registry/api'
type Department = 'list' | 'work' | 'outings' | 'settings'
type Page = Department | 'admit' | 'card' | 'issuer' | 'transfer'
const page = ref<Page>('list')
const sourceList = ref<'list' | 'work'>('list')
const departments = [
  { id: 'list', label: 'Kartoteka' },
  { id: 'work', label: 'Sprawy placówki' },
  { id: 'outings', label: 'Spacery i wybieg' },
  { id: 'settings', label: 'Ustawienia' },
] as const
const department = computed<Department>(() => {
  if (page.value === 'card')
    return viewingFromAdmission.value ? 'list' : sourceList.value
  if (page.value === 'admit') return 'list'
  if (page.value === 'issuer' || page.value === 'transfer') return 'settings'
  return page.value
})
const all = ref<AnimalRow[]>([])
const matches = ref<AnimalRow[]>([])
const card = ref<Card>()
const returning = ref<AnimalRow>()
const query = ref('')
const stayStatus = ref<'all' | 'present'>('all')
const photosOnly = ref(false)
const restricted = computed(
  () => stayStatus.value !== 'all' || photosOnly.value,
)
const workMode = ref<'gaps' | 'deadlines'>('gaps')
const listError = ref('')
const startupError = ref('')
const recoveryVisible = computed(
  () => page.value === 'list' && !!startupError.value,
)
const loading = ref(true)
const work = ref<WorkItem[]>([])
const expandedAnimals = ref(new Set<string>())
const currentDay = ref(today())
const outingsBusy = ref(false)
const transferBusy = ref(false)
const issuerBusy = ref(false)
const cardBusy = ref(false)
const outingsVisited = ref(false)
const issuer = ref<InstanceType<typeof IssuerSettings>>()
const animalCard = ref<InstanceType<typeof AnimalCard>>()
const navigationBusy = computed(
  () =>
    cardBusy.value ||
    admissionBusy.value ||
    issuerBusy.value ||
    transferBusy.value ||
    outingsBusy.value,
)
const workError = ref('')
const workLoading = ref(true)
type CardFocus = Pick<WorkItem, 'stayId' | 'target' | 'field' | 'year'> &
  Partial<Pick<WorkItem, 'kind' | 'label' | 'dueOn'>>
const cardFailure = ref<{
  id: string
  issue?: CardFocus
  message: string
  preview: boolean
}>()
const retryCardButton = ref<HTMLButtonElement>()
const listHeading = ref<HTMLElement>()
const emptyHeading = ref<HTMLElement>()
const search = ref<HTMLInputElement>()
const admission = ref<InstanceType<typeof AdmissionForm>>()
const admissionBusy = ref(false)
const selectedAnimal = ref<AnimalRow>()
const viewingFromAdmission = ref(false)
const focus = ref<CardFocus>()
const pageHeading = ref<HTMLHeadingElement>()
const savedAnimalId = ref<string>()
const focusSerial = ref(0)
const polishPlural = new Intl.PluralRules('pl')
const countForms = {
  cards: ['karta', 'karty', 'kart'],
  tasks: ['sprawa', 'sprawy', 'spraw'],
  dates: ['termin', 'terminy', 'terminów'],
}
function countLabel(count: number, unit: keyof typeof countForms) {
  const plural = polishPlural.select(count)
  return (
    count +
    ' ' +
    countForms[unit][plural === 'one' ? 0 : plural === 'few' ? 1 : 2]
  )
}
const gaps = computed(() => work.value.filter((i) => i.kind === 'gap'))
const deadlines = computed(() => work.value.filter((i) => i.kind !== 'gap'))
const cardWork = computed(() =>
  work.value.filter((i) => i.animalId === card.value?.animal.animalId),
)
let workRevision = 0
async function refreshWork() {
  if (startupError.value) return
  currentDay.value = today()
  const token = ++workRevision
  workLoading.value = true
  try {
    const list = await registry.worklist()
    if (token === workRevision) {
      work.value = list
      const pendingAnimals = new Set(gaps.value.map((item) => item.animalId))
      for (const id of expandedAnimals.value) {
        if (!pendingAnimals.has(id)) expandedAnimals.value.delete(id)
      }
      workError.value = ''
    }
  } catch (e) {
    if (token === workRevision) workError.value = errorMessage(e)
  } finally {
    if (token === workRevision) workLoading.value = false
  }
}
let midnight: ReturnType<typeof setTimeout>
function scheduleMidnight() {
  const now = new Date()
  const next = new Date(now.getFullYear(), now.getMonth(), now.getDate() + 1)
  midnight = setTimeout(
    () => {
      void refreshWork()
      scheduleMidnight()
    },
    next.getTime() - now.getTime() + 50,
  )
}
function refreshOnFocus() {
  if (!document.hidden) void refreshWork()
}
let revision = 0,
  navigation = 0
const visible = computed(() =>
  matches.value.filter(
    (row) =>
      (stayStatus.value === 'all' || !!row.currentStayId) &&
      (!photosOnly.value || !!row.missingPhoto),
  ),
)
let searchTimer: ReturnType<typeof setTimeout>
let allLoaded = false
async function refresh(searchOnly = false) {
  clearTimeout(searchTimer)
  const token = ++revision
  const q = query.value.trim()
  loading.value = true
  listError.value = ''
  try {
    const rows = searchOnly && allLoaded ? all.value : await registry.list()
    const found = q ? await registry.list(q) : rows
    if (token === revision) {
      allLoaded = true
      startupError.value = ''
      all.value = rows
      matches.value = found
    }
  } catch (e) {
    if (token === revision) {
      listError.value = errorMessage(e)
      if (!allLoaded) startupError.value = listError.value
    }
  } finally {
    if (token === revision) loading.value = false
  }
}
async function openRegistry() {
  await refresh()
  if (!startupError.value) await refreshWork()
}
interface ListPosition {
  keys: string[]
  index: number
  top: number
  left: number
  page: Page
  mode: string
  photos: boolean
  query: string
}
let position: ListPosition | undefined

function rememberListPosition(event: MouseEvent) {
  if (
    (page.value !== 'list' && page.value !== 'work') ||
    !(event.target instanceof Element)
  )
    return
  const opener = event.target.closest<HTMLElement>('[data-list-key]')
  if (!opener) return
  const results = opener.closest('[data-results]')
  const keys = results
    ? Array.from(
        results.querySelectorAll<HTMLElement>('[data-list-key]'),
        (el) => el.dataset.listKey!,
      )
    : [opener.dataset.listKey!]
  position = {
    keys,
    index: keys.indexOf(opener.dataset.listKey!),
    top: window.scrollY,
    left: window.scrollX,
    page: page.value,
    mode: page.value === 'work' ? workMode.value : stayStatus.value,
    photos: photosOnly.value,
    query: query.value,
  }
}

async function restoreListPosition(
  origin?: ListPosition,
  trigger?: HTMLElement,
) {
  const focusIsFree = () =>
    !document.activeElement ||
    document.activeElement === document.body ||
    document.activeElement === trigger
  if (!focusIsFree()) return
  const list = listHeading.value?.closest('main')
  if (!list) return
  const fallback = emptyHeading.value ?? listHeading.value
  if (
    !origin ||
    origin.page !== page.value ||
    origin.mode !==
      (page.value === 'work' ? workMode.value : stayStatus.value) ||
    origin.photos !== photosOnly.value ||
    origin.query !== query.value
  ) {
    fallback?.focus()
    return
  }
  const buttons = new Map(
    Array.from(
      list.parentElement!.querySelectorAll<HTMLElement>('[data-list-key]'),
      (el) => [el.dataset.listKey!, el] as const,
    ),
  )
  const order = origin.keys
    .slice(origin.index)
    .concat(origin.keys.slice(0, origin.index).reverse())
  let target =
    order.map((key) => buttons.get(key)).find(Boolean) ??
    list.querySelector<HTMLElement>('[data-results] [data-list-key]') ??
    fallback
  const groupId = target?.dataset.workGroup
  if (target && groupId) {
    expandedAnimals.value.add(groupId)
    await nextTick()
    if (!target.isConnected || !focusIsFree()) return
    target =
      target.parentElement?.querySelector<HTMLElement>('.work-items button') ??
      target
  }
  if (window.scrollY !== origin.top || window.scrollX !== origin.left) {
    window.scrollTo(origin.left, origin.top)
  }
  if (target) {
    target.focus({ preventScroll: true })
    const bounds = target.getBoundingClientRect()
    if (bounds.top < 0 || bounds.bottom > window.innerHeight) {
      target.scrollIntoView({ block: 'nearest' })
    }
  }
}

function resetNavigation() {
  cardFailure.value = undefined
  return ++navigation
}

async function openCard(id: string, issue?: CardFocus, preview = false) {
  const token = resetNavigation()
  try {
    const next = await registry.card(id)
    if (token !== navigation) return
    const entering = card.value?.animal.animalId !== id || page.value !== 'card'
    card.value = next
    if (issue || entering) {
      focus.value = issue
      focusSerial.value++
    }
    if (page.value === 'admit') viewingFromAdmission.value = preview
    if (page.value === 'list' || page.value === 'work')
      sourceList.value = page.value
    page.value = 'card'
    if (entering && !issue) {
      await nextTick()
      if (token === navigation) animalCard.value?.focusHeading?.()
    }
  } catch (e) {
    if (token !== navigation) return
    cardFailure.value = { id, issue, preview, message: errorMessage(e) }
    await nextTick()
    if (token === navigation) retryCardButton.value?.focus()
  }
}
function editIssue(issue: WorkItem) {
  savedAnimalId.value = undefined
  void openCard(issue.animalId, issue)
}
async function changed(id: string, fosterChange?: FosterChange) {
  if (fosterChange && card.value?.animal.animalId === id)
    card.value = applyFosterChange(card.value, fosterChange)
  savedAnimalId.value = undefined
  await Promise.all([openCard(id), refreshWork()])
}
async function back(
  destination: 'list' | 'work' = sourceList.value,
  trigger?: HTMLElement,
) {
  savedAnimalId.value = undefined
  const token = resetNavigation()
  const origin = position
  viewingFromAdmission.value = false
  page.value = destination
  returning.value = undefined
  await Promise.all([refresh(), refreshWork()])
  await nextTick()
  if (token === navigation && page.value === destination)
    await restoreListPosition(origin, trigger)
}
function afterImport() {
  resetNavigation()
  position = undefined
  card.value = undefined
  returning.value = undefined
  focus.value = undefined
  savedAnimalId.value = undefined
  query.value = ''
  stayStatus.value = 'all'
  photosOnly.value = false
  workMode.value = 'gaps'
  outingsVisited.value = false
  allLoaded = false
  expandedAnimals.value.clear()
  all.value = []
  matches.value = []
  work.value = []
  void refresh()
  void refreshWork()
}
function showPage(destination: Department | 'issuer' | 'transfer') {
  resetNavigation()
  savedAnimalId.value = undefined
  viewingFromAdmission.value = false
  returning.value = undefined
  if (destination === 'outings') outingsVisited.value = true
  page.value = destination
  if (destination === 'list' || destination === 'work') {
    sourceList.value = destination
    void refresh()
    void refreshWork()
  }
  void nextTick(() => (listHeading.value ?? pageHeading.value)?.focus())
}
function guardLeave(trigger: HTMLElement | null, proceed: () => void) {
  if (navigationBusy.value) return
  if (page.value === 'issuer') issuer.value?.requestLeave(trigger, proceed)
  else if (page.value === 'admit')
    admission.value?.requestLeave(trigger, proceed)
  else if (page.value === 'card' && animalCard.value?.requestLeave)
    animalCard.value.requestLeave(trigger, proceed)
  else proceed()
}
function navigate(
  destination: Department | 'issuer' | 'transfer',
  event: MouseEvent,
) {
  if (page.value === destination) return
  const trigger = event.currentTarget as HTMLElement
  guardLeave(trigger, () => {
    if (page.value === 'card' && viewingFromAdmission.value) {
      // The preview has a second owner: the admission draft that opened it.
      leaveFormOrCard()
      void nextTick(() =>
        admission.value?.requestLeave(trigger, () => showPage(destination)),
      )
    } else if (page.value === 'card' && destination === sourceList.value) {
      void back(destination, trigger)
    } else showPage(destination)
  })
}
function start(animal?: AnimalRow) {
  savedAnimalId.value = undefined
  resetNavigation()
  if (page.value === 'list') sourceList.value = 'list'
  returning.value = animal
  selectedAnimal.value = animal
  viewingFromAdmission.value = false
  admissionBusy.value = false
  page.value = 'admit'
  void nextTick(() => pageHeading.value?.focus())
}
async function saved(id: string) {
  // A committed admission must never offer the form for a second submission.
  void back('list')
  savedAnimalId.value = id
  await openCard(id)
}
function leaveFormOrCard() {
  if (page.value === 'card' && viewingFromAdmission.value) {
    resetNavigation()
    viewingFromAdmission.value = false
    page.value = 'admit'
    void nextTick(() => admission.value?.focusAfterCard())
  } else if (page.value === 'admit' && returning.value && card.value) {
    resetNavigation()
    page.value = 'card'
    returning.value = undefined
    void nextTick(() => animalCard.value?.focusHeading?.())
  } else void back()
}
function handleBack(event: MouseEvent) {
  guardLeave(event.currentTarget as HTMLElement, leaveFormOrCard)
}
const backLabel = computed(() => {
  if (page.value === 'card' && viewingFromAdmission.value)
    return 'Wróć do przyjęcia'
  if (page.value === 'admit' && returning.value) {
    return (
      'Karta zwierzęcia · ' +
      (returning.value.name ||
        returning.value.registryNumber ||
        returning.value.speciesLabel)
    )
  }
  if (sourceList.value === 'work')
    return (
      'Sprawy placówki · ' +
      (workMode.value === 'gaps' ? 'Do uzupełnienia' : 'Terminy')
    )
  return 'Kartoteka'
})
function clearSearch() {
  query.value = ''
  search.value?.focus()
}
function searchAll() {
  stayStatus.value = 'all'
  photosOnly.value = false
  search.value?.focus()
}
watch(
  [stayStatus, photosOnly, workMode, query],
  () => {
    if (page.value === 'list' || page.value === 'work') resetNavigation()
  },
  { flush: 'sync' },
)
watch(
  query,
  () => {
    ++revision
    clearTimeout(searchTimer)
    listError.value = ''
    loading.value = true
    if (!query.value.trim()) void refresh(true)
    else searchTimer = setTimeout(() => void refresh(true), 200)
  },
  { flush: 'sync' },
)
onMounted(() => {
  void openRegistry()
  scheduleMidnight()
  window.addEventListener('focus', refreshOnFocus)
  document.addEventListener('visibilitychange', refreshOnFocus)
})
onUnmounted(() => {
  clearTimeout(searchTimer)
  clearTimeout(midnight)
  window.removeEventListener('focus', refreshOnFocus)
  document.removeEventListener('visibilitychange', refreshOnFocus)
})
</script>
<template>
  <header class="appbar">
    <div class="frame brand">
      <div class="product-name">
        <img src="/brand/schronisko.svg" alt="schronisko.io" /><span
          >Ewidencja schroniska</span
        >
      </div>
    </div>
    <nav class="frame department-nav" aria-label="Działy ewidencji">
      <button
        v-for="item in departments"
        :key="item.id"
        :data-test="'open-' + item.id"
        :aria-current="department === item.id ? 'page' : undefined"
        :disabled="navigationBusy || recoveryVisible"
        type="button"
        @click="navigate(item.id, $event)"
      >
        {{ item.label }}
      </button>
    </nav>
  </header>
  <main class="frame" @click.capture="rememberListPosition">
    <p
      v-if="savedAnimalId && page === 'list'"
      class="save-notice"
      role="status"
    >
      Przyjęcie zapisane.
    </p>
    <div v-if="cardFailure" class="card-error" role="alert">
      <p>Nie udało się otworzyć karty. {{ cardFailure.message }}</p>
      <button
        ref="retryCardButton"
        @click="
          openCard(cardFailure.id, cardFailure.issue, cardFailure.preview)
        "
      >
        Ponów otwarcie karty
      </button>
    </div>
    <RegistryRecovery
      v-if="recoveryVisible"
      :message="startupError"
      :loading="loading"
      @retry="openRegistry"
    />
    <template v-else-if="page === 'list'">
      <div class="heading">
        <h1 ref="listHeading" tabindex="-1">Kartoteka</h1>
        <button
          data-test="new"
          data-list-key="admit"
          class="primary"
          @click="start()"
        >
          Przyjmij zwierzę
        </button>
      </div>
      <section
        class="register animal-register"
        data-results
        aria-label="Wyszukiwanie i lista zwierząt"
      >
        <form
          class="registry-search"
          role="search"
          @submit.prevent="refresh(true)"
        >
          <div class="search-term">
            <label for="search">Szukaj w kartotece</label>
            <input
              ref="search"
              id="search"
              v-model="query"
              type="search"
              placeholder="Numer ewidencyjny, czip, imię lub gatunek"
            />
          </div>
          <label
            >Status pobytu
            <select v-model="stayStatus" data-test="stay-status">
              <option value="all">Wszystkie karty</option>
              <option value="present">Bieżące pobyty</option>
            </select>
          </label>
          <label class="photo-filter">
            <input
              type="checkbox"
              v-model="photosOnly"
              data-test="missing-filter"
            />
            Tylko bez zdjęcia
          </label>
        </form>
        <p v-if="!loading && !listError" class="result-count" role="status">
          Wyniki · {{ countLabel(visible.length, 'cards') }}
        </p>
        <p v-if="loading" class="empty" role="status">Wczytywanie kartoteki…</p>
        <div v-else-if="listError" role="alert">
          <p>Nie udało się wczytać kartoteki. {{ listError }}</p>
          <button @click="refresh()">Ponów odczyt kartoteki</button>
        </div>
        <div v-else-if="!visible.length" class="empty">
          <h2 ref="emptyHeading" tabindex="-1">
            {{
              restricted
                ? 'Brak kart spełniających wybrane warunki'
                : query.trim()
                  ? 'Brak wyników we wszystkich kartach'
                  : 'Kartoteka jest pusta'
            }}
          </h2>
          <p v-if="query.trim()">Sprawdź numer, czip lub pisownię imienia.</p>
          <p v-else-if="!restricted">
            Wybierz „Przyjmij zwierzę”, aby założyć pierwszą kartę.
          </p>
          <div v-if="query.trim() || restricted" class="empty-actions">
            <button v-if="restricted" data-test="search-all" @click="searchAll">
              Szukaj we wszystkich kartach
            </button>
            <button
              v-if="query.trim()"
              data-test="clear-search"
              @click="clearSearch"
            >
              Wyczyść wyszukiwanie
            </button>
          </div>
        </div>
        <table v-else>
          <thead>
            <tr>
              <th>Zwierzę</th>
              <th>Gatunek</th>
              <th>Nr ewidencyjny</th>
              <th>Status pobytu</th>
              <th>Fotografia</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="row in visible" :key="row.animalId">
              <td data-column="Zwierzę">
                <button
                  class="text-button"
                  :data-list-key="'animal:' + row.animalId"
                  :aria-label="workAnimalLabel(row.animalId, row)"
                  @click="openCard(row.animalId)"
                >
                  {{ row.name || row.registryNumber || row.speciesLabel }}
                </button>
                <small class="card-reference" v-if="!row.registryNumber"
                  >Karta {{ row.animalId.slice(0, 8) }}</small
                >
              </td>
              <td data-column="Gatunek">{{ row.speciesLabel }}</td>
              <td data-column="Nr ewidencyjny">
                {{ row.registryNumber || 'Brak numeru' }}
              </td>
              <td data-column="Status pobytu">
                <span
                  class="stay-status"
                  :class="{ present: row.currentStayId }"
                  >{{ stayStatusLabel(row) }}</span
                >
              </td>
              <td data-column="Fotografia">
                <div v-if="row.missingPhoto" class="photo-link">
                  <span>Brak zdjęcia</span>
                  <button
                    data-test="open-missing"
                    :data-list-key="'photo:' + row.animalId"
                    class="text-button"
                    @click="
                      openCard(row.animalId, {
                        stayId: row.missingPhoto.stayId,
                        target: 'photo',
                        field: 'photo',
                      })
                    "
                  >
                    Zdjęcie w karcie
                  </button>
                </div>
                <span v-else>Dodana</span>
              </td>
            </tr>
          </tbody>
        </table>
      </section>
    </template>
    <template v-else-if="page === 'work'">
      <div class="heading">
        <h1 ref="listHeading" tabindex="-1">Sprawy placówki</h1>
      </div>
      <div class="section-nav" role="group" aria-label="Rodzaj spraw">
        <button
          data-test="work-gaps"
          :aria-pressed="workMode === 'gaps'"
          @click="workMode = 'gaps'"
        >
          Do uzupełnienia
          <span>{{
            workLoading || workError ? '…' : countLabel(gaps.length, 'tasks')
          }}</span>
        </button>
        <button
          data-test="work-deadlines"
          :aria-pressed="workMode === 'deadlines'"
          @click="workMode = 'deadlines'"
        >
          Terminy
          <span>{{
            workLoading || workError
              ? '…'
              : countLabel(deadlines.length, 'dates')
          }}</span>
        </button>
      </div>
      <section class="register" data-results aria-live="polite">
        <div class="tools">
          <h2>
            {{
              workMode === 'gaps'
                ? 'Do uzupełnienia'
                : 'Terminy zaległe i na najbliższe 7 dni'
            }}
          </h2>
        </div>
        <p v-if="workLoading && !work.length" class="empty">
          Wczytywanie spraw…
        </p>
        <template v-else-if="!workError">
          <AnimalWorkGroups
            v-if="workMode === 'gaps' && gaps.length"
            v-model:expanded="expandedAnimals"
            :items="gaps"
            :animals="all"
            @open="editIssue"
          />
          <WorkList
            v-else-if="workMode === 'deadlines' && deadlines.length"
            :items="deadlines"
            :animals="all"
            @open="editIssue"
          />
          <h3 v-else ref="emptyHeading" tabindex="-1" class="empty">
            {{
              workMode === 'gaps'
                ? 'Brak spraw do uzupełnienia.'
                : 'Brak zaległych terminów i terminów na najbliższe 7 dni.'
            }}
          </h3>
        </template>
      </section>
    </template>
    <template v-else-if="page === 'settings'">
      <div class="heading">
        <h1 ref="pageHeading" tabindex="-1">Ustawienia</h1>
      </div>
      <ul class="settings-menu">
        <li>
          <button
            type="button"
            class="text-button"
            data-test="open-transfer"
            @click="navigate('transfer', $event)"
          >
            Kopia i przenoszenie danych
          </button>
          <p>Zapisz kopię całej ewidencji lub wczytaj ją z pliku ZIP.</p>
        </li>
        <li>
          <button
            type="button"
            class="text-button issuer-link"
            @click="navigate('issuer', $event)"
          >
            Dane placówki na dokumentach
          </button>
          <p>
            Nazwa placówki pojawia się na wydrukach kart i wypisach dla
            odbiorców. Dane adresowe trafiają na wypisy.
          </p>
        </li>
      </ul>
    </template>
    <template v-else-if="page === 'issuer' || page === 'transfer'">
      <button
        type="button"
        class="back"
        :disabled="navigationBusy"
        @click="navigate('settings', $event)"
      >
        ← Ustawienia
      </button>
      <h1 ref="pageHeading" tabindex="-1">
        {{
          page === 'transfer'
            ? 'Kopia i przenoszenie danych'
            : 'Dane placówki na dokumentach'
        }}
      </h1>
      <DataTransfer
        v-if="page === 'transfer'"
        @busy="transferBusy = $event"
        @imported="afterImport"
      />
      <IssuerSettings v-else ref="issuer" @busy="issuerBusy = $event" />
    </template>
    <div v-else-if="page === 'outings'" class="heading">
      <h1 ref="pageHeading" tabindex="-1">Spacery i wybieg</h1>
    </div>
    <template v-else>
      <button
        data-test="back"
        type="button"
        class="back"
        :disabled="navigationBusy"
        @click="handleBack"
      >
        ← {{ backLabel }}
      </button>
      <h1 v-if="page === 'admit'" ref="pageHeading" tabindex="-1">
        {{ selectedAnimal ? 'Kolejny pobyt' : 'Przyjęcie zwierzęcia' }}
      </h1>
      <p
        v-if="
          page === 'card' &&
          savedAnimalId &&
          savedAnimalId === card?.animal.animalId
        "
        class="save-notice"
        role="status"
      >
        Przyjęcie zapisane.
      </p>
      <div
        v-if="page === 'admit' || viewingFromAdmission"
        v-show="page === 'admit'"
      >
        <AdmissionForm
          ref="admission"
          :animal="returning"
          @selected-animal="selectedAnimal = $event"
          @open-existing="openCard($event, undefined, true)"
          @dismiss-preview="resetNavigation"
          @busy="admissionBusy = $event"
          @saved="saved"
          @cancel="leaveFormOrCard"
        />
      </div>
      <AnimalCard
        v-if="card && (page === 'card' || (page === 'admit' && returning))"
        v-show="page === 'card'"
        ref="animalCard"
        :issues-available="!workError && !workLoading"
        :allow-readmission="!viewingFromAdmission"
        :key="card.animal.animalId"
        :card="card"
        :current-day="currentDay"
        :focus="focus"
        :focus-serial="focusSerial"
        :items="cardWork"
        @busy="cardBusy = $event"
        @changed="changed"
        @return-animal="start(card.animal)"
      />
    </template>
    <div v-if="outingsVisited" v-show="page === 'outings'">
      <OutingsView
        :current-day="currentDay"
        :active="page === 'outings'"
        @busy="outingsBusy = $event"
      />
    </div>
    <p v-if="workError && (page === 'work' || page === 'card')" role="alert">
      Nie udało się wczytać listy spraw. {{ workError }}
      <button @click="refreshWork">Ponów odczyt listy</button>
    </p>
  </main>
</template>
