# Pierwsze przyjęcie zwierzęcia — plan implementacji

**Cel.** Pracownik wybiera gatunek przy zakładaniu karty zwierzęcia. Następnego dnia odnajduje przyjętego kota, dodaje zdjęcie i widzi, że przypomnienie znika. Cały scenariusz działa offline na macOS i Windows 11 x64.

**Architektura.** Vue 3 z TypeScriptem wyświetla kartotekę i wysyła polecenia Tauri 2. Rust zapisuje dane w SQLite przez Diesel, wykonuje migracje i ustala braki. Gatunek należy do zwierzęcia, data przyjęcia i gmina do pobytu, a fotografia do karty zwierzęcia.

**Zakres.** To pierwsza działająca część bezpłatnej aplikacji. Kolejne etapy obejmą pełny zestaw pól i reguł, terminy opieki, wydania, wydruki oraz eksport i import. [Brief funkcjonalny](../specs/2026-11-30-ewidencja-jednostanowiskowa.md) · [Brief techniczny](../../brief-techniczny.md) · [Wykaz wymagań](../../wymagania-prawne.md)

**Realizacja.** Zadania wykonujemy w kolejności. Do wykonania planu w jednej sesji służy Superpowers `executing-plans`, a do podziału między agentów `subagent-driven-development`.

## Warunki wspólne

- Jedna placówka, jeden użytkownik i jedna aktywna instancja programu. Baza trafia do katalogu danych aplikacji wskazanego przez Tauri. Wszystkie połączenia włączają klucze obce.
- SQLite w wariancie `bundled`, migracje osadzone w pliku wykonywalnym. Data przyjęcia to lokalny dzień kalendarzowy. Moment zapisu przechowujemy osobno.
- Oba pakiety korzystają z tej samej wersji źródeł, przypiętych narzędzi, `pnpm-lock.yaml` i `src-tauri/Cargo.lock`. Weryfikacja tego etapu wykorzystuje fikcyjne dane.

Przy przeglądzie szczególnej uwagi wymagają powtórzony zapis przyjęcia i brak identyfikatorów zewnętrznych (zadanie 2), przerwana aktualizacja starszej bazy i błędny plik zdjęcia (zadanie 3) oraz zachowanie danych formularza po błędzie zapisu (zadanie 4). Każdy z tych przypadków ma poniżej własne sprawdzenie.

## Zadania

### 1. Uruchomić pustą kartotekę na obu systemach

**Pliki:** konfiguracja pnpm, Vite i TypeScript w katalogu głównym, `src/App.vue`, `src/App.spec.ts`, `src-tauri/Cargo.toml`, `src-tauri/src/lib.rs`, `src-tauri/tauri.conf.json`, `.github/workflows/windows.yml`.

