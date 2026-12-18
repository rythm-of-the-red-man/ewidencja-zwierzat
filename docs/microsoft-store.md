# Microsoft Store — pierwsze zgłoszenie

Pierwsze wydanie w Sklepie: bezpłatna aplikacja MSIX dla Windows 11 x64, opis po polsku, rynek Polska. Dotychczasowy instalator NSIS nie jest pakietem do tego zgłoszenia.

## Konto i tożsamość pakietu

1. Właściciel projektu wybiera wydawcę. Konto **Individual** jest przeznaczone dla osoby publikującej poza działalnością zawodową lub gospodarczą; **Company** — dla zarejestrowanego podmiotu, który ma być wydawcą. Microsoft nie przewiduje konwersji konta indywidualnego na firmowe.
2. Zacznij od [rejestracji wydawcy Microsoft Store](https://storedeveloper.microsoft.com/) i przejdź weryfikację tożsamości w Partner Center. Nie przekazuj dokumentów tożsamości, kodów logowania ani haseł w repozytorium lub na czacie. [Instrukcja Microsoft](https://learn.microsoft.com/en-us/windows/apps/publish/partner-center/open-a-developer-account)
3. W **Apps and games** utwórz produkt **MSIX or PWA app** i zarezerwuj nazwę **Ewidencja schroniska**. W **Product management → Product identity** skopiuj `Package/Identity/Name` i `Package/Identity/Publisher` dokładnie tak, jak widnieją w panelu. Te publiczne identyfikatory są potrzebne do manifestu; nie zastępuj ich identyfikatorem Tauri `pl.ewidencjaschroniska.desktop`. [Wymagania pakietu](https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msix/app-package-requirements)

### Gdy weryfikacja zatrudnienia trwa

W **Account settings → Legal info → Verification Summary** sprawdź status **Employment verification**. **In Progress – Microsoft Action** oznacza, że Microsoft sprawdza zgłoszenie; nie musisz nic dosyłać. Przy **User Action Needed** postępuj według komunikatu w panelu. Microsoft podaje zwykle 3–5 dni roboczych dla weryfikacji, ale termin zależy od konta. [Statusy i terminy weryfikacji](https://learn.microsoft.com/en-us/partner-center/enroll/understand-the-verification-process)

Jeśli panel pozwala już zarezerwować nazwę i pokazuje **Product identity**, zapisz oba identyfikatory. Jeśli nie, poczekaj na dostęp; nie podstawiaj fikcyjnej tożsamości w pakiecie do wysłania. W międzyczasie można wykonać zrzuty na obecnym wydaniu Windows, zatwierdzić tekst polityki i przygotować pytanie do pomocy Microsoft.

## Treść zgłoszenia (pl-PL)

**Nazwa:** Ewidencja schroniska

**Krótki opis:** Prowadź kartotekę zwierząt w schronisku — od przyjęcia po wydanie. Program działa lokalnie i nie wymaga konta.

**Opis:** Ewidencja schroniska to bezpłatny program dla polskich schronisk dla zwierząt. Na jednym komputerze prowadzisz kartotekę zwierząt i historię ich pobytów. Zapisujesz przyjęcia, opiekę, leczenie, spacery i wydania. Lista „Do uzupełnienia” pomaga sprawdzić terminy i braki. Możesz przygotować wypis PDF do wydruku oraz zapisać lokalną kopię całej ewidencji do przeniesienia lub przywrócenia. Po instalacji program działa bez internetu i nie wysyła kartoteki do chmury.

**Pomoc:** [instrukcja użytkownika](https://github.com/rythm-of-the-red-man/ewidencja-zwierzat/blob/main/docs/instrukcja-uzytkownika.md) · [zgłoszenia problemów](https://github.com/rythm-of-the-red-man/ewidencja-zwierzat/issues). Zgłoszenia są publiczne; do odtworzenia błędu używaj wyłącznie fikcyjnych danych.

**Prywatność:** [projekt polityki](polityka-prywatnosci.md). Przed zgłoszeniem zatwierdź tekst i opublikuj go pod publicznym adresem HTTPS bez logowania. Zweryfikuj ten adres w oknie prywatnym i dodaj go do Partner Center.

**Klasyfikacja wiekowa:** wypełnij właściwy kwestionariusz w Partner Center na podstawie zgłaszanego pakietu. Do weryfikacji: brak reklam, zakupów, publicznych profili, czatu i udostępniania treści między użytkownikami w aplikacji; lokalne wprowadzanie zdjęć i dokumentów oraz odnośniki otwierane w zewnętrznej przeglądarce. Nie deklaruj konkretnej klasyfikacji przed wynikiem kwestionariusza.

### Materiał do zrzutów ekranu

Zrób zrzuty na osobnym koncie testowym w Windows 11, z polskim interfejsem i pustą kartoteką. Skorzystaj z [przebiegu odbiorowego](testy-wydania.md), np. fikcyjnych kart Łatki i Żurka. Do zdjęć zwierząt użyj materiałów z prawem do publikacji, bez osób, identyfikatorów placówek i widocznych danych kontaktowych. Nie używaj prawdziwej kartoteki, rzeczywistych adresów ani skanów.

| Ekran | Podpis |
| --- | --- |
| Kartoteka z przykładowymi kartami | Znajdź zwierzę i otwórz historię jego pobytów. |
| Karta zwierzęcia z wpisami opieki | Zapisuj opiekę, szczepienia i zdarzenia w trakcie pobytu. |
| Do uzupełnienia z przykładowymi terminami | Sprawdź najbliższe terminy i brakujące informacje. |

Przed dodaniem do Sklepu obejrzyj pełne obrazy: bez danych konta systemowego, powiadomień i okien z danymi osobowymi. Zrzuty wykonaj z rzeczywistej wersji aplikacji, nie z projektu graficznego.

## Bramka prywatności przed zgłoszeniem

[Polityka Microsoft Store, § 10.5](https://learn.microsoft.com/en-us/windows/apps/publish/store-policies#105-personal-information) wymaga publicznej polityki prywatności dla aplikacji Win32 oraz bezpiecznego przechowywania danych osobowych z użyciem nowoczesnej kryptografii. Brak transmisji do wydawcy nie eliminuje tych wymagań.

| Obszar | Stan obecny i następny krok |
| --- | --- |
| Baza SQLite | Zwykła lokalna baza bez szyfrowania przez aplikację. Uwzględnij też robocze pliki bazy przy aktualizacji. |
| Kopia ewidencji | ZIP bez szyfrowania; zapis i walidacja używają pliku tymczasowego w katalogu docelowym. Kopie można przenieść poza chroniony dysk. [Format eksportu](format-eksportu.md) |
| PDF i skany | Zapis i otwieranie tworzą nieszyfrowane pliki. Aplikacja przy następnym uruchomieniu próbuje posprzątać swoje kopie z katalogu podglądu; nie kontroluje kopii zapisanych przez użytkownika, czytnik ani system drukowania. |
| Sieć i pomoc | Kartoteka nie trafia do wydawcy. Linki do pomocy i prawa otwierają zewnętrzne serwisy; zgłoszenia są niezależne od aplikacji. |

**Otwarte przed zgłoszeniem:** ustal z Microsoft, czy w tym scenariuszu wystarczy szyfrowanie na poziomie systemu i jakie warunki muszą spełniać baza, pliki robocze, kopie oraz podglądy. Nie zakładaj, że każdy komputer ma aktywny BitLocker ani że chroni on pliki wyeksportowane na inne nośniki. Jeśli wymagania nie są spełnione, zaprojektuj i przetestuj zabezpieczenia przed zgłoszeniem. Ostrzeżenie w polityce prywatności nie zastępuje technicznego zabezpieczenia.

### Gotowe pytanie do pomocy Microsoft (EN)

> We plan to submit a free Win32 desktop app as an MSIX for Windows 11. It works offline and stores shelter records that may include names, postal addresses, and document scans. It does not send registry data to the publisher. Under Microsoft Store Policy 10.5, would requiring and verifying Windows device encryption for the local SQLite database, its journal and migration files, and the per-user preview cache satisfy the at-rest requirement? Is application-level encryption required instead? What does the policy require for user-initiated exports to a chosen folder or removable drive (a backup ZIP or an ordinary PDF), given that a PDF may also be opened in an external reader for printing? Please distinguish app-managed storage and temporary files from files explicitly saved by the user. We can provide further technical details without sharing any registry data.
