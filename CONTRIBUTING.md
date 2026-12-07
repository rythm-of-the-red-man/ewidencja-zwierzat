# Jak dołączyć do projektu

Pierwszą poprawką może być instrukcja do niejasnego pola, opis błędu zauważonego w schronisku albo zmiana w kodzie. Dokumentacja i zgłoszenia są po polsku. Opiekun projektu przegląda pull requesty i decyduje o ich włączeniu do `main`.

## Zgłoszenie problemu

Sprawdź, czy problem jest już opisany. Podaj wersję aplikacji, system operacyjny, kroki, oczekiwany wynik i to, co się stało. W publicznym zgłoszeniu używaj fikcyjnych danych. Jeśli potrzebny jest zrzut ekranu, odtwórz problem w testowej kartotece. Prawdziwe wypisy, skany i eksporty ZIP zawierają dane osobowe. [Zgłoszenia projektu](https://github.com/rythm-of-the-red-man/ewidencja-zwierzat/issues)

Jeśli proponujesz zmianę reguły ewidencji, np. wyliczania terminu czipowania, dołącz źródło przepisu i jeden konkretny przykład z datami. Możesz też zgłosić problem bez proponowania rozwiązania. [Wymagania uwzględnione w kartotece](docs/wymagania-prawne.md)

## 1. Przygotuj własną gałąź

Na stronie projektu wybierz **Fork**. W poleceniu poniżej zastąp `TWOJ-LOGIN` nazwą swojego konta. `origin` będzie wskazywać Twój fork, a `upstream` główne repozytorium.

```sh
git clone https://github.com/TWOJ-LOGIN/ewidencja-zwierzat.git
cd ewidencja-zwierzat
git remote add upstream https://github.com/rythm-of-the-red-man/ewidencja-zwierzat.git
git fetch upstream
git switch --no-track -c pierwsza-poprawka upstream/main
```

Jeśli poprawiasz tylko tekst, przejdź do punktu 3.

## 2. Uruchom aplikację

Zainstaluj Git, Node.js w wersji wskazanej w [`.nvmrc`](.nvmrc) oraz Rust przez [rustup](https://rustup.rs/). W katalogu projektu rustup dobierze kompilator z pliku [`rust-toolchain.toml`](rust-toolchain.toml).

- **Na macOS** zainstaluj Xcode Command Line Tools poleceniem `xcode-select --install`, jeśli jeszcze ich nie masz.
- **Na Windows 11 x64** zainstaluj Visual Studio Build Tools z pakietem **Desktop development with C++** i Windows SDK oraz środowisko Microsoft Edge WebView2 Runtime. Użyj zestawu narzędzi Rust dla MSVC. Polecenia projektu możesz uruchamiać w PowerShell. [Wymagania systemowe Tauri](https://v2.tauri.app/start/prerequisites/)

Wersję pnpm przypina pole `packageManager` w [`package.json`](package.json). Zainstaluj ją i pobierz zależności, wykonując poniższe polecenia w katalogu głównym projektu.

```sh
npm install --global pnpm@10.23.0
pnpm install --frozen-lockfile
```

**Jeśli na tym komputerze jest kartoteka schroniska, uruchom wersję roboczą na osobnym koncie systemowym.** Oba wydania używają tego samego identyfikatora aplikacji i mogą otworzyć tę samą bazę na danym koncie. Do prób używaj fikcyjnych zwierząt.

```sh
pnpm tauri dev
```

Po pierwszej kompilacji otworzy się okno **Ewidencja schroniska**. Na nowym koncie systemowym kartoteka powinna być pusta. Możesz przyjąć fikcyjne zwierzę i wyszukać je po numerze. Aby zatrzymać proces deweloperski, naciśnij **Ctrl+C** w terminalu.

## 3. Wprowadź i sprawdź zmianę

| Obszar | Gdzie pracować |
|---|---|
| Interfejs Vue i TypeScript | [`src/App.vue`](src/App.vue) zawiera główną nawigację. W [`src/registry/`](src/registry/) są formularze, logika widoków i testy Vitest. |
| Logika aplikacji i baza SQLite | Kod Rust znajduje się w [`src-tauri/src/`](src-tauri/src/), migracje Diesel w [`src-tauri/migrations/`](src-tauri/migrations/), a testy integracyjne w [`src-tauri/tests/`](src-tauri/tests/). |
| Dokumentacja | Zacznij od [instrukcji dla schroniska](docs/instrukcja-uzytkownika.md). Kontekst zmian opisują [brief funkcjonalny](docs/superpowers/specs/2026-11-30-ewidencja-jednostanowiskowa.md), [brief techniczny](docs/brief-techniczny.md) i [przegląd użyteczności](docs/przeglad-ux.md). |

Przy poprawce dokumentacji przeczytaj zmieniony fragment w podglądzie Markdown, otwórz jego odnośniki i porównaj nazwy przycisków z aplikacją. Przy zmianie kodu poniższe polecenia sprawdzają typy, testy interfejsu oraz logikę Rust i bazę.

```sh
pnpm typecheck
pnpm test
cargo test --locked --manifest-path src-tauri/Cargo.toml
```

Jeżeli zmiana dotyczy już zapisanych danych, sprawdź odczyt kartoteki ze starszej wersji. Do próby przenoszenia danych i odbioru na obu systemach służą [format eksportu](docs/format-eksportu.md) i [scenariusze testowe wydania](docs/testy-wydania.md).

## 4. Wyślij pierwszy pull request

Poniższy przykład dotyczy poprawki instrukcji. Przy innej zmianie podaj ścieżki do plików, które chcesz wysłać.

```sh
git diff
git add docs/instrukcja-uzytkownika.md
git diff --staged
git commit -m "Doprecyzuj instrukcję przyjęcia zwierzęcia"
git push -u origin pierwsza-poprawka
```

Otwórz swój fork na GitHubie i wybierz **Compare & pull request**. Jako gałąź docelową ustaw **rythm-of-the-red-man/ewidencja-zwierzat → main**, a jako źródło **swój fork → pierwsza-poprawka**. Opisz problem, zmianę i sposób jej sprawdzenia. Jeżeli istnieje powiązane zgłoszenie, dodaj jego numer. Wyślij PR przyciskiem **Create pull request**. [Jak utworzyć PR z forka](https://docs.github.com/en/pull-requests/collaborating-with-pull-requests/proposing-changes-to-your-work-with-pull-requests/creating-a-pull-request-from-a-fork)

W zakładce **Checks** znajdziesz wyniki CI. Przy pierwszym zgłoszeniu z forka GitHub może poprosić opiekuna o zatwierdzenie uruchomienia. Dalsze poprawki wysłane poleceniem `git push` na tę samą gałąź pojawią się w otwartym PR. Kod projektu i przekazywane do niego poprawki są udostępniane na licencji [GPL-3.0-only](LICENSE).

## Budowanie instalatora

Na macOS wykonaj `pnpm tauri build --ci --bundles dmg -- --locked`. Pakiet DMG znajdziesz w `src-tauri/target/release/bundle/dmg/`.

Na Windows x64 wykonaj `pnpm tauri build --ci --bundles nsis -- --locked`. Instalator EXE trafi do `src-tauri/target/release/bundle/nsis/`. Oba pakiety zawierają migracje i silnik SQLite. Zadanie Windows sprawdza pierwszą instalację i otwarcie bazy. Uruchamia się po pushu, przy PR i na żądanie z menu **Actions → Instalatory Ewidencji → Run workflow** dla osób z odpowiednimi uprawnieniami. [Konfiguracja CI](.github/workflows/windows.yml)

### Publikacja instalatorów dla schronisk

Przed pierwszym wydaniem skonfiguruj [podpisywanie i notaryzację macOS](docs/podpisywanie-macos.md). Dotyczy to wyłącznie osoby publikującej. Do rozwoju aplikacji i wysyłania PR-ów nie potrzebujesz certyfikatu ani dostępu do sekretów.

Zaktualizuj wersję w `package.json`, `src-tauri/tauri.conf.json` i `src-tauri/Cargo.toml` oraz plik `src-tauri/Cargo.lock`. Po włączeniu zmian do `main` oznacz wybrany commit tagiem (np. `git tag v0.14.0 <commit>`) i wypchnij ten tag (`git push origin v0.14.0`). Numer w tagu musi odpowiadać wersji obu instalatorów.

GitHub Actions sprawdza instalator Windows x64, buduje DMG dla Apple Silicon i publikuje oba pliki razem w GitHub Releases. Zwykłe pushe i pull requesty nadal służą do testowania. Strona pobierania na schronisko.io odczytuje wydanie wskazane przez GitHuba jako **Latest**. [Wydania programu](https://github.com/rythm-of-the-red-man/ewidencja-zwierzat/releases)
