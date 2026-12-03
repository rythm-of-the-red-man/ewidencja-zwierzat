# Lokalny eksport i import ewidencji

Otwórz **Ustawienia → Kopia i przenoszenie danych** i wybierz **Eksportuj dane**. Wskaż nazwę z rozszerzeniem `.zip` i katalog docelowy. Aplikacja zapisuje pakiet w pliku tymczasowym w tym katalogu, odczytuje go i sprawdza jego zawartość przed zastąpieniem pliku docelowego. Pakiet zawiera dane osobowe i oryginalne dokumenty w postaci jawnej. Przechowuj go na nośniku lub koncie z odpowiednio ograniczonym dostępem.

Na komputerze docelowym wybierz **Importuj dane**. Aplikacja sprawdzi plik i pokaże nazwę placówki oraz liczbę kart i pobytów w pakiecie i na komputerze. Data i godzina dotyczą utworzenia eksportu. Nazwa placówki pochodzi z ustawień danych wydającego i może być pusta. W tym kroku możesz zapisać dotychczasową ewidencję osobnym poleceniem **Eksportuj obecną ewidencję**. Wybierz dla niej odrębny plik. Aplikacja chroni wybrany pakiet źródłowy przed nadpisaniem, również gdy wskażesz go przez dowiązanie. Polecenie **Zastąp całą ewidencję** wymienia wszystkie dane w jednej transakcji. **Anuluj import** zamyka podgląd, pozostawiając dotychczasowe dane.

Pakiet można przenosić między macOS i Windows. Eksport i import odbywają się na komputerze, bez opłaty, sieci i logowania. Po przywróceniu starszego pakietu przejrzyj aktualną listę zadań, pobyty oraz archiwalne dokumenty. Pakiet odtwarza stan z daty eksportu. Jeśli później zmieniono albo usunięto wpisy, informacje o tych decyzjach trzeba sprawdzić w posiadanej późniejszej ewidencji lub osobnych potwierdzeniach.

## Format 1

Pakiet to jednodyskowe archiwum ZIP lub ZIP64, bez komentarza końcowego i szyfrowania. Nazwy wpisów są względne, ze znakiem `/` jako separatorem. Czytnik obsługuje metody Stored i Deflate. Tekst JSON jest zakodowany w UTF-8. Ścieżki w ZIP służą wyłącznie do odczytu wpisów archiwum. Nazwy dokumentów wpisane przez użytkownika pozostają danymi w JSON.

| Wpis | Zawartość |
| --- | --- |
| `manifest.json` | Opis pakietu, wersje, podsumowanie i spis tabel wraz z sumami stron danych |
| `data/{tabela}/{strona}.json` | Tablica rekordów danej tabeli. Strony są numerowane od 0 |
| `files/{tabela}/{pozycja}-{kolumna}.bin` | Bajty jednego pola binarnego. Pozycja oznacza numer rekordu od 0 w całej tabeli |

Manifest ma pola:

| Pole | Znaczenie |
| --- | --- |
| `format`, `formatVersion` | Stałe `"ewidencja-schroniska"` i `1` |
| `schemaVersion` | Numer migracji schematu w zapisie tekstowym, np. `"0021"`. Wersja formatu ZIP jest od niego niezależna |
| `exportedAt` | Data i czas eksportu w zapisie RFC 3339 z przesunięciem strefy. Eksporter używa UTC |
| `summary` | Pola `shelter` (nazwa placówki lub pusty ciąg), `animals` (liczba kart), `stays` (liczba pobytów) |
| `attachments` | Liczba wpisów binarnych, w tym zapisanych podglądów zdjęć |
| `tables` | Wszystkie tabele danych w danym schemacie, w kolejności alfabetycznej. Każda ma pola `name`, `columns`, `rows` i `pages` |

Wartość `pages` to lista opisów stron w kolejności zapisu. Każdy opis ma `path`, liczbę nieskompresowanych bajtów `bytes` i `sha256` w zapisie 64 małych cyfr szesnastkowych. Ten sam opis pola binarnego zajmuje miejsce wartości w rekordzie. SHA-256 liczony jest z dokładnych bajtów odczytanych po rozpakowaniu. Sumy wykrywają uszkodzenia. Autorstwo pliku wymaga odrębnego potwierdzenia poza aplikacją.

Każdy rekord jest tablicą wartości w kolejności `columns`. Tekst pozostaje tekstem, liczby całkowite mają zakres SQLite (64 bity ze znakiem), a pola logiczne korzystają z 0 i 1. Brak wartości jest reprezentowany przez `null`. W tabelach z wewnętrznym kluczem SQLite `rowid` pierwsza kolumna zawiera ten klucz, chyba że jest już zapisany w kolumnie `INTEGER PRIMARY KEY`. Rekordy są uporządkowane według tego klucza. Tabele `WITHOUT ROWID` korzystają z kolejności własnego klucza głównego. Strona zawiera od 1 do 128 rekordów. Eksporter rozpoczyna nową stronę także wtedy, gdy kolejny rekord przekroczyłby limit 16 MiB. Pusta tabela ma zero stron. Eksporter pomija wewnętrzne tabele SQLite i dziennik migracji Diesla. Definicje tabel, kolumn, indeksów i wyzwalaczy pochodzą z migracji dołączonych do programu. [Migracje i definicje kolumn](../src-tauri/migrations)

