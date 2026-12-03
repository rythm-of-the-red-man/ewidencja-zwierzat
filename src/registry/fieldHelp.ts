import type { InjectionKey, Ref } from 'vue'
import type { Species } from './api'

export const helpSpecies: InjectionKey<Readonly<Ref<Species | ''>>> = Symbol(
  'species for field help',
)

interface Explanation {
  text: string
  provision?: string
  legalNote?: string
  euRegulation?: keyof typeof euSources
}

export const euSources = {
  '2016/429': 'https://eur-lex.europa.eu/legal-content/PL/TXT/?uri=CELEX:32016R0429',
  '2019/2035': 'https://eur-lex.europa.eu/legal-content/PL/TXT/?uri=CELEX:02019R2035-20260422',
}

const senderProvision = '§ 11 pkt 3'

export const fieldHelp = {
  species: {
    text: 'Wybierz gatunek, żeby kartoteka mogła pokazać właściwe przypomnienia.',
    provision: '§ 11 pkt 1 lit. a',
  },
  age: {
    text: 'Wpisz ustaloną datę urodzenia. Gdy jej nie znasz, możesz podać wiek oszacowany przez lekarza weterynarii lub technika weterynarii. Zachowaj podany przedział i jednostkę.',
    provision: '§ 11 pkt 1 lit. c',
  },
  estimatedOn: {
    text: 'Jeżeli wiesz, kiedy oszacowano wiek, zapisz ten dzień. Później będzie wiadomo, do jakiej daty odnosił się szacunek.',
  },
  sex: {
    text: 'Wpisz ustaloną płeć zwierzęcia. Jeśli czekasz na ustalenie, możesz wrócić do pola później.',
    provision: '§ 11 pkt 1 lit. e',
  },
  breed: {
    text: 'Wpisz znaną rasę lub typ rasy, np. „mieszaniec”.',
    provision: '§ 11 pkt 1 lit. f',
  },
  coat: {
    text: 'Opisz kolory i układ umaszczenia ułatwiające rozpoznanie zwierzęcia.',
    provision: '§ 11 pkt 1 lit. g',
  },
  marks: {
    text: 'Zapisz charakterystyczne cechy. Jeśli zwierzę obejrzano i takich cech nie stwierdzono, możesz to zaznaczyć.',
    provision: '§ 11 pkt 1 lit. h',
  },
  speciesName: {
    text: 'Po wybraniu „Inny gatunek” wpisz nazwę, np. „królik”, aby zapisać kartę. Nazwa będzie widoczna w wyszukiwarce.',
  },
  name: {
    text: 'Imię ułatwia pracownikom rozpoznanie zwierzęcia. Możesz wpisać znane imię albo wylosować propozycję.',
    provision: '§ 11 pkt 1 lit. b',
  },
  registryNumber: {
    text: 'Ten numer łączy kolejne pobyty z jedną kartą zwierzęcia. Wpisz numer nadany przez schronisko albo skorzystaj z generatora.',
    provision: '§ 11 pkt 1 lit. i',
  },
  chip: {
    text: 'Numer odczytany z czipa pomaga rozpoznać zwierzę, także gdy trafi do schroniska ponownie.',
    provision: '§ 11 pkt 1 lit. j w związku z § 10 ust. 1–2',
    legalNote:
      'Przy przyjęciu zapisz numer zgodnego transpondera, jeżeli zwierzę już go ma. Przy braku takiego czipa dokumentacja obejmuje termin oznakowania oraz numer wszczepionego później czipa.',
  },
  admittedOn: {
    text: 'Sprawdź datę w dokumentacji przekazania lub we wpisie osoby, która przyjęła zwierzę. Od dnia przyjęcia program liczy pobyt.',
    provision: senderProvision,
  },
  housing: {
    text: 'Oznaczenie stosowane w placówce, np. K-12, pozwala odnaleźć zwierzę.',
    provision: '§ 11 pkt 8',
    legalNote:
      'Po przeniesieniu zwierzęcia aktualizuje się numer miejsca w dokumentacji.',
  },
  clinicalProcedure: {
    text: 'Wybierz wykonaną czynność. Wpisz datę i informacje z dokumentacji, np. wynik badania albo opis odrobaczenia.',
    provision: '§ 11 pkt 5',
  },
  reproductionProcedure: {
    text: 'Po zabiegu wpisz jego datę. Jeśli lekarz stwierdził przeciwwskazania, możesz zapisać osobno dzień i treść tej informacji.',
    provision: '§ 11 pkt 1 lit. e i pkt 6',
  },
  weight: {
    text: 'Zapisz wynik ważenia w kilogramach, także z przecinkiem, oraz dzień pomiaru.',
    provision: '§ 11 pkt 1 lit. d',
    legalNote:
      'Wagę aktualizuje się co najmniej dwa razy w roku. Licznik obejmuje wpisy ze wszystkich pobytów zwierzęcia w tej placówce w roku kalendarzowym.',
  },
  assessment: {
    text: 'Opisz kondycję zwierzęcia, w tym jego stan zdrowia w dniu oceny.',
    provision: '§ 11 pkt 1 lit. k',
    legalNote:
      'Informację aktualizuje się co najmniej dwa razy w roku. Kondycja przy przyjęciu ma osobne pole (§ 11 pkt 2).',
  },
  condition: {
    text: 'Opisz stan zwierzęcia w chwili przyjęcia, np. zauważone rany lub trudności z poruszaniem się. Ten wpis pozwala później porównać obserwacje.',
    provision: '§ 11 pkt 2',
  },
  senderKind: {
    text: 'Wskaż, od kogo schronisko przyjęło zwierzę. Jeśli psa przywiozła firma odławiająca, wybierz firmę. Gdy przekazującego nie udało się ustalić, możesz to zaznaczyć i później uzupełnić wpis.',
    provision: senderProvision,
    legalNote:
      'Przepis dotyczy danych przekazującego. Kategorie na liście pomagają dobrać właściwe pola formularza.',
  },
  senderName: {
    text: 'Nazwa pozwala ustalić, która jednostka przekazała zwierzę, np. straż miejska, firma lub schronisko.',
    provision: senderProvision,
  },
  legacySenderName: {
    text: 'To dane przekazującego zapisane w starszej karcie. Jeśli ustalisz, kto przekazał zwierzę, możesz doprecyzować jego dane.',
    provision: senderProvision,
  },
  personName: {
    text: 'Wpisz znane imię i nazwisko osoby prywatnej, która przekazała zwierzę. Dzięki temu można odtworzyć przebieg przyjęcia.',
    provision: senderProvision,
    legalNote:
      'Przepis mówi ogólnie o danych przekazującego. Formularz używa imienia i nazwiska do opisania osoby prywatnej.',
  },
  senderLocation: {
    text: 'Podaj miejscowość, w której ma siedzibę firma lub instytucja przekazująca zwierzę. Miejsce odłowienia możesz zapisać w okolicznościach przyjęcia.',
    provision: senderProvision,
  },
  senderAddress: {
    text: 'Adres uzupełnia dane osoby lub jednostki, od której schronisko przyjęło zwierzę. Jeśli go nie znasz, możesz dopisać go później.',
    provision: senderProvision,
  },
  originPlace: {
    text: 'Wpisz nazwę i lokalizację zakładu, z którego przyjechało zwierzę. Możesz uzupełnić je później na karcie tego pobytu.',
    euRegulation: '2016/429',
    provision: 'art. 102 ust. 1 lit. b',
  },
  originNumber: {
    text: 'Przepisz numer rejestracyjny albo numer zatwierdzenia poprzedniego zakładu z dokumentacji przemieszczenia. Jeśli czekasz na numer, możesz zapisać przyjęcie i dopisać go później.',
    euRegulation: '2019/2035',
    provision: 'art. 22 lit. b',
  },
  arrivalNote: {
    text: 'Możesz zapisać znane okoliczności, np. miejsce odłowienia albo numer interwencji, żeby później odnaleźć sprawę.',
  },
  municipality: {
    text: 'Gmina pozwala odnaleźć pobyty związane z daną gminą, także wtedy, gdy zwierzę przekazał ktoś inny.',
  },
  photo: {
    text: 'Zdjęcie pomaga rozpoznać zwierzę. Wybierz ujęcie, na którym widać głowę, sylwetkę i cechy charakterystyczne oraz można ocenić wielkość zwierzęcia.',
    provision: '§ 11 pkt 7',
  },
} satisfies Record<string, Explanation>

export type HelpTopic = keyof typeof fieldHelp
export function explanation(topic: HelpTopic): Explanation {
  return fieldHelp[topic]
}
