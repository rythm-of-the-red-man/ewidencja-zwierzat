# Podpisywanie wydań macOS

Ten przewodnik jest przeznaczony dla osoby publikującej instalatory. Zwykłe kompilacje lokalne oraz pull requesty nie korzystają z danych Apple.

## 1. Przygotuj certyfikat na Macu

1. W [koncie deweloperskim Apple](https://developer.apple.com/account/) sprawdź aktywne członkostwo w Apple Developer Program i wybierz właściwy zespół. Do utworzenia lokalnego certyfikatu Developer ID potrzebna jest rola **Account Holder**.
2. W Xcode wybierz **Settings → Apple Accounts**, wskaż zespół i otwórz **Manage Certificates**. Użyj istniejącego certyfikatu **Developer ID Application** z kluczem prywatnym albo utwórz go przyciskiem **+**. Jeśli tej opcji brakuje, skorzystaj z [instrukcji wystawienia certyfikatu w portalu Apple](https://developer.apple.com/help/account/certificates/create-developer-id-certificates). Wybierz **Developer ID Application**. Certyfikaty Apple Development, Apple Distribution i Developer ID Installer mają inne zastosowania.
3. W aplikacji **Dostęp do pęku kluczy** wybierz pęk **login** i **Moje certyfikaty**. Po rozwinięciu certyfikatu powinien być widoczny klucz prywatny. Wyeksportuj tę jedną tożsamość do pliku `.p12` poza repozytorium. Ustaw silne, unikatowe hasło eksportu i zachowaj je w menedżerze haseł. Plik `.cer` nie zawiera klucza prywatnego.
4. Na [account.apple.com](https://account.apple.com/) wybierz **Logowanie i zabezpieczenia → Hasła aplikacji → Wygeneruj hasło aplikacji**. Nazwij je np. „Ewidencja GitHub Actions”. Wymaga to uwierzytelniania dwupoziomowego. Zachowaj wygenerowane hasło. [Instrukcja Apple](https://support.apple.com/pl-pl/102654)

## 2. Zapisz sekrety z własnego Terminala

Skrypt wymaga Pythona 3 oraz GitHub CLI zalogowanego przez `gh auth login` na konto z uprawnieniami do środowiska. W katalogu projektu uruchom poniższą komendę, podając własną ścieżkę. Możesz przeciągnąć plik z Findera do Terminala po wpisaniu nazwy skryptu i spacji.

```bash
python3 scripts/configure-macos-signing.py "$HOME/Downloads/DeveloperID.p12"
```

Skrypt sprawdzi reguły [środowiska macos-signing](https://github.com/rythm-of-the-red-man/ewidencja-zwierzat/settings/environments), poprosi o hasło eksportu, e-mail konta Apple i **hasło aplikacji**. Nigdy nie podawaj głównego hasła konta Apple. Po potwierdzeniu skrypt przekaże wartości przez standardowe wejście do `gh secret set` i sprawdzi nazwy zapisanych sekretów. Nie umieszczaj pliku, haseł ani ich zakodowanych wartości w repozytorium, czacie lub zgłoszeniu.

| Sekret środowiska | Zawartość |
| --- | --- |
| `APPLE_CERTIFICATE` | Plik P12 zakodowany jako Base64 |
| `APPLE_CERTIFICATE_PASSWORD` | Hasło eksportu P12 |
| `APPLE_ID` | E-mail konta Apple |
| `APPLE_PASSWORD` | Hasło aplikacji do notaryzacji |

Identyfikator zespołu jest odczytywany z certyfikatu. Środowisko musi dopuszczać wyłącznie gałąź `main` i tagi `v*.*.*`. Ogranicz uprawnienia do zapisu na tych referencjach do zaufanych osób. Własny fork wymaga osobnej konfiguracji środowiska i zmiany stałej `REPO` w skrypcie.

## 3. Wykonaj próbę bez publikacji

Po włączeniu zmian do `main` otwórz [Actions → Instalatory Ewidencji](https://github.com/rythm-of-the-red-man/ewidencja-zwierzat/actions/workflows/windows.yml). Wybierz **Run workflow**, gałąź **main** i zaznacz **Podpisz i sprawdź DMG z main bez publikacji**. Ta próba wysyła obraz do Apple w celu notaryzacji. Gotowy DMG znajdziesz w artefakcie **ewidencja-macos-arm64**. Nie powstaje wydanie GitHub Releases. Plik pośredni `macos-app-for-signing` nie służy do instalacji.

Pobierz zweryfikowany DMG na drugi komputer z układem Apple. Otwórz obraz, przeciągnij aplikację do folderu Aplikacje, wysuń obraz i uruchom program z Aplikacji. Jeśli macOS zgłasza uszkodzenie, zachowaj komunikat i sprawdź wynik zadania `sign-macos`. Nie wyłączaj Gatekeepera.

## 4. Publikuj kolejne wersje

Wypchnij [tag odpowiadający wersji aplikacji](../CONTRIBUTING.md#publikacja-instalatorów-dla-schronisk). Oddzielny runner podpisuje aplikację z włączonym Hardened Runtime oraz obraz DMG. Do Apple wysyła gotowy DMG. Po akceptacji dołącza potwierdzenie notaryzacji do obrazu i sprawdza podpisy oraz ocenę Gatekeepera dla obrazu i aplikacji odczytanej z niego. Pęk kluczy jest tymczasowy. Błąd na dowolnym etapie blokuje publikację obu instalatorów.

Jeśli certyfikat wygaśnie albo hasło aplikacji zostanie unieważnione, przygotuj nowe dane i ponów konfigurację. Jeśli Apple zwróci status `Invalid`, odczytaj identyfikator zgłoszenia z logu i pobierz raport przez `xcrun notarytool log`. Po wysłaniu pliku do Apple zadanie `sign-macos` zapisuje identyfikator zgłoszenia, a GitHub przechowuje przez siedem dni zaszyfrowany obraz w artefakcie `pending-macos-…`. Do czasu zakończenia weryfikacji zachowaj to samo hasło aplikacji. Zmiana tego hasła uniemożliwi odszyfrowanie wcześniejszego obrazu.

### Jeśli Apple potrzebuje więcej czasu

Gdy `verify-macos` przekroczy limit oczekiwania, otwórz **ten sam przebieg** w Actions i ponów tylko nieudane zadania (**Re-run failed jobs**). Weryfikacja użyje tego samego zgłoszenia i sprawdzi sumę SHA-256 obrazu. Nie wybieraj ponownego wykonania wszystkich zadań, bo utworzy to nowy obraz. Do instalacji służy tylko końcowy artefakt **ewidencja-macos-arm64**.

Jeżeli utracono wcześniejszy DMG, na przykład po wygaśnięciu artefaktu, można rozpocząć nową próbę ręczną z `main` i podać poprzedni identyfikator Apple w polu `previous_submission`. Przed wysłaniem nowego obrazu skrypt sprawdzi stan poprzedniego zgłoszenia tej wersji. Przy odrzuceniu przerwie pracę. Nowy podpis z datą tworzy inny plik, który wymaga osobnej notaryzacji.

[Dokumentacja Apple o pakowaniu i notaryzacji](https://developer.apple.com/documentation/xcode/packaging-mac-software-for-distribution) · [Certyfikaty na runnerach GitHub Actions](https://docs.github.com/en/actions/how-tos/deploy/deploy-to-third-party-platforms/sign-xcode-applications)
