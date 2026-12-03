# Ewidencja schroniska na jednym komputerze

Projekt do zatwierdzenia · 30 listopada 2026 r.

## Zakres pierwszej wersji

Bezpłatna aplikacja desktopowa na macOS i Windows z publicznym kodem źródłowym i dokumentacją użytkownika. Jeden pracownik prowadzi ewidencję jednej placówki na jednym komputerze. Tauri uruchamia aplikację, a SQLite przechowuje dane lokalnie. Przyjmowanie zwierząt, drukowanie oraz ręczny eksport i import danych placówki działają bez internetu. Obsługa rozszerzeń i rozliczeń z gminą jest przewidziana na później. Oba wydania obsługują te same czynności i format danych. Sposób budowania pakietów opisuje [brief techniczny](../../brief-techniczny.md).

Zakres danych, warunki zastosowania i podstawy prawne opisuje [wykaz wymagań prawnych](../../wymagania-prawne.md). Przy wydaniu danej wersji trzeba sprawdzić obowiązujące wtedy przepisy. Instrukcja dostępna publicznie opisze instalację, codzienne czynności, znaczenie komunikatów, wydruki, archiwizację oraz przenoszenie ewidencji między instalacjami.

## Od czego pracownik zaczyna

Rozważaliśmy kartotekę jako ekran startowy oraz wspólną listę „Do zrobienia”. Kartoteka ułatwia odnalezienie konkretnego zwierzęcia przy przyjęciu lub po spacerze. Lista sprawdza się przy planowaniu pracy dla całej placówki. Przyjmujemy kartotekę z widoczną liczbą braków i zbliżających się terminów. W widoku „Do uzupełnienia” każde zwierzę ma rozwijany wiersz z liczbą spraw. Wybranie sprawy otwiera odpowiednie pole we właściwym pobycie. Z karty zwierzęcia pracownik widzi sprawy dotyczące jego pobytów.

## Jedno zwierzę i jego kolejne pobyty

Przy zakładaniu karty pracownik wybiera w polu „Gatunek” jedną z opcji „Pies”, „Kot” lub „Inny gatunek”. Początkowo pole jest puste. Przy „Innym gatunku” pracownik wpisuje nazwę, np. „królik”. Kartoteka pokazuje ją na liście i w karcie zwierzęcia. Przy ponownym przyjęciu gatunek jest już w karcie. Wspólna ewidencja przyjęć obejmuje wszystkie gatunki. Zakres obecnie opisanych reguł prawnych obejmuje psy i koty. Przy pozostałych gatunkach karta informuje o zakresie dostępnych reguł.

1. Pracownik wyszukuje zwierzę po numerze ewidencyjnym lub czipie. Powrót rozpoznanego zwierzęcia otwiera nowy pobyt w tej samej karcie. Zwierzę może mieć jeden otwarty pobyt. Numer ewidencyjny placówki oraz czip służą do wyszukiwania, a wewnętrzny identyfikator utrzymuje powiązania także po korekcie numeru.
2. Zapis przyjęcia wprowadza zwierzę do stanu schroniska z faktyczną datą przyjęcia. Korekta tej daty aktualizuje domyślne daty kwarantanny oraz zależny termin czipowania. Ręczne terminy i udokumentowane czynności zachowują swoje daty. Można zapisać dane już znane, a pozostałe uzupełniać. Data, kondycja przy przyjęciu, zakwaterowanie i dane podmiotu przekazującego należą do konkretnego pobytu. Gminę związaną z pobytem pracownik może wskazać przy przyjęciu, uzupełnić lub skorygować później w karcie tego pobytu. Nieznana data urodzenia i fachowo oszacowany wiek mają odrębne znaczenie.
3. Podczas pobytu pracownik rejestruje zdjęcie, okres kwarantanny i obserwacje, pomiary masy i osobne oceny kondycji, szczepienia, leczenie, zabiegi, zalecenia lekarza, oznakowanie i zmiany miejsca pobytu. Zakaz lub wyjątek dotyczący zwierzęcia ma przyczynę i, jeśli jest znany, okres obowiązywania. Nowy pomiar czy przeniesienie ma własną datę. Korekta pomyłki zachowuje ślad poprzedniego wpisu.
4. Spacer można zapisać dla jednego psa lub za jednym razem dla wybranej grupy. Po sprawdzeniu daty pracownik zatwierdza psy, które rzeczywiście wyszły. Każdy dostaje własny wpis, widoczny w karcie i w ewidencji wyjść. Ponowne otwarcie lub wydruk ewidencji korzysta z tych samych danych.
5. Kartoteka pozwala wyszukać zwierzęta według gminy, gatunku, daty przyjęcia, daty wydania, pobytu w okresie lub stanu na koniec dnia. Pies przyjęty 28 października i wydany 12 listopada należy do listopadowych pobytów i wydań. Przy obliczaniu stanu na koniec 12 listopada jest już poza schroniskiem. Jego kolejny pobyt może być powiązany z inną gminą.

## Braki i terminy