### Powiązania i pliki

- `animals.id` identyfikuje zwierzę, a `stays.animal_id` wiąże z nim wszystkie pobyty. Osoby lub podmioty przekazujące, gminy i dane przyjęcia należą do pobytu. Historia zmian zachowuje identyfikator pobytu. Pusta nazwa, brak adresu lub brak zdjęcia pozostają w takim stanie, w jakim zostały zapisane.
- `photos.animal_id` wiąże z kartą oryginał zdjęcia oraz zapisany podgląd. Pole `media_type` opisuje format oryginału, a podgląd jest plikiem JPEG.
- `stay_exits`, `health_entries`, `clinical_records`, `outing_records`, `outing_exceptions` i `housing_entries` wiążą zdarzenia z pobytem przez `stay_id`. Tabele `clinical_revisions` i `outing_revisions` łączą się z rekordem przez `id`. `follow_up_of` wskazuje zlecenie powiązane z kontrolą. Rewizje zachowują numery, wycofania, daty i pierwotną kolejność zapisu.
- `animal_descriptions` i `vaccination_entries` wskazują kartę przez `animal_id`. Szczepienie może mieć dodatkowy identyfikator pobytu. `stay_care`, `quarantine_observations`, `care_history`, `chip_submissions` i `reproduction_assessments` zachowują informacje o opiece, oznakowaniu i kwalifikacji. `housing_legacy_stays` pozwala rozpoznać wcześniejsze wpisy zakwaterowania.
- `discharge_versions` wskazuje pobyt przez `stay_id`. Pole `version` oznacza numer kolejnego wypisu. `document` przechowuje zapisaną treść w JSON jako tekst, `pdf` wskazuje oryginalne bajty pliku, a `handed_on` zachowuje datę przekazania. Wypisy pozostają dostępne również po korekcie sposobu zakończenia pobytu.
- `paper_discharges` zachowuje informacje o wydanych dokumentach papierowych. Pliki w `paper_discharge_scans` wskazują `paper_id`. Pola `format` i `name` zachowują format i pierwotną nazwę skanu, a liczbowy klucz `id` zachowuje kolejność stron.

### Odczyt i zgodność

Importer odtwarza schemat wskazanej wersji z migracji programu i ładuje dane do tymczasowej bazy SQLite. Sprawdza kompletność pozycji, skróty, typy kolumn, klucze obce, ciągłość rewizji, powiązania dokumentów oraz zgodność liczników i struktury. Starszy schemat przechodzi zwykłe migracje aplikacji. W wydaniu 0.14.0 obsługiwane są schematy od `0001` do `0026`. Przy nowszym formacie lub nierozpoznanym schemacie użyj wersji programu obsługującej dany eksport.

W pakiecie miejsce i numer zakładu pochodzenia są przypisane do pobytu. Tabela `foster_placements` przechowuje kolejne wersje wpisów o umieszczeniu zwierzęcia w domu tymczasowym. Kategoria `foster` oznacza decyzję o usunięciu danych identyfikujących prowadzących domy tymczasowe w danym pobycie. Decyzje o usunięciu danych z pobytów w pakiecie zawiera tabela `retention_decisions`. Przy imporcie na komputer, który zna późniejszą decyzję, aplikacja odrzuci pakiet zawierający ten sam pobyt bez tej decyzji. Można wczytać eksport sporządzony po usunięciu danych. Pamięć lokalnych decyzji przetrwa zmianę ewidencji na tym komputerze. Do nowej instalacji przenoszą się decyzje zawarte w wybranym ZIP. Przy dysponowaniu wyłącznie starszym plikiem trzeba sprawdzić późniejsze decyzje w dokumentacji placówki.

Przed podmianą aplikacja sprawdza, czy od podglądu nie zmieniły się wybrany plik lub dane na komputerze. W razie zmiany wybierz plik ponownie. Przerwanie zapisu do czynnej bazy podlega odzyskiwaniu SQLite przy ponownym uruchomieniu programu. Pakiet o błędnej strukturze można wybrać ponownie po uzyskaniu poprawnej kopii.

Limit pojedynczego pliku binarnego wynosi 64 MiB, a manifestu lub strony JSON 16 MiB. Cały pakiet może mieć do 100 000 wpisów i 128 GiB danych po rozpakowaniu. Na czas operacji potrzebne jest wolne miejsce na prywatną kopię odczytywanego pakietu, tymczasową bazę oraz dziennik transakcji. Przy eksporcie jest też potrzebne miejsce na plik tymczasowy w katalogu docelowym.
