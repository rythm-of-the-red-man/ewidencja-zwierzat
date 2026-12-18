# Polityka prywatności aplikacji Ewidencja schroniska

**Projekt do zatwierdzenia przed publikacją.**

## Dane w kartotece

Ewidencja schroniska służy do prowadzenia dokumentacji zwierząt i ich pobytów. To placówka decyduje, jakie dane wprowadza i kto może korzystać z kartoteki. W zależności od wpisów mogą to być imiona, nazwiska i adresy osób przekazujących lub odbierających zwierzę, opiekunów tymczasowych i osób wskazanych w dokumentacji. Dane osobowe mogą znaleźć się także w notatkach, skanach, zdjęciach i wypisach dodawanych lub tworzonych przez użytkownika. Placówka wykorzystuje te informacje do dokumentowania przyjęcia, opieki, powierzenia i wydania zwierzęcia.

## Gdzie dane pozostają i komu mogą być udostępniane

Aplikacja zapisuje kartotekę w lokalnej bazie SQLite w katalogu danych użytkownika systemu. Nie wymaga konta w aplikacji, nie synchronizuje rejestru z chmurą, nie korzysta z telemetrii i nie wysyła kartoteki wydawcy. Po instalacji podstawowe funkcje działają bez internetu.

Wybór eksportu, zapisu dokumentu, otwarcia w domyślnym czytniku lub wydruku może utworzyć osobną kopię. Placówka wybiera miejsce docelowe i decyduje, czy przekaże kopię np. odbiorcy zwierzęcia, uprawnionemu organowi lub innej uprawnionej osobie. Aplikacja nie wysyła jej automatycznie. Przy otwieraniu zapisanych wypisów lub skanów może powstać lokalna kopia w katalogu podglądu; aplikacja próbuje usunąć takie kopie przy kolejnym uruchomieniu. Nie usuwa kopii zapisanych przez użytkownika ani kopii utworzonych przez inne programy.

Microsoft Store obsługuje instalację i aktualizacje wydania sklepowego na własnych zasadach. Linki do pomocy lub przepisów otwierają zewnętrzne serwisy, do których stosują się ich własne zasady prywatności. Nie przesyłaj danych z kartoteki w zgłoszeniach pomocy.

## Dostęp, zabezpieczenie i przechowywanie

Aplikacja nie szyfruje samodzielnie bazy, eksportów ZIP ani kopii dokumentów. Placówka powinna ograniczyć dostęp do kont i plików, zabezpieczyć dysk i nośniki kopii szyfrowaniem oraz nie zapisywać eksportów ani dokumentów w miejscach publicznie dostępnych. Pliki zapisane poza aplikacją należy zabezpieczać i usuwać osobno. Wyeksportowanie danych nie usuwa ich z kartoteki.

Upoważniony użytkownik placówki może przeglądać i korygować wpisy w aplikacji, zapisywać dokumenty i eksportować kartotekę. Niektóre wcześniejsze wersje wpisów i wypisów pozostają w historii. Placówka określa zasady dostępu i okresy przechowywania zgodnie z jej obowiązkami. Osoby, których dane wpisano do kartoteki, powinny skontaktować się z odpowiednią placówką w sprawie dostępu do danych, poprawienia ich, usunięcia lub innych praw. Wydawca nie ma dostępu do lokalnej kartoteki i nie może raz wpisanych danych przeglądać ani zmieniać zdalnie.

## Kontakt

Pytania dotyczące działania aplikacji bez danych osobowych można zgłaszać w [publicznym systemie zgłoszeń projektu](https://github.com/rythm-of-the-red-man/ewidencja-zwierzat/issues). Nie dołączaj adresów, dokumentów, kopii kartoteki ani zrzutów z rzeczywistymi danymi. Kontakt z wydawcą w sprawach prywatności: **[uzupełnij niepubliczny kanał kontaktu przed publikacją]**.