Każdy komunikat wskazuje zwierzę, pobyt, czynność do wykonania i dane, z których wynika. Przy obowiązku prawnym można sprawdzić źródło, a przy terminie zaleconym indywidualnie odczytać zalecenie lekarza. Pracownik przechodzi z komunikatu do właściwego wpisu. Jego uzupełnienie lub poprawienie aktualizuje obie listy.

| Co wiadomo z karty | Zachowanie aplikacji |
|---|---|
| W karcie psa lub kota brakuje zdjęcia | Pokazuje „Dodaj zdjęcie”. |
| W karcie psa lub kota brakuje historii szczepień | Wskazuje, co trzeba ustalić, żeby wyliczyć termin. |
| Psa przyjęto 16 listopada bez zgodnego czipa | Przypisuje kwarantannę od 16 listopada do 1 grudnia i planuje czipowanie na 8 grudnia. Obie daty kwarantanny są edytowalne. Zmiana końca przelicza automatyczny termin czipowania. Pracownik może zmienić datę bezpośrednio w polu planowanego terminu oraz odnotować odmienne zalecenie lekarza. Faktyczna data wykonania i numer czipa pozostają puste do wpisania po zabiegu. Przekazanie informacji do zewnętrznej bazy ma osobne potwierdzenie z nazwą bazy i datą. |
| Psa lub kota zważono raz w roku | Pokazuje jeden z dwóch pomiarów wymaganych w roku. Oceny kondycji mają własny licznik. |
| Zamknięto pobyt | Kończy przypomnienia o przyszłej opiece w tym pobycie. Nierozwiązane braki w jego dokumentacji pozostają dostępne na wspólnej liście i w archiwum. Nowe przyjęcie otwiera osobny zestaw spraw. |

Reguły uwzględniają gatunek, płeć, dojrzałość, stan kwarantanny i mające zastosowanie wyjątki. Każda reguła ma wskazane gatunki, do których się odnosi. Zestaw terminów i obowiązków zależnych od zdarzenia określa wykaz prawny. Data zalecana przez lekarza, data wyliczona z przepisu i data wykonania są rozróżnialne. Proponowane wyprzedzenie widoku zbliżających się terminów to 7 dni. Wszystkie znane przyszłe terminy można sprawdzić w karcie.

## Przygotowanie i zapis wydania

