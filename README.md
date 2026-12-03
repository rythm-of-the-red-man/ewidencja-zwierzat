# Ewidencja schroniska

Aplikacja desktopowa na macOS i Windows do prowadzenia ewidencji zwierząt w polskich schroniskach. Przy przyjęciu pracownik wybiera gatunek. Pierwsza wersja przewiduje opcje „Pies”, „Kot” i „Inny gatunek” z możliwością wpisania nazwy. Dotychczasowy wykaz wymagań prawnych obejmuje psy i koty.

## Dokumentacja projektu

- [Brief funkcjonalny](docs/superpowers/specs/2026-11-30-ewidencja-jednostanowiskowa.md)
- [Brief techniczny i wybór technologii](docs/brief-techniczny.md)
- [Wymagania prawne](docs/wymagania-prawne.md)
- [Format pliku eksportu i instrukcja importu](docs/format-eksportu.md)
- [Przegląd użyteczności i szkic karty zwierzęcia](docs/przeglad-ux.md)

## Licencja

Kod źródłowy aplikacji jest udostępniany na warunkach [GNU General Public License w wersji 3](LICENSE). Identyfikator SPDX: `GPL-3.0-only`.

## Korzystanie z wersji testowej

Otwórz plik DMG na Macu i przeciągnij aplikację do katalogu Aplikacje. Na Windows 11 x64 pobierz artefakt `ewidencja-windows-x64` z udanego przebiegu GitHub Actions, rozpakuj ZIP i uruchom instalator EXE. Wydania deweloperskie nie mają certyfikatu dystrybucyjnego. Instalator Windows zawiera WebView2. Po instalacji możesz pracować bez połączenia z internetem.

Wybierz **Przyjmij zwierzę**, wskaż gatunek i faktyczną datę przyjęcia. Przy opcji **Inny gatunek** wpisz jego nazwę. Pozostałe pola są pogrupowane w rozwijanych sekcjach. Możesz je wypełnić teraz lub później w karcie. W kartotece przy każdym zwierzęciu widać gatunek, numer ewidencyjny i status pobytu. Wyszukiwanie obejmuje numer ewidencyjny, czip, imię i gatunek. Jeśli zwierzę mogło już przebywać w schronisku, wybierz **Sprawdź w kartotece** w formularzu przyjęcia. Porównaj gatunek, numer i czip znalezionych zwierząt. Po potwierdzeniu tożsamości możesz zapisać kolejny pobyt w istniejącej karcie. Przycisk **Wróć do wpisywania** zachowuje szkic, gdy przypadkowo wybierzesz wyjście z formularza.

Jeżeli zwierzę przyjechało z innego zakładu, zaznacz **Przyjęcie z innego zakładu**. Wpisz nazwę i lokalizację zakładu oraz jego numer rejestracyjny lub numer zatwierdzenia. Jeżeli zwierzę przywiózł przewoźnik, wpisz go w części dotyczącej przekazującego. Przy przyjęciu psa odłowionego z ulicy pozostaw pole zakładu odznaczone. Brakujący numer zadeklarowanego zakładu możesz uzupełnić później przy tym pobycie.

W karcie zwierzęcia zakładka **Dane i pobyty** zawiera dane identyfikacyjne, zdjęcie, przyjęcie, zakwaterowanie, gminę i zakończenie pobytu. Zakładka **Opieka weterynaryjna** zawiera szczepienia, badania, leczenie, zabiegi, ważenia i oceny kondycji. U psów i kotów znajdziesz w niej również kwarantannę i oznakowanie. Zakładka **Sprawy** zbiera braki i terminy dla tego zwierzęcia. Zakładka **Dokumenty** zawiera wydruki i dostęp do zachowanych kopii z wydań. Przełączając zakładki, zachowujesz wybrany pobyt i rozpoczętą edycję.