- [x] Utworzyć szkielet Tauri 2 i Vue 3 z TypeScriptem w trybie strict. W teście Vue zamontować ekran początkowy i sprawdzić nagłówek „Kartoteka” oraz akcję „Przyjmij zwierzę”. Uruchomić test przed dodaniem tych elementów, następnie po ich dodaniu.
- [x] Skonfigurować jedną instancję aplikacji i lokalne zasoby. Na Macu uruchomić `pnpm typecheck`, `pnpm exec vitest run`, `cargo test --locked --manifest-path src-tauri/Cargo.toml` oraz `pnpm tauri build --bundles dmg`. Wynikiem jest obraz DMG zawierający aplikację.
- [ ] Zapisać workflow dla runnera Windows x64. Ma wykonać te same kontrole typów i testy oraz `pnpm tauri build --bundles nsis` z WebView2 w trybie `offlineInstaller`. Artefaktem przebiegu ma być plik EXE. Repozytorium jest obecnie lokalne. Potwierdzenie budowania na Windows wymaga rzeczywistego przebiegu w GitHub Actions po udostępnieniu repozytorium na GitHubie. [Konfiguracja instalatora Tauri](https://v2.tauri.app/distribute/windows-installer/)

### 2. Zapisać przyjęcie i odczytać ten sam pobyt po restarcie

**Pliki:** `src-tauri/src/db.rs`, `src-tauri/src/admission.rs`, `src-tauri/src/schema.rs`, `src-tauri/build.rs`, `src-tauri/migrations/0001_admissions/{up,down}.sql`, `src-tauri/tests/admission.rs`.

- [x] W teście na tymczasowym pliku SQLite przyjąć psa (P/001), kota (K/001) i królika (Z/001) bez czipów i fotografii. Zamknąć połączenie i otworzyć plik ponownie. Oczekiwać trzech obecnych zwierząt, prawidłowego gatunku w każdym wierszu i w każdej karcie, tych samych identyfikatorów pobytów i pierwotnych dat przyjęcia.
- [x] Dodać osobne tabele zwierząt i pobytów. Nowa karta ma puste pole „Gatunek” z opcjami „Pies”, „Kot” i „Inny gatunek”. Ostatnia opcja odsłania pole „Nazwa gatunku”. Zapisać wybór w rekordzie zwierzęcia. Dla opcji „Inny gatunek” Rust wymaga niepustej nazwy po usunięciu skrajnych odstępów. Przy wyborze psa lub kota przesłać wyłącznie wybrany gatunek. Formularz obsłuży też numer ewidencyjny, imię i czip, a dla pobytu faktyczną datę przyjęcia, kondycję, miejsce, dane przekazującego i gminę. Umożliwić zapis znanych danych oraz rozróżnić brak wartości od wpisanego opisu. Wewnętrzne identyfikatory mają działać także przy nieznanym czipie lub numerze.
- [x] Dodać komendy `admit_animal(input) → {animalId, stayId}`, `list_animals(query) → AnimalRow[]` i `get_card(animalId) → AnimalCard`. Wyszukiwanie przyjmuje numer lub czip. Przyjęcie rozpoznanego zwierzęcia wskazuje jego identyfikator. Transakcja oraz unikatowy indeks na otwarty pobyt chronią przed ponownym otwarciem pobytu. Ponowienie tego samego żądania dla nowego zwierzęcia rozpoznać po identyfikatorze operacji zachowanym przez formularz.
- [x] Uruchomić `cargo test --locked --manifest-path src-tauri/Cargo.toml --test admission`. Sprawdzić też powtórny zapis tego samego przyjęcia, dwa zwierzęta bez czipa, odrębne dane gminy i przekazującego oraz ponowne przyjęcie zwierzęcia z historycznym zamkniętym pobytem.

### 3. Dodać fotografię i sprawdzić pierwszą aktualizację bazy

**Pliki:** `src-tauri/src/photo.rs`, `src-tauri/src/db.rs`, `src-tauri/src/schema.rs`, `src-tauri/migrations/0002_photos/{up,down}.sql`, `src-tauri/tests/photo.rs`, `src-tauri/tests/upgrade.rs`.

- [x] Utworzyć testową bazę na migracji 0001 z psem, kotem i królikiem oraz ich pobytami. Otworzyć ją bieżącą wersją programu, wykonać migrację 0002 i porównać gatunki, w tym wpisaną nazwę „królik”, pozostałe dane oraz identyfikatory. Sprawdzić też bazę o nowszej historii i przerwanie aktualizacji przed przełączeniem. Po błędzie poprzednia kompletna baza ma pozostać dostępna. Zastosować procedurę kopii roboczej i wznowienia opisaną w briefie technicznym.
- [x] Migracja 0002 dodaje tabelę zdjęć z oryginalnymi bajtami powiązanymi ze zwierzęciem. Wygenerować `schema.rs` i porównać go w CI z wynikiem `diesel print-schema` na świeżo zmigrowanej bazie. [Generowanie schematu Diesla](https://diesel.rs/guides/schema-in-depth.html)
- [x] Dodać komendę `choose_and_attach_photo(animalId) → saved | cancelled`. Rust odczytuje plik wybrany w systemowym oknie i sprawdza, czy da się odczytać obraz. Błąd zwraca do formularza. Na ten etap proponujemy JPEG i PNG.
- [x] Zdjęcie można dołączyć do karty każdego zwierzęcia. Dla psa lub kota bez zdjęcia reguła w Ruście zwraca komunikat „Dodaj zdjęcie”, identyfikatory zwierzęcia i pobytu oraz odsyłacz do podstawy z wykazu. Wiersz kartoteki i karta korzystają z tego samego wyniku. Dla innego gatunku karta pokazuje informację „Reguły prawne w tej wersji obejmują psy i koty”. Po zapisie odczyt karty udostępnia zdjęcie, a pobranie listy pomija bajty oryginałów.
- [x] Uruchomić `cargo test --locked --manifest-path src-tauri/Cargo.toml --test photo --test upgrade`. Sprawdzić brak zdjęcia u psa i kota oraz brak takiego przypomnienia u królika. Anulowanie wyboru pliku i uszkodzony obraz zachowują dotychczasowy stan karty. Po dodaniu poprawnego zdjęcia i ponownym otwarciu bazy brak znika wyłącznie u właściwego zwierzęcia, a oryginalne bajty są zachowane.

### 4. Przejść cały scenariusz z poziomu kartoteki

**Pliki:** `src/App.vue`, `src/registry/api.ts`, `src/registry/AdmissionForm.vue`, `src/registry/AnimalCard.vue`, `src/registry/registry.spec.ts`, `README.md`.

- [x] Połączyć formularz przyjęcia, wyszukiwanie, listę braków i kartę z komendami z zadań 2–3. Komunikat „Dodaj zdjęcie” otwiera właściwą kartę. Licznik opisać jako „Brakujące zdjęcia”, aby jego wyzerowanie miało jednoznaczne znaczenie.
- [x] W Vue Test Utils sprawdzić pusty wybór przy otwarciu nowej karty oraz wszystkie trzy opcje. Dla „Innego gatunku” sprawdzić wpisanie nazwy, odrzucenie samych spacji i zmianę wyboru na „Kot” przed zapisem. Sprawdzić też zapis niepełnego formularza, przejście z komunikatu do karty i aktualizację licznika po udanym zapisie zdjęcia. Błąd zapisu ma zostawić formularz z wpisanymi wartościami. Uruchomić `pnpm exec vitest run src/registry/registry.spec.ts` i `pnpm typecheck`.
- [ ] Dopisać do README instrukcję instalacji testowej i wykonać pełny zestaw testów oraz oba buildy z zadania 1 dla końcowej wersji.

## Wynik implementacji na macOS

Wersja testowa 0.1.0 ma kartotekę, przyjęcia, obsługę zdjęć i dwie migracje. Testy automatyczne obejmują również przerwany zapis fotografii, odmowę aktualizacji niezgodnej bazy oraz odczyt danych po restarcie. Konfiguracja GitHub Actions dla Windows jest w repozytorium. Do potwierdzenia pozostają jej pierwszy przebieg i poniższa próba użytkowa na obu systemach.

## Odbiór przez użytkownika

Na Macu z DMG i na Windows 11 x64 z EXE wykonać tę samą próbę po odłączeniu sieci. Zacząć z pustą ewidencją.

1. Przyjąć kolejno psa (P/001), kota (K/001) i królika (Z/001), z datą wczorajszą i bez zdjęć. W ostatnim formularzu wybrać „Inny gatunek” i wpisać „królik”. Od wersji 0.2.1 na liście pojawiają się trzy zwierzęta i trzy przypomnienia o zdjęciu. Przy króliku widnieje opis ewidencyjny schroniska.
2. Zamknąć aplikację, otworzyć ponownie i wyszukać K/001. Sprawdzić gatunek i datę przyjęcia. Z komunikatu „Dodaj zdjęcie” przejść do karty kota.
3. Anulować wybór zdjęcia. Komunikat ma pozostać widoczny. Dodać poprawne zdjęcie kotu. Na liście pozostają przypomnienia o zdjęciu psa i królika.
4. Ponownie otworzyć program. W karcie kota sprawdzić zdjęcie i dotychczasowy pobyt. W karcie królika sprawdzić wpisaną nazwę gatunku i informację o zakresie reguł. Odnotować wynik osobno dla każdego systemu.