**Przed wydaniem** pracownik wpisuje dane odbiorcy, sprawdza braki istotne dla wydania i widzi podgląd wypisu. Podgląd pozostawia pobyt otwarty. Brak adresu nabywcy dotyczy dokumentacji wydania. Adres nie należy do treści wypisu dla odbiorcy. [Zakres wypisu, § 12](https://eli.gov.pl/api/acts/DU/2026/154/text.pdf#page=5)

**Gdy zwierzę już opuściło schronisko**, pracownik może zapisać rzeczywistą datę wydania mimo niepełnej dokumentacji. Ten zapis zamyka pobyt i aktualizuje liczbę obecnych zwierząt. Brak adresu nadal widać na liście z odnośnikiem do zakończonego pobytu. Późniejsze uzupełnienie usuwa tę pozycję z listy.

**Wypis.** Przy wydaniu pracownik przygotowuje wypis w ustawowym zakresie i zachowuje jego kopię. Proponujemy odróżnić podgląd, zachowaną treść dokumentu i faktyczne przekazanie wypisu. Potwierdzenie przekazania odnosi się do konkretnej wersji. Samo zamknięcie pobytu ani uruchomienie drukowania nie potwierdza przekazania dokumentu.

**Uzupełnienie po fakcie.** Jeżeli wypis przekazano na papierze, pracownik może zapisać ten fakt i dołączyć posiadaną kopię. Jej brak pozostaje widoczny, także gdy pracownik opisze, że nie udało się jej odzyskać. Jeśli dokumentu w ogóle nie przekazano, pracownik może później sporządzić i przekazać go z rzeczywistymi datami. W historii pozostaje widoczne opóźnienie. Przy nieznanym przebiegu zdarzeń pozostaje sprawa do wyjaśnienia.

**Propozycja dotycząca korekt.** Uzupełnienie adresu odbiorcy zmienia dane wydania. Gdy korekta dotyczy treści już przekazanego wypisu, np. dopisano pominięte szczepienie, pracownik może świadomie wystawić poprawioną wersję i odnotować jej przekazanie. Oryginał i poprawiona wersja mają osobne kopie oraz daty. Ponowny wydruk wybranej kopii odtwarza jej pierwotną treść.

**Śmierć lub zaginięcie.** Pracownik wpisuje faktyczne zdarzenie i datę. Zwierzę opuszcza stan obecnych. Przy śmierci dane zakładu odbierającego zwłoki można dopisać po odbiorze. Brakujące dane są wtedy dostępne w zamkniętym pobycie. Odnalezione zwierzę, które wraca do schroniska, otrzymuje kolejny pobyt w tej samej karcie.

**Dom tymczasowy.** Pracownik zapisuje przy właściwym pobycie datę umieszczenia zwierzęcia, imię i nazwisko osoby prowadzącej dom oraz adres. Powrót uzupełnia przy tym samym wpisie. Podczas powierzenia zwierzę nadal ma otwarty pobyt i te same wymagania dokumentacyjne. Termin szczepienia pozostaje na liście spraw aż do wykonania lub udokumentowanej zmiany przewidzianej w kartotece. Wydanie lub śmierć zwierzęcia w domu tymczasowym można zarejestrować bez wpisywania powrotu.

## Kontrola i archiwum

Darmowa wersja obsługuje wydruk karty zwierzęcia, ewidencji wyjść, prowadzonej elektronicznie dokumentacji opieki weterynaryjnej i wypisu. Przy przemieszczaniu zwierzęcia między zakładami można podać numery zakładów i powiązać dokument towarzyszący z pobytem. Zakres danych zależny od statusu placówki opisano w wykazie prawnym. Instrukcja wskazuje obowiązki prowadzone poza kartoteką, m.in. dokument handlowy przy przewozie zwłok.

Przy zakończonym pobycie pracownik wybiera dane przekazującego, odbiorcy, osób prowadzących domy tymczasowe albo archiwalne wypisy ze skanami. Sprawdza zakres i wszystkie podstawy przechowywania, po czym potwierdza trwałe usunięcie jednej kategorii. Wybór dotyczy także jej wcześniejszych wersji w tym pobycie. Przenosząc ewidencję na inny komputer, pracownik używa eksportu sporządzonego po decyzji. [Okresy przechowywania](../../wymagania-prawne.md)

## Bezpłatne przenoszenie ewidencji

Polecenie „Eksportuj dane” zapisuje na żądanie pracownika jeden plik we wskazanym miejscu. Obejmuje pełną ewidencję placówki, w tym kartoteki zwierząt, wszystkie pobyty i zdarzenia, dane przekazujących i odbiorców, zdjęcia, załączniki oraz zachowane wersje wypisów i informacje o ich przekazaniu. Niepełne karty można przenieść w takim stanie, w jakim zapisano je w schronisku.

„Importuj dane” pozwala wczytać ten plik później, również na nowym komputerze z drugim systemem. Schronisko może przenieść dane z macOS na Windows i z Windows na macOS. Eksport i import pozostają dostępne bez opłaty, konta i internetu, także po zakończeniu korzystania z płatnej usługi. Instrukcja opisze format pliku, przebieg importu i przegląd danych przy wczytaniu starszego eksportu.

Import do używanej instalacji zastępuje całą dotychczasową ewidencję danymi z wybranego pliku. Pracownik widzi nazwę placówki, datę eksportu i liczbę kart w pliku oraz bieżącej ewidencji. Może najpierw wyeksportować obecny stan. Podmiana wymaga potwierdzenia. Anulowanie albo błąd odczytu pozwala dalej pracować z dotychczasowymi danymi.

## Płatna usługa kopii zapasowych

Schronisko może w przyszłości wykupić przechowywanie i odzyskiwanie kopii zapasowych na serwerze prowadzonym przez autora programu. Przesyłanie danych wymaga włączenia opłaconej usługi przez placówkę. Sposób uruchamiania kopii, czas ich przechowywania, cena i warunki dostępu po wygaśnięciu opłaty należą do projektu usługi. Pierwsza wersja aplikacji pozwala przenosić dane lokalnie.

## Scenariusze odbioru

- Przyjęcie psa, kota i królika daje trzy zwierzęta w kartotece. Po ponownym otwarciu kart nazwy gatunków są widoczne. Dodanie zdjęcia kotu zamyka brak w jego karcie. Królik nie dostaje przypomnień przewidzianych dla psów lub kotów. Nowy pomiar lub wpis o szczepieniu jest widoczny przy zwierzęciu i na odpowiednim wydruku.
- Wpis spaceru grupowego trafia do każdego zaznaczonego psa. Zwierzę z prawidłowo odnotowanym wyjątkiem ma uwzględnioną przyczynę przy ocenie tygodniowej liczby wyjść.
- Wydanie bez adresu zamyka pobyt. Pracownik znajduje brak następnego dnia oraz po ponownym przyjęciu tego samego psa. Uzupełnienie adresu poprzedniego odbiorcy nie zmienia aktualnego pobytu ani treści przekazanej kopii wypisu.
- Przerwane drukowanie pozwala ponowić wydruk i ustalić, czy dokument przekazano. Pojedyncze zdarzenie wydania zamyka pobyt tylko raz.
- Późniejsze dołączenie papierowej kopii wskazuje faktyczną datę przekazania, o ile jest znana. Przy błędzie w treści wypisu da się odtworzyć oryginał oraz treść później sporządzonej korekty.
- Śmierć można wpisać w dniu zdarzenia, a odbiorcę zwłok po ich przekazaniu. Dla zaginięcia program zapisuje datę utraty. Każde zdarzenie ma właściwy wpływ na stan dzienny.
- Pracownik eksportuje ewidencję i importuje ją na czystej instalacji bez internetu i konta. Scenariusz obejmuje przeniesienie z macOS na Windows oraz z Windows na macOS. Dostępne są oba pobyty tego samego zwierzęcia, przypisane gminy, zdjęcia, dane do uzupełnienia, oryginalne wypisy i ich korekty. Wydruki używają polskiego zapisu dat.
