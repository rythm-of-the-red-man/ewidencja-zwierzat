<script setup lang="ts">
import { reportCardSave } from './cardEdits'
import { computed, inject, nextTick, onMounted, ref, watch } from 'vue'
import { createRequestId, dayLabel, errorMessage, today, type Stay } from './api'
import { helpSpecies } from './fieldHelp'
import {
  readHousing,
  saveHousing,
  type HousingEntry,
  type HousingTimeline,
} from './housing'

const props = defineProps<{
  stay: Stay
  initialExceptionId?: string | null
  currentDay?: string
  inFosterHome?: boolean
}>()
const emit = defineEmits<{ saved: [] }>()
const species = inject(helpSpecies, ref('' as const))
const data = ref<HousingTimeline>()
const pendingException = ref(props.initialExceptionId)
const open = ref(!!pendingException.value)
const moveDate = ref<HTMLInputElement>()
let focusNewMove = false
const approvalInput = ref<HTMLInputElement>()
const endInput = ref<HTMLInputElement>()
const loadError = ref('')
const saveError = ref('')
const busy = ref(false)
const notice = ref('')
const draft = ref<HousingEntry>()
const original = ref<HousingEntry>()
const cancelling = ref(false)
const referenceDay = computed(() => props.currentDay ?? today())
const lastDay = computed(() => props.stay.endedOn || referenceDay.value)
function needsFollowup(entry: HousingEntry) {
  return (
    !props.stay.endedOn &&
    !entry.end &&
    !!entry.approvedUntil &&
    entry.approvedUntil < referenceDay.value
  )
}
const hasAudit = computed(
  () =>
    data.value &&
    (data.value.corrections.length || data.value.revisions.length),
)
let request = 0
const loading = ref(false)
async function refresh() {
  const ticket = ++request
  loading.value = true
  loadError.value = ''
  try {
    const result = await readHousing(props.stay.id)
    if (ticket !== request) return
    data.value = result
    if (pendingException.value) {
      const entry = result.entries.find(
        (e) => e.id === pendingException.value && e.kind === 'exception',
      )
      pendingException.value = null
      if (
        entry &&
        (!entry.approvedUntil ||
          (props.stay.endedOn && !entry.end) ||
          needsFollowup(entry))
      ) {
        edit('exception', entry)
        await nextTick()
        const focus = entry.approvedUntil ? endInput : approvalInput
        focus.value?.focus()
      } else {
        notice.value =
          'Ta sprawa dotycząca okresu odstępstwa jest już zamknięta.'
      }
    }
  } catch (error) {
    if (ticket === request) loadError.value = errorMessage(error)
  } finally {
    if (ticket === request) loading.value = false
  }
}
onMounted(() => {
  if (open.value && !loading.value) void refresh()
})
function onToggle(event: Event) {
  open.value = (event.currentTarget as HTMLDetailsElement).open
  if (open.value && !data.value && !loading.value) void refresh()
}
watch(
  [
    () => props.stay.id,
    () => props.stay.baselineHousing,
    () => props.stay.endedOn,
  ],
  ([id], [previousId]) => {
    if (id !== previousId) {
      request++
      data.value = undefined
      loading.value = false
      loadError.value = ''
      closeEditor()
      notice.value = ''
    }
    if (open.value) void refresh()
  },
)
function startMove() {
  if (props.stay.endedOn || draft.value || busy.value) return
  open.value = true
  focusNewMove = true
  edit('move')
  if (!data.value && !loading.value) void refresh()
}
watch(moveDate, (field) => {
  if (field && focusNewMove) {
    focusNewMove = false
    if (!field.closest('[hidden]')) field.focus()
  }
}, { flush: 'post' })
function reload() {
  closeEditor()
  void refresh()
}
function closeEditor() {
  draft.value = undefined
  original.value = undefined
  cancelling.value = false
  saveError.value = ''
}
function edit(kind: HousingEntry['kind'], entry?: HousingEntry) {
  closeEditor()
  notice.value = ''
  original.value = entry
  draft.value = entry
    ? { ...entry }
    : {
        id: createRequestId(),
        revision: 0,
        kind,
        day: lastDay.value,
        end: null,
        approvedUntil: null,
        place: null,
        reason: null,
        vetApproved: false,
        voided: false,
      }
}
async function save(input: HousingEntry) {
  if (busy.value) return
  busy.value = true
  saveError.value = ''
  try {
    await saveHousing(props.stay.id, {
      ...input,
      end: input.end || null,
      approvedUntil: input.approvedUntil || null,
      place: input.place?.trim() || null,
      reason: input.reason?.trim() || null,
    })
    closeEditor()
    notice.value = input.voided ? 'Unieważniono wpis.' : 'Zapisano wpis.'
    await refresh()
    emit('saved')
  } catch (error) {
    saveError.value = errorMessage(error)
  } finally {
    busy.value = false
  }
}
function period(entry: HousingEntry) {
  if (entry.end) return `${dayLabel(entry.day)} – ${dayLabel(entry.end)}`
  const end = props.stay.endedOn
  return `Od ${dayLabel(entry.day)} · koniec nieodnotowany${end ? ', pobyt zakończony ' + dayLabel(end) : ''}`
}
function recorded(timestamp: string) {
  return new Date(timestamp).toLocaleString('pl-PL')
}
reportCardSave(busy)
</script>
<template>
  <dl>
    <dt>{{ inFosterHome ? 'Ostatnie miejsce w schronisku' : stay.endedOn ? 'Ostatnie miejsce pobytu' : 'Aktualne miejsce pobytu' }}</dt>
    <dd>
      {{ stay.housing || 'Brak wpisu' }}
      <button
        v-if="!stay.endedOn"
        type="button"
        class="field-action"
        :disabled="!!draft || busy"
        data-test="register-move"
        @click="startMove"
      >{{ inFosterHome ? 'Zarejestruj przeniesienie w schronisku' : 'Zarejestruj przeniesienie' }}</button>
    </dd>
  </dl>
  <details class="intake-section" :data-card-editor="'housingException/' + stay.id" :open="open" @toggle="onToggle">
    <summary>
      Historia zakwaterowania
      <small
        >Przeniesienia i korekty{{
          species === 'other' ? '' : ', odstępstwa za zgodą lekarza'
        }}</small
      >
    </summary>
    <p v-if="loading && !data" role="status">Wczytywanie zakwaterowania…</p>
    <p v-if="loadError" role="alert">
      {{ loadError }}
      <button type="button" @click="refresh">Ponów odczyt</button>
    </p>
    <template v-if="data">
      <h4>Przeniesienia</h4>
      <p v-if="!data.entries.some((e) => e.kind === 'move')">
        Brak datowanych przeniesień.
      </p>
      <ul v-else>
        <li
          v-for="entry in data.entries.filter((e) => e.kind === 'move')"
          :key="entry.id"
        >
          {{ dayLabel(entry.day) }} · {{ entry.place }}
          <button
            v-if="!draft && !cancelling"
            type="button"
            class="text-button"
            @click="edit('move', entry)"
          >
            Popraw przeniesienie
          </button>
        </li>
      </ul>
      <button v-if="stay.endedOn && !draft && !cancelling" type="button" @click="edit('move')">
        Dodaj przeniesienie
      </button>
      <template v-if="species === 'dog' || species === 'cat'">
        <h4>Odstępstwa od warunków zakwaterowania</h4>
        <p>
          Za zgodą lekarza weterynarii zwierzę można czasowo umieścić
          indywidualnie w miejscu niespełniającym wymagań załącznika podczas
          izolacji lub separacji na czas leczenia albo rekonwalescencji (§ 4
          ust. 7 i § 11 pkt 9).
        </p>
        <p v-if="!data.entries.some((e) => e.kind === 'exception')">
          Brak odnotowanych odstępstw.
        </p>
        <ul v-else>
          <li
            v-for="entry in data.entries.filter((e) => e.kind === 'exception')"
            :key="entry.id"
          >
            <strong>{{ period(entry) }}</strong> · {{ entry.reason
            }}<template v-if="entry.place"> · {{ entry.place }}</template>
            <div v-if="entry.approvedUntil">
              Zgoda udzielona do {{ dayLabel(entry.approvedUntil) }}
            </div>
            <div v-else>Koniec okresu zgody lekarza do ustalenia.</div>
            <button
              v-if="!draft && !cancelling"
              type="button"
              class="text-button"
              @click="edit('exception', entry)"
            >
              Edytuj okres lub przyczynę
            </button>
          </li>
        </ul>
        <button
          v-if="!draft && !cancelling"
          type="button"
          @click="edit('exception')"
        >
          Dodaj odstępstwo
        </button>
      </template>
      <form v-if="draft && !cancelling" @submit.prevent="save(draft)">
        <fieldset :disabled="busy">
          <legend>
            {{
              draft.kind === 'move'
                ? 'Przeniesienie zwierzęcia'
                : 'Odstępstwo za zgodą lekarza'
            }}
          </legend>
          <p v-if="original && needsFollowup(original)" class="notice">
            Minął zapisany termin zgody. Sprawdź, kiedy zakończono odstępstwo
            lub czy lekarz przedłużył zgodę. Uzupełnij odpowiednią datę.
          </p>
          <div class="fields">
            <label
              >{{
                draft.kind === 'move'
                  ? 'Data przeniesienia'
                  : 'Faktyczny początek odstępstwa'
              }}<input
                ref="moveDate"
                v-model="draft.day"
                name="day"
                type="date"
                :min="stay.admittedOn"
                :max="lastDay"
                required
            /></label>
            <label
              >{{
                draft.kind === 'move'
                  ? 'Nowe pomieszczenie, kojec lub klatka'
                  : 'Pomieszczenie, kojec lub klatka (jeśli znane)'
              }}<input
                v-model="draft.place"
                name="place"
                type="text"
                placeholder="Np. K-12"
                :required="draft.kind === 'move'"
            /></label>
            <template v-if="draft.kind === 'exception'">
              <label
                >Do kiedy lekarz udzielił zgody? (jeśli wiadomo)<input
                  v-model="draft.approvedUntil"
                  ref="approvalInput"
                  name="approvedUntil"
                  type="date"
                  :min="draft.day"
              /></label>
              <label
                >Faktyczny koniec odstępstwa (jeśli znany)<input
                  v-model="draft.end"
                  ref="endInput"
                  name="end"
                  type="date"
                  :min="draft.day"
                  :max="lastDay"
              /></label>
              <label class="wide"
                >Przyczyna odstępstwa<textarea
                  v-model="draft.reason"
                  name="reason"
                  rows="2"
                  required
                />
              </label>
              <label class="wide check"
                ><input
                  v-model="draft.vetApproved"
                  name="vetApproved"
                  type="checkbox"
                  required
                />Lekarz weterynarii wyraził zgodę na to odstępstwo</label
              >
            </template>
          </div>
          <div class="actions">
            <button class="primary" type="submit">
              {{
                draft.kind === 'move'
                  ? 'Zapisz przeniesienie'
                  : 'Zapisz odstępstwo'
              }}
            </button>
            <button type="button" @click="closeEditor">Anuluj edycję</button>
            <button
              v-if="draft.revision && !cancelling"
              type="button"
              class="text-button"
              @click="cancelling = true"
            >
              Unieważnij błędny wpis
            </button>
          </div>
        </fieldset>
      </form>
      <div v-if="cancelling && original" class="notice">
        <p>Unieważnić ten wpis w historii zakwaterowania?</p>
        <button
          type="button"
          :disabled="busy"
          @click="save({ ...original, voided: true })"
        >
          Tak, unieważnij wpis
        </button>
        <button type="button" :disabled="busy" @click="cancelling = false">
          Zachowaj wpis
        </button>
      </div>
      <p v-if="saveError" role="alert">
        {{ saveError }}
        <button type="button" @click="reload">Odczytaj aktualne dane</button>
      </p>
      <p v-if="notice" role="status">{{ notice }}</p>
      <details v-if="data.legacy.length">
        <summary>Zmiany w starszej ewidencji</summary>
        <p>
          Starsza karta zawiera daty edycji oznaczeń. Dni przeniesień nie były
          zapisywane.
        </p>
        <ul>
          <li v-for="(row, i) in data.legacy" :key="i">
            {{ recorded(row.recordedAt) }} ·
            {{ row.previous || 'Brak wpisu' }} →
            {{ row.replacement || 'Brak wpisu' }}
          </li>
        </ul>
      </details>
      <details v-if="hasAudit">
        <summary>Korekty zakwaterowania</summary>
        <ul>
          <li v-for="(row, i) in data.corrections" :key="i">
            {{ recorded(row.recordedAt) }} · Korekta oznaczenia ·
            {{ row.previous || 'Brak wpisu' }} →
            {{ row.replacement || 'Brak wpisu' }}
          </li>
          <li v-for="row in data.revisions" :key="row.id + ':' + row.revision">
            {{ recorded(row.recordedAt) }} ·
            {{ row.voided ? 'Unieważniony wpis' : 'Poprzednia wersja' }} ·
            {{
              row.kind === 'move'
                ? 'Przeniesienie ' + dayLabel(row.day)
                : 'Odstępstwo ' + period(row)
            }}<template v-if="row.place"> · {{ row.place }}</template
            ><template v-if="row.reason"> · {{ row.reason }}</template
            ><template v-if="row.approvedUntil">
              · Zgoda do {{ dayLabel(row.approvedUntil) }}</template
            >
          </li>
        </ul>
      </details>
    </template>
  </details>
</template>