Przycisk **?** przy polu wyjaśnia jego przeznaczenie. Przy danych objętych przepisami dla psów i kotów pokazuje także paragraf, punkt i, w razie potrzeby, literę. Pomoc działa bez internetu. Odnośnik „Tekst w Dzienniku Ustaw (PDF)” otwiera oficjalny dokument w przeglądarce. Pola pomocnicze mają własny opis, np. gmina pozwala wyszukać pobyty związane z daną gminą. [Rozporządzenie MRiRW z 7 lutego 2026 r., § 11](https://eli.gov.pl/api/acts/DU/2026/154/text.pdf#page=5)

Przy przyjęciu możesz wpisać własne imię i numer albo przy pustych polach wybrać **Zaproponuj imię** i **Zaproponuj numer**. Propozycje można zmienić przed zapisem. Numeracja jest wspólna dla wszystkich gatunków (np. `EW-000001`). Pobranie propozycji nie zużywa numeru. Program ostatecznie przydziela wolny numer przy zapisie. Brakujące imię i numer można też dopisać w istniejącej karcie. W polu **Identyfikator pomieszczenia, kojca lub klatki** wpisz oznaczenie stosowane w placówce, np. `K-12`.

W części **Przekazujący i gmina** wskaż, kto faktycznie je przekazał. Przy odłowieniu przez firmę wybierz firmę, a przy odłowieniu i przywiezieniu przez własnych pracowników możesz opisać udział zespołu schroniska. Miejsce odłowienia lub numer interwencji możesz wpisać w polu **Okoliczności przyjęcia**. Gdy przekazującego nie udało się ustalić, wybierz **Nie ustalono**. Po uzyskaniu informacji otwórz właściwy pobyt i wybierz **Uzupełnij dane przekazania**. W starszych kartach zachowujemy wpisane dane oraz pozostawiamy rodzaj przekazującego do ustalenia.

Aby poprawić początek pobytu, w karcie zwierzęcia odszukaj właściwy pobyt i wybierz **Zmień datę przyjęcia**. Dla psa lub kota program przesuwa domyślne daty kwarantanny i odświeża powiązany termin czipowania w karcie i w widoku **Terminy**. Przykładowo, po zmianie przyjęcia z 1 na 3 listopada domyślny koniec kwarantanny przesunie się z 16 na 18 listopada, a automatyczny termin czipowania z 23 na 25 listopada.

Każda ręcznie zmieniona granica kwarantanny zachowuje swoją datę. To samo dotyczy ręcznie wpisanego terminu czipowania, terminu od lekarza i dat wykonanych czynności. Przy konflikcie z innym pobytem albo zapisanym wpisem program wyświetli przyczynę i pozwoli poprawić datę. W kartach z wcześniejszej wersji program rozpoznaje domyślne daty kwarantanny po zgodności z pierwotnym planem i historią zmian. Jeśli historia wskazuje wcześniejszą inną wartość, data pozostaje stała.

Gminę możesz wpisać przy przyjęciu albo później w karcie zwierzęcia. W sekcji **Pobyty** odszukaj właściwą datę przyjęcia i wybierz **Uzupełnij gminę** lub **Zmień gminę**. Aby usunąć błędne przypisanie, wyczyść pole i wybierz **Zapisz dane**. Zmiana dotyczy wyłącznie tego pobytu.

W kartotece zaznacz **Tylko bez zdjęcia**. Możesz połączyć tę opcję z wyszukiwaniem i filtrem **Bieżące pobyty**. Wybierz **Zdjęcie w karcie**, a przy fotografii **Dodaj zdjęcie**, aby zapisać JPEG lub PNG do 24 MiB. Wybór **Zmień zdjęcie** zastępuje bieżącą fotografię. Oryginał oraz podgląd są przechowywane lokalnie w bazie `ewidencja.sqlite3` w katalogu danych aplikacji. Do prób używaj fikcyjnych danych.

### Braki, kwarantanna i terminy

Otwórz **Sprawy placówki → Do uzupełnienia**, aby zobaczyć braki dla całej placówki. Przy każdym zwierzęciu widać liczbę spraw. Rozwiń jego wiersz i kliknij czynność przy odpowiedniej dacie przyjęcia. Program wybierze zakładkę, pobyt i odpowiednie pole. Po przeniesieniu zwierzęcia dodaj w karcie datowany wpis w historii zakwaterowania. Braki w dokumentacji zakończonego pobytu można uzupełnić także po kolejnym przyjęciu zwierzęcia.

Przy każdym przyjęciu psa lub kota program wpisuje **Początek kwarantanny** w dniu przyjęcia i **Zakończenie kwarantanny** 15 dni później. Obie daty można zmienić w **Opiece weterynaryjnej**, w sekcji **Kwarantanna i oznakowanie** wybranego pobytu. Jeśli kwarantanna się przedłuży, przesuń datę zakończenia. W czasie kwarantanny możesz dodawać datowane obserwacje. [Rozporządzenie MRiRW z 7 lutego 2026 r., § 4 ust. 1 pkt 1 lit. d](https://eli.gov.pl/api/acts/DU/2026/154/text.pdf#page=2)

Przy aktualizacji starszych kart program uzupełnia brakujące daty w otwartych pobytach psów i kotów. Jeśli obserwację zapisano po domyślnym końcu kwarantanny, data zakończenia czeka na uzupełnienie w karcie.

W części **Oznakowanie** zapisz wynik sprawdzenia czipa przy przyjęciu. Gdy wybierzesz **Brak czipa** lub **Czip niezgodny**, program zaplanuje czipowanie na 7 dni po zapisanym zakończeniu kwarantanny. Przykładowo, przyjęcie 1 listopada oznacza zakończenie kwarantanny 16 listopada i czipowanie 23 listopada. Po zmianie zakończenia na 19 listopada automatyczny termin przesunie się na 26 listopada. [Rozporządzenie, § 10 ust. 1–2](https://eli.gov.pl/api/acts/DU/2026/154/text.pdf#page=4)

W formularzu oznakowania pole **Planowany termin czipowania** jest już wypełnione, gdy można wyliczyć datę. Aby zmienić plan, wybierz inny dzień w tym samym polu i zapisz oznakowanie. Własny termin pozostaje zapisany przy zmianie dat kwarantanny. Wybierz **Przywróć termin automatyczny**, aby program znów przeliczał datę. Jeśli lekarz zaleci inne postępowanie, rozwiń **Odmienne zalecenie lekarza weterynarii** i zapisz jego treść oraz datę, o ile została wskazana.

Rubryka **Wykonanie czipowania** pozostaje pusta do zabiegu. Po wszczepieniu czipa wpisz faktyczną datę i odczytany numer. Po udostępnieniu danych w zewnętrznej bazie zapisz jej nazwę i faktyczną datę w sekcji **Udostępnienie danych czipa w zewnętrznej bazie**. Schronisko wykonuje tę czynność bezpośrednio w wybranej bazie. Do czasu potwierdzenia aplikacja pokazuje ją w **Do uzupełnienia**. Błędne potwierdzenie można poprawić albo wycofać. [Rozporządzenie, § 11 pkt 1 lit. j i § 12 ust. 3](https://eli.gov.pl/api/acts/DU/2026/154/text.pdf#page=5)

Widok **Terminy** pokazuje terminy szczepień, czipowania i zaleconych kontroli, które już minęły lub przypadają w ciągu najbliższych 7 dni. Późniejszy termin można sprawdzić w karcie. W widoku **Do uzupełnienia** pozostają sprawy wymagające ustalenia faktów, np. wynik sprawdzenia czipa. Dla zwierząt zapisanych jako **Inny gatunek** program wskazuje braki imienia, numeru ewidencyjnego, zdjęcia, miejsca pobytu, kondycji przy przyjęciu i danych przekazania jako dane ewidencyjne schroniska. Dotyczy to również wcześniej zapisanych kart. Przypomnienia o kwarantannie i oznakowaniu dotyczą psów i kotów.

### Szczepienia

W karcie zwierzęcia otwórz **Opieka weterynaryjna → Szczepienia → Dodaj wpis o szczepieniu**. Przy wykonanym szczepieniu podaj datę i zaznacz choroby objęte dawką. Szczepionkę skojarzoną zapiszesz jednym wpisem. Przy szczepieniu z książeczki wybierz **Dokumentacja zewnętrzna** i przepisz datę wykonania. W **Historii szczepień** widać zapisane wpisy także po ponownym przyjęciu. Sprawdzenie brakującej historii znajdziesz w **Do uzupełnienia**. Jeśli kolejna dawka ma wyznaczoną datę, możesz ją sprawdzić w **Terminach szczepień** pod historią. Przy innym gatunku możesz podać nazwę wykonanego szczepienia w opisie.

Jeśli 2 grudnia lekarz zalecił zaszczepić zwierzę 9 grudnia, wybierz **Zalecenie lekarza**. W polu **Kiedy lekarz zalecił szczepienie?** wpisz 2 grudnia, a w polu **Na kiedy lekarz zalecił szczepienie?** wpisz 9 grudnia. Ta druga data pojawi się w terminach szczepień. Możesz też dopisać termin kolejnej dawki przy zapisie szczepienia. Po jej podaniu dodaj **Wykonane szczepienie**. Sprawa znika z poprzedniego terminu, a wcześniejszy wpis nadal jest w historii. Pomyłkę poprawisz przyciskiem **Popraw**.

Przy wściekliźnie możesz osobno zapisać, co udało się potwierdzić o wcześniejszych dawkach. Program wylicza pierwszy termin psa ze znanej daty urodzenia i potwierdzonego braku dawki. Po udokumentowanym szczepieniu psa lub kota wylicza 12 miesięcy od dnia wykonania. Termin zalecony przez lekarza pozostaje widoczny także wtedy, gdy różni się od ustawowego. Przy nieznanej historii lub wieku oszacowanym aplikacja wskazuje, co trzeba ustalić. Po zakończeniu pobytu przypomnienia o szczepieniach znikają z listy placówki. [Ustawa o zdrowiu zwierząt, art. 44](https://eli.gov.pl/api/acts/DU/2025/1795/text.pdf#page=25) · [Rozporządzenie, § 9 i § 11 pkt 5](https://eli.gov.pl/api/acts/DU/2026/154/text.pdf#page=4)

### Wiek i cechy rozpoznawcze

Podczas pierwszego przyjęcia lub później w karcie otwórz **Wiek i cechy rozpoznawcze**. Wpisz znaną datę urodzenia albo wiek, który oszacował lekarz weterynarii lub technik weterynarii, np. „8–10 tygodni”. Przy oszacowaniu możesz podać dzień, którego dotyczyło. Jeśli później poznasz datę urodzenia, wybierz **Edytuj opis** i zmień sposób podania wieku. Program zachowuje wcześniejszą wersję w bazie.

W tej samej sekcji możesz wpisać płeć, rasę lub typ rasy, umaszczenie i znaki szczególne. Jeśli zwierzę obejrzano i nie stwierdzono znaków szczególnych, wybierz przycisk o tej nazwie. Puste pole pozostaje do sprawdzenia. Przy ponownym przyjęciu opis jest już w karcie.

U psów i kotów brakujące pola z tej sekcji tworzą jedną pozycję w **Do uzupełnienia**. Otwiera ona pierwsze brakujące pole. Dla pozostałych gatunków opis jest dostępny do wykorzystania przez placówkę. [Rozporządzenie, § 11 pkt 1 lit. c, e–h](https://eli.gov.pl/api/acts/DU/2026/154/text.pdf#page=5)

### Badania, leczenie i zabiegi

W **Opiece weterynaryjnej** wybierz pobyt, rozwiń **Badania, leczenie i zabiegi** i wybierz **Dodaj czynność**. Przykładowo, po odrobaczeniu wybierz **Odrobaczenie**, podaj datę i opisz, co wykonano. Zalecenie kontroli lub powtórzenia dodaj, gdy lekarz podał termin. Kliknięcie tej pozycji w **Terminach** otworzy formularz wykonania. Zapisz datę i wynik, kiedy kontrola się odbędzie.

Po kastracji lub sterylizacji wybierz wykonany zabieg i podaj jego datę. Jeśli lekarz stwierdził przeciwwskazania, wybierz tę czynność i wpisz treść informacji od lekarza. Dla czynności wykonanej przed przyjęciem możesz wskazać dokumentację zewnętrzną. Po zakończeniu pobytu w historii można nadal uzupełnić czynność wykonaną w jego trakcie. Błędne potwierdzenie kontroli można wycofać w edycji jej wpisu. [Rozporządzenie dotyczące psów i kotów, § 11 pkt 5–6](https://eli.gov.pl/api/acts/DU/2026/154/text.pdf#page=5)

W sekcji **Badania, leczenie i zabiegi → Kastracja i sterylizacja** wpisujesz datę oceny, dojrzałość płciową i ustalony stan po zabiegu. Wykonany zabieg lub stwierdzone przez lekarza przeciwwskazania zapisujesz jako datowany wpis kliniczny. Dla dojrzałego płciowo psa obu płci lub kotki aplikacja pokazuje okres od zakończenia kwarantanny do upływu ośmiu miesięcy od przyjęcia. Przy dojrzałym kocurze wskazuje, że zabieg powinien poprzedzać wydanie. Jeśli brakuje podstaw do ustalenia terminu, karta podaje, co trzeba sprawdzić. [Rozporządzenie, § 9 ust. 5](https://eli.gov.pl/api/acts/DU/2026/154/text.pdf#page=4)

### Masa ciała i kondycja

W **Opiece weterynaryjnej** wybierz pobyt i rozwiń **Masa ciała i kondycja**. Wybierz **Dodaj ważenie**, podaj datę i wynik w kilogramach, np. `4,25` albo `0,082`. Wybierz **Dodaj ocenę kondycji**, aby zapisać osobną, datowaną informację obejmującą stan zdrowia. Obie czynności trafiają do wspólnej historii wybranego pobytu. Dla pobytu obejmującego kilka lat wybierz rok nad listą. Przycisk **Popraw** pozwala skorygować datę lub treść wpisu. Każda korekta zachowuje w bazie poprzednią wersję. Daty wpisów muszą mieścić się w pobycie.

U psów i kotów program pokazuje dwa roczne liczniki. Każdy liczy udokumentowane czynności ze wszystkich pobytów zwierzęcia w tej placówce w wybranym roku kalendarzowym. Ponowny zapis korekty nie zwiększa licznika. Gdy zwierzę wraca w tym samym roku, wcześniejsze ważenie nadal widać w rocznym wyniku. Na liście „Do uzupełnienia” zapis 1/2 oznacza jeden udokumentowany wpis przy rocznej częstotliwości co najmniej dwóch. Inne gatunki mają takie same formularze i historię do wykorzystania przez placówkę.

Przy krótkim zakończonym pobycie aplikacja nie wymaga drugiej czynności tylko po to, aby zamknąć kartę. Jeśli do chwili zakończenia pobytu w ewidencji zwierzęcia brakowało jakiegokolwiek ważenia lub osobnej oceny, pozostaje sprawa do odszukania w dokumentacji. Wpisz tylko znaną datę i faktycznie zapisany wynik. Wcześniejszy pełny rok kalendarzowy spędzony w jednym pobycie pod rządami obecnego rozporządzenia można sprawdzić z listy spraw, jeśli roczny licznik jest poniżej dwóch. Historia jest dostępna również za lata częściowe. Opis kondycji przy przyjęciu i obserwacje z kwarantanny pozostają w swoich rubrykach. [Podstawa i przyjęty sposób liczenia](docs/wymagania-prawne.md#masa-i-kondycja-w-krótkim-lub-ponownym-pobycie)

### Spacery i wybieg

Otwórz **Spacery i wybieg → Zarejestruj wyjście**. Ustaw faktyczną datę i rodzaj wyjścia, zaznacz psy, które wyszły razem, i wybierz **Zapisz wyjście**. Lista obejmuje psy obecne w wybranym dniu, także w dniu przyjęcia lub wydania. Każdy zaznaczony pies otrzyma własny wpis. Możesz przejść do innego działu i wrócić do roboczego wyboru psów i daty w tej samej sesji. Kolejne rzeczywiste wyjście tego samego dnia zapisz oddzielnie. Przy psie bez numeru program pokaże oznaczenie karty, żeby można było rozróżnić psy o tym samym imieniu. Brakujący numer ewidencyjny uzupełnij w karcie psa. Pojawi się również przy wcześniejszych wyjściach.

W karcie psa w **Dane i pobyty → Spacery i wybieg** znajdziesz historię dla wybranego pobytu. W sekcji **Wyjątki od częstotliwości wyjść** wskaż przyczynę, początek i, jeśli jest znany, koniec wyjątku. Kwarantannę program odczytuje z dat wpisanych w zakładce weterynaryjnej. Przy wyborze psów widać wyjątki na dany dzień oraz liczbę wyjść w tygodniu od poniedziałku do niedzieli. Wyjątek dotyczy wymaganej częstotliwości. Każde faktyczne wyjście można zarejestrować.

Aby przygotować wydruk, wybierz **Historia wyjść** i ustaw datę początkową i końcową. Przy zestawieniu **Dokument PDF za ten okres** sprawdź liczbę wpisów i wybierz **Otwórz PDF do wydruku**. W systemowym czytniku wybierz **Drukuj**. Możesz też wybrać **Zapisz PDF**. Obie daty należą do okresu wydruku. Tabela pokazuje po 50 wpisów na stronę. PDF obejmuje wszystkie wpisy z wybranego okresu. W tej samej tabeli przycisk **Popraw** pozwala zmienić datę lub rodzaj wyjścia jednego psa albo unieważnić błędny wpis. Ponowny wydruk uwzględnia korekty. Ewidencja pozostaje dostępna po zamknięciu pobytu. Rozporządzenie określa okres przechowywania na rok od wydania albo śmierci psa. [Rozporządzenie MRiRW z 7 lutego 2026 r., § 6 ust. 1 i 4–5](https://eli.gov.pl/api/acts/DU/2026/154/text.pdf#page=3)

### Zakwaterowanie i wydruki karty

W zakładce **Dane i pobyty** wybierz bieżący pobyt i przy aktualnym miejscu wybierz **Zarejestruj przeniesienie**. Wpisz dzień zmiany oraz identyfikator nowego pomieszczenia, kojca lub klatki. Do skorygowania wpisu początkowego służy **Popraw miejsce przy przyjęciu**. W starszych kartach zmiany bez znanej daty przeniesienia są opisane osobno.

Przy odstępstwie od warunków zakwaterowania psa lub kota wybierz **Dodaj odstępstwo**. Wpisz przyczynę, początek oraz okres ustalony przez lekarza. Faktyczny koniec możesz dopisać później. Wpis pozostaje związany z tym pobytem także po powrocie zwierzęcia. [Rozporządzenie, § 4 ust. 7 i § 11 pkt 8–9](https://eli.gov.pl/api/acts/DU/2026/154/text.pdf#page=5)

W karcie zwierzęcia otwórz **Dokumenty** i wybierz pełną kartę lub dokumentację weterynaryjną. **Otwórz PDF do wydruku** otwiera plik w systemowym czytniku. **Zapisz PDF…** pozwala wskazać folder i zmienić proponowaną nazwę, np. `2026-12-02_Figa_EW-000108_karta.pdf`. Pełna karta obejmuje fotografię, wszystkie pobyty i dane przekazania. Dokumentacja weterynaryjna obejmuje historię czynności według dat. Aby odszukać wypis przekazany odbiorcy, wybierz wydanie według daty i sprawdź zachowaną wersję lub skan.

### Dom tymczasowy

W zakładce **Dane i pobyty** wybierz pobyt zwierzęcia. W części **Dom tymczasowy** zapisz dzień powierzenia, imię i nazwisko osoby prowadzącej dom oraz adres. Gdy zwierzę wróci, wpisz faktyczną datę powrotu. Jeśli opiekę zakończono wydaniem zwierzęcia bezpośrednio z domu tymczasowego, zapisz wydanie przy tym samym pobycie.

W trakcie powierzenia nadal korzystasz z tej samej kartoteki i zakładki **Sprawy**. Jeśli przy powierzeniu karta wskazuje 12 dni od początku kwarantanny i szczepienie za tydzień, oba terminy biegną dalej. Wykonane szczepienie wpisz w zakładce **Opieka weterynaryjna**. Powierzenie dokumentuje miejsce pobytu zwierzęcia. Warunki przeprowadzenia kwarantanny opisuje [§ 4 rozporządzenia MRiRW](https://eli.gov.pl/api/acts/DU/2026/154/text.pdf#page=2).

Na liście psów do grupowego wyjścia oznaczenie **W domu tymczasowym** dotyczy dnia wybranego w formularzu. Adres domu i dane prowadzącego znajdziesz w karcie zwierzęcia i na jej pełnym wydruku.

### Zakończenie pobytu

Na wydruku karty i dokumentacji weterynaryjnej daty kwarantanny przypadające po zakończeniu pobytu lub po dniu wydruku są opisane jako plan. Jeśli zwierzę opuściło schronisko przed planowanym końcem kwarantanny, przy zapisanym początku zobaczysz informację o braku odnotowanego końca.

W zakładce **Dane i pobyty**, przy właściwej dacie przyjęcia, wybierz **Zakończ pobyt**. Wskaż wydanie, śmierć albo zaginięcie i wpisz rzeczywistą datę zdarzenia. Wybierz **Zapisz zakończenie pobytu**, gdy zwierzę wydano, zaginęło lub zmarło. Zapis aktualizuje widok **Bieżące pobyty**. Kartę i historię nadal znajdziesz w **Wszystkie karty**.

Przy wydaniu zaznacz, kto odebrał zwierzę. Przy opcji **Dotychczasowy właściciel odbiera swoje zwierzę** możesz wpisać miejscowość i adres, pod który zwierzę trafia po zwrocie. Pole **Adres przy zwrocie (opcjonalnie)** można też uzupełnić później. Dla osoby nabywającej zwierzę w sekcji **Adres zamieszkania** podaj miejscowość, a obok ulicę, numer domu lub lokalu i kod pocztowy. W miejscowości bez ulic wystarczy numer domu i kod pocztowy obok nazwy miejscowości. Gdy w chwili wprowadzania danych brakuje np. adresu osoby, która je nabyła, wpisz znane dane. Brak pojawi się w **Do uzupełnienia** przy tym pobycie. Przy śmierci dane zakładu możesz dopisać po przekazaniu zwłok. Przy zaginięciu wystarczy data zdarzenia. W starszych kartach z samą datą zakończenia program poprosi o ustalenie, co się stało.

Po zakończonym pobycie, gdy zwierzę ponownie trafia pod opiekę schroniska, wybierz **Przyjmij ponownie** w jego dotychczasowej karcie. W części **Pobyty** wybierz wpis według dat, gminy i sposobu zakończenia. Otworzą się szczegóły wybranego pobytu. Poprzedni pobyt możesz poprawić także po powrocie. Wybierz przy nim **Edytuj dane zakończenia pobytu**. Program zachowuje wcześniejszy wpis przy korekcie i sprawdza datę względem faktycznych czynności i kolejnego przyjęcia. Po odnotowanej śmierci ewentualna pomyłka wymaga skorygowania wpisu przed kolejnym przyjęciem.

### Wypis dla odbiorcy psa lub kota

1. W zakładce **Dane i pobyty** wybierz właściwy pobyt i rozwiń **Wypis dla odbiorcy**. Jeszcze przed wydaniem możesz sprawdzić opis, oznakowanie, kwarantannę, wykonane szczepienia, badania i zabiegi. W podglądzie zobaczysz, których informacji brakuje. Jeśli uzupełnisz kartę, użyj **Odśwież podgląd**. Przycisk **Otwórz podgląd PDF** pokazuje dokument w systemowym czytniku.
2. Przy wydaniu zapisz rzeczywiste zakończenie pobytu. W sekcji wypisu wybierz **Wystaw wypis i zachowaj kopię**. Kopia PDF zostanie zapisana w ewidencji. Możesz otworzyć ją do wydruku albo zapisać osobny plik przez **Zapisz PDF jako…**. Do wydruku potrzebny jest lokalny czytnik PDF.
3. Po wręczeniu wypisu wskaż przekazaną wersję i wpisz rzeczywistą datę. W **Do uzupełnienia** zobaczysz wydania wymagające sprawdzenia kopii lub potwierdzenia jej przekazania.
4. Jeśli później uzupełnisz np. pominięte szczepienie, wybierz **Przygotuj korektę z aktualnych danych**. Każda wersja ma własny PDF i datę przekazania. Otwarcie wcześniejszej wersji odtwarza zachowany plik.

Adres odbiorcy pozostaje w dokumentacji zakończenia pobytu. Wydruk obejmuje informacje wymienione w § 11 pkt 1 i 4–6. Rozporządzenie przewiduje przechowywanie dokumentacji i kopii wypisu przez trzy lata od dnia wydania zwierzęcia. [Rozporządzenie MRiRW, § 12](https://eli.gov.pl/api/acts/DU/2026/154/text.pdf#page=5)

Jeżeli na nowych wypisach ma się pojawiać oznaczenie prowadzącego, otwórz **Ustawienia → Dane placówki na dokumentach**. Wpisz nazwę i pozostałe dane w brzmieniu do wydruku. Podmiot wpisany do KRS może w ten sposób podać m.in. formę prawną, siedzibę, adres, NIP, sąd rejestrowy i numer KRS. Zapisany wcześniej PDF i załączony skan zachowują pierwotną treść. [Zakres wypisu i oznaczenie podmiotu](docs/wymagania-prawne.md)

### Wypis przekazany na papierze

W karcie psa lub kota otwórz **Dane i pobyty**, wybierz pobyt zakończony wydaniem zwierzęcia i rozwiń **Wypis przekazany na papierze**. Wpisz datę, w której odbiorca dostał dokument. Jeżeli wiesz, że wypis przekazano, ale nie znasz dnia, możesz oznaczyć datę jako nieustaloną i uzupełnić ją później.

Wybierz skan PDF albo zdjęcia stron w formacie JPEG lub PNG. Jeden plik może mieć do 32 MiB. Jednorazowo można wskazać do 32 plików o łącznym rozmiarze do 64 MiB. Program zachowa oryginalne pliki przy tym pobycie. Po zapisie możesz otworzyć każdy skan w systemowym czytniku, zapisać go w wybranym miejscu lub dołączyć kolejne strony.

Jeśli kopii jeszcze nie masz, możesz zapisać samo przekazanie i opisać, dlaczego brakuje skanu. W **Do uzupełnienia** pojawi się sprawa prowadząca do tego dokumentu. Dołączenie skanu zamyka sprawę brakującej kopii. Ustalenie daty przekazania zamyka osobną sprawę dotyczącą daty.

### Przeniesienie ewidencji na inny komputer

1. W **Ustawienia → Kopia i przenoszenie danych** wybierz **Eksportuj dane**. Zapisany ZIP zawiera również fotografie, skany, wersje wypisów i historię zmian. Plik zawiera dane osobowe i jest zapisany bez szyfrowania.
2. Na drugim komputerze wybierz **Importuj dane** i wskaż ZIP. Porównaj nazwę placówki, liczbę kart i pobytów w pliku z danymi na komputerze. Na tym etapie możesz wyeksportować dotychczasową ewidencję do osobnego pliku.
3. Wybierz **Zastąp całą ewidencję**, aby wczytać stan z pliku, albo **Anuluj import**, aby zachować obecny stan. Lokalny eksport i import są bezpłatne i działają offline. [Dokumentacja formatu ZIP](docs/format-eksportu.md)

### Zakończenie przechowywania danych osobowych

W zakładce **Dane i pobyty** wybierz zakończony pobyt i rozwiń **Retencja danych pobytu**. Wskaż jedną kategorię i wybierz **Sprawdź zakres i termin**. Przy danych przekazującego podgląd obejmuje bieżący wpis, opis okoliczności i wcześniejsze wersje. Przy odbiorcy obejmuje zapisane wersje wydania. Dane osób prowadzących domy tymczasowe mają osobną kategorię, obejmującą także wcześniejsze wersje wpisów w tym pobycie. W kategorii wypisów zobaczysz liczbę wersji PDF, wpisów papierowych i plików skanów. Dopiero po sprawdzeniu wszystkich podstaw przechowywania potwierdź usunięcie danej kategorii. Zmiana zapisuje się przy wybranym pobycie.

Sprawdź też dane wpisane do innych notatek, wcześniej zapisane pliki, wydruki i niezależne eksporty. Po zamknięciu systemowych czytników uruchom aplikację ponownie, aby wyczyściła swoje tymczasowe podglądy. Na nowy komputer przenieś eksport utworzony po ostatniej decyzji. Na komputerze, który już ją zna, program zablokuje odtworzenie tego pobytu z wcześniejszego pakietu.

## Budowanie i sprawdzenie

Potrzebne są Node z `.nvmrc`, pnpm w wersji podanej w `package.json`, Rust z `rust-toolchain.toml` i narzędzia kompilatora dla systemu. Na Macu użyj Xcode Command Line Tools, na Windows narzędzi MSVC z Windows SDK. [Wymagania Tauri](https://v2.tauri.app/start/prerequisites/)

```sh
pnpm install --frozen-lockfile
pnpm typecheck
pnpm test
cargo test --locked --manifest-path src-tauri/Cargo.toml
pnpm tauri dev
```

Na macOS użyj `pnpm tauri build --ci --bundles dmg -- --locked`. Obraz powstaje w `src-tauri/target/release/bundle/dmg/`. Oba pakiety zawierają migracje i własny silnik SQLite.

Na GitHubie otwórz **Actions → Instalator Windows → Run workflow**. Workflow uruchamia się także po wysłaniu zmian i przy pull requeście. Na maszynie Windows x64 wykonuje testy, buduje instalator NSIS z WebView2, instaluje go w pustym profilu i uruchamia aplikację. Sprawdza, czy powstała spójna baza ze wszystkimi migracjami. Po udanym przebiegu pobierz **ewidencja-windows-x64** z sekcji **Artifacts**.

[Scenariusz odbioru na trzech gatunkach](docs/superpowers/plans/2026-11-30-pierwsze-przyjecie.md#odbiór-przez-użytkownika)
