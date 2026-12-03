<script setup lang="ts">
import { reportCardSave } from './cardEdits'
import { computed, nextTick, onMounted, ref } from 'vue'
import { reproductionLabels, type StayDuties } from './careDuties'
import { dayLabel, errorMessage, today, type Species, type Stay } from './api'
import {
  exitLabels,
  partyLabels,
  saveExit,
  type ExitRecord,
  type ExitReason,
  type Party,
} from './exitApi'

const props = defineProps<{
  stay: Stay
  duty?: StayDuties
  record?: ExitRecord
  species: Species
  focusField?: string | null
  currentDay?: string
}>()
const emit = defineEmits<{ saved: []; reviewReproduction: [field: string] }>()
const form = ref<HTMLFormElement>()
const editing = ref(false)
const busy = ref(false)
const error = ref('')
const reason = ref<ExitReason | ''>('')
const party = ref<Party | ''>('')
const eventDay = ref('')
const dateFormat = new Intl.DateTimeFormat('pl-PL', { dateStyle: 'long' })
function fullDate(day: string) {
  return dateFormat.format(new Date(day + 'T12:00:00')) + ' r.'
}
const period = computed(() => {
  const { admittedOn, endedOn } = props.stay
  return 'Pobyt od ' + fullDate(admittedOn) + (endedOn ? ' do ' + fullDate(endedOn) : '')
})
const editTitle = computed(() => {
  if (!props.stay.endedOn) return 'Zakończenie bieżącego pobytu'
  const action = props.record?.reason === 'release' ? 'Poprawiasz wydanie' : 'Poprawiasz zakończenie pobytu'
  return action + ' z ' + fullDate(props.stay.endedOn)
})
const blankFields = () => ({
  name: '',
  surname: '',
  location: '',
  address: '',
  destinationNumber: '',
})
const details = ref(blankFields())
const revision = ref(0)
const person = computed(
  () => party.value === 'person' || party.value === 'owner',
)
const hasDetails = computed(
  () =>
    reason.value === 'death' || (reason.value === 'release' && !!party.value),
)
const visibleContact = computed(() =>
  props.record?.reason === 'release' && props.stay.retention?.recipient
    ? undefined
    : props.record,
)
const recordedContact = computed(() => {
  const r = props.record
  const contact = visibleContact.value
  return r
    ? [
        [contact?.name, contact?.surname].filter(Boolean).join(' '),
        contact?.location,
        contact?.address,
        r.destinationNumber && 'Nr zakładu ' + r.destinationNumber,
      ]
        .filter(Boolean)
        .join(' · ')
    : ''
})
async function edit(field = 'reason') {
  const r = props.record
  const contact = visibleContact.value
  reason.value = r?.reason ?? ''
  party.value = r?.party ?? ''
  eventDay.value = props.stay.endedOn || props.currentDay || today()
  details.value = {
    name: contact?.name ?? '',
    surname: contact?.surname ?? '',
    location: contact?.location ?? '',
    address: contact?.address ?? '',
    destinationNumber: r?.destinationNumber ?? '',
  }
  revision.value = r?.revision ?? 0
  error.value = ''
  editing.value = true
  await nextTick()
  form.value
    ?.querySelector<HTMLElement>('[data-field="' + field + '"]')
    ?.focus()
}
function changeReason() {
  party.value = ''
  details.value = blankFields()
}
function changeParty() {
  details.value = blankFields()
}
async function submit() {
  if (busy.value || !reason.value || !eventDay.value) return
  error.value = ''
  busy.value = true
  try {
    const d = details.value
    await saveExit(
      props.stay.id,
      {
        reason: reason.value,
        endedOn: eventDay.value,
        party: party.value || null,
        name: d.name || null,
        surname: d.surname || null,
        location: d.location || null,
        address: d.address || null,
        destinationNumber: d.destinationNumber || null,
      },
      revision.value,
    )
    editing.value = false
    emit('saved')
  } catch (e) {
    error.value = errorMessage(e)
  } finally {
    busy.value = false
  }
}
onMounted(() => {
  if (props.focusField) void edit(props.focusField)
})
reportCardSave(busy)
</script>
<template>
  <section class="stay-exit">
    <template v-if="!editing">
      <template v-if="stay.endedOn">
        <h4>
          {{ record ? exitLabels[record.reason] : 'Zakończony pobyt' }} ·
          {{ dayLabel(stay.endedOn) }}
        </h4>
        <p v-if="record?.party">{{ partyLabels[record.party] }}</p>
        <p v-if="recordedContact">{{ recordedContact }}</p>
        <p v-if="stay.retention?.recipient" class="notice">
          Dane identyfikujące i adresowe odbiorcy zwierzęcia usunięto.
        </p>
      </template>
      <button type="button" data-test="edit-exit" @click="edit()">
        {{ stay.endedOn ? 'Edytuj dane zakończenia pobytu' : 'Zakończ pobyt' }}
      </button>
    </template>
    <form v-else ref="form" data-test="exit-form" @submit.prevent="submit">
      <fieldset :disabled="busy">
        <legend>{{ editTitle }}</legend>
        <p>{{ period }}</p>
        <label
          >Co się stało?
          <select
            v-model="reason"
            name="reason"
            data-field="reason"
            required
            @change="changeReason"
          >
            <option value="" disabled>Wybierz zdarzenie</option>
            <option
              v-for="(label, value) in exitLabels"
              :key="value"
              :value="value"
            >
              {{ label }}
            </option>
          </select>
        </label>
        <label
          >{{
            reason === 'release'
              ? 'Data wydania'
              : reason === 'death'
                ? 'Data śmierci'
                : reason === 'missing'
                  ? 'Data zaginięcia'
                  : 'Data zdarzenia'
          }}
          <input
            v-model="eventDay"
            type="date"
            name="exitDay"
            required
            :min="stay.admittedOn"
            :max="currentDay || today()"
          />
        </label>
        <template v-if="reason === 'release'">
          <label
            >Komu wydano zwierzę?
            <select
              v-model="party"
              name="party"
              data-field="party"
              @change="changeParty"
            >
              <option value="">Do ustalenia</option>
              <option
                v-for="(label, value) in partyLabels"
                :key="value"
                :value="value"
              >
                {{ label }}
              </option>
            </select>
          </label>
          <p v-if="species !== 'other' && !stay.retention?.documents" class="notice">
            Przygotuj wypis w sekcji „Wypis dla odbiorcy” poniżej. Przekaż go
            wraz ze zwierzęciem i zachowaj kopię (§ 12 ust. 1–2).
          </p>
          <div v-if="duty" class="notice">
            <p>
              {{ reproductionLabels[duty.reproductionState]
              }}<span v-if="duty.evidenceOn">
                · {{ dayLabel(duty.evidenceOn) }}</span
              ><span v-if="duty.dueOn"> · do {{ dayLabel(duty.dueOn) }}</span
              >.
            </p>
            <template
              v-if="
                [
                  'beforeRelease',
                  'sexNeeded',
                  'assessmentNeeded',
                  'contraindicationReview',
                ].includes(duty.reproductionState)
              "
            >
              <p>
                Sprawdź dokumentację przed wydaniem. Jeśli zwierzę już wydano,
                zapisz faktyczną datę wydania.
              </p>
              <button
                type="button"
                class="field-action"
                @click="
                  emit(
                    'reviewReproduction',
                    duty.reproductionState === 'beforeRelease'
                      ? 'procedure'
                      : duty.reproductionState === 'sexNeeded'
                        ? 'sex'
                        : 'assessment',
                  )
                "
              >
                Sprawdź w opiece weterynaryjnej
              </button>
            </template>
          </div>
          <p v-else-if="species === 'cat'">
            Przy wydaniu dojrzałego płciowo kocura sprawdź dokumentację zabiegu
            lub przeciwwskazań wskazanych przez lekarza (§ 9 ust. 5 pkt 2 i § 11
            pkt 6).
          </p>
        </template>
        <p v-if="reason === 'death'">
          Po przekazaniu zwłok uzupełnij dane zakładu, który je przyjął do
          unieszkodliwienia.
        </p>
        <template v-if="hasDetails && (reason !== 'release' || !stay.retention?.recipient)">
          <label
            >{{
              reason === 'death'
                ? 'Nazwa zakładu'
                : person
                  ? 'Imię odbiorcy'
                  : 'Nazwa podmiotu'
            }}
            <input v-model="details.name" name="exitName" data-field="name" />
          </label>
          <label v-if="person"
            >Nazwisko odbiorcy
            <input
              v-model="details.surname"
              name="exitSurname"
              data-field="surname"
            />
          </label>
          <fieldset v-if="person">
            <legend>{{ party === 'owner' ? 'Adres przy zwrocie (opcjonalnie)' : 'Adres zamieszkania' }}</legend>
            <div class="fields">
              <label>
                Miejscowość
                <input
                  v-model="details.location"
                  data-field="location"
                  placeholder="np. Puck"
                />
              </label>
              <label>
                Ulica, nr domu/lokalu i kod pocztowy
                <input
                  v-model="details.address"
                  data-field="address"
                  placeholder="np. Polna 12/3, 84-100"
                />
              </label>
            </div>
            <small
              >W miejscowości bez ulic wpisz numer domu i kod pocztowy.</small
            >
          </fieldset>
          <template v-else>
            <label
              >Siedziba
              <input v-model="details.location" data-field="location" />
            </label>
            <label
              >{{ reason === 'death' ? 'Adres zakładu' : 'Adres odbiorcy' }}
              <input v-model="details.address" data-field="address" />
            </label>
          </template>
        </template>
        <label v-if="reason === 'release' && party === 'establishment'"
          >Numer rejestracyjny lub numer zatwierdzenia zakładu przeznaczenia
          <input
            v-model="details.destinationNumber"
            data-field="destinationNumber"
          />
        </label>
        <details v-if="reason">
          <summary>Dlaczego zapisujemy te dane?</summary>
          <template v-if="reason === 'release'">
            <p v-if="species !== 'other'">
              Datę wydania i dane podmiotu, któremu wydano psa lub kota,
              wskazuje § 11 pkt 10 rozporządzenia MRiRW z 7 lutego 2026 r.
            </p>
            <p>
              Art. 11b ust. 3 pkt 2 ustawy o ochronie zwierząt określa zakres
              danych nabywcy. Odbiór własnego zwierzęcia to odrębna sytuacja.
            </p>
            <p v-if="party === 'person'">
              W rozumieniu art. 25 Kodeksu cywilnego miejscem zamieszkania jest
              miejscowość, w której osoba przebywa z zamiarem stałego pobytu.
            </p>
            <p v-if="party === 'owner'">
              Jeśli dokumentujesz miejsce, do którego zwierzę trafia po zwrocie,
              podaj jego adres.
            </p>
            <p v-if="party === 'establishment'">
              Przy przemieszczeniu do innego zakładu jego numer wskazuje art. 22
              lit. c rozporządzenia (UE) 2019/2035.
            </p>
          </template>
          <p v-else-if="reason === 'death' && species !== 'other'">
            Datę śmierci oraz dane zakładu, któremu przekazano zwłoki psa lub
            kota, wskazuje § 11 pkt 11 rozporządzenia MRiRW z 7 lutego 2026 r.
          </p>
          <p v-else-if="species !== 'other'">
            Datę utraty w zarejestrowanym zakładzie lub zatwierdzonym schronisku
            wskazują odpowiednio art. 26 lit. b i art. 29 lit. d rozporządzenia
            (UE) 2019/2035.
          </p>
          <p v-else>
            Data określa, od kiedy zwierzę przestało przebywać w placówce.
          </p>
        </details>
        <p v-if="!stay.endedOn">
          Zapisz, gdy pobyt już się zakończył. Brakujące dane możesz uzupełnić
          później.
        </p>
        <p v-if="error" role="alert">{{ error }}</p>
        <p class="form-note">{{ period }}</p>
        <div class="actions">
          <button type="submit" class="primary">
            {{ stay.endedOn && reason === 'release' ? 'Zapisz dane wydania' : 'Zapisz zakończenie pobytu' }}
          </button>
          <button type="button" @click="editing = false">Anuluj</button>
        </div>
      </fieldset>
    </form>
  </section>
</template>
