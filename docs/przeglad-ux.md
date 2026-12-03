# Przegląd użyteczności kartoteki

1 grudnia 2026 · Wersja 0.4.0 · macOS, aplikacja Tauri

Pracownik przyjmujący zwierzę może znać tylko gatunek i dzień przyjęcia. Gdy zwierzę wraca, musi też odróżnić informacje wspólne dla zwierzęcia od informacji o konkretnym pobycie. Te dwie sytuacje posłużyły do przeglądu formularza, kartoteki i listy spraw. Był to przegląd ekspercki na fikcyjnej ewidencji. W próbie uczestniczyły dwie karty o imieniu Figa, psa i kota o różnych numerach ewidencyjnych, oraz nowa karta ptaka.

## Co się zmieniło

| Co utrudniało pracę | Rozwiązanie w aplikacji |
| --- | --- |
| Przy przyjęciu gatunek i data były rozdzielone opcjonalnymi polami. Trudno było ocenić, kiedy można już zapisać kartę. | Gatunek i data są obok siebie. Wybór „Inny gatunek” odsłania nazwę gatunku. Imię, numer, czip, informacje o stanie zwierzęcia i przekazaniu można rozwinąć przed zapisem albo uzupełnić później. |
| W kartotece dwa identyczne imiona wyglądały podobnie, a odczytanie, które zwierzę nadal przebywa w placówce, wymagało dodatkowej pracy. | Każdy wiersz podaje gatunek, numer i słowny status pobytu. Karta bez numeru ma krótkie oznaczenie pomocnicze. |
| Po ponownym przyjęciu program wyświetlał oba pobyty w całości jeden pod drugim. Przy nowym pobycie pierwsza widoczna czynność dotyczyła jego zakończenia. | Lista pobytów podaje daty, gminę i sposób zakończenia. Po otwarciu karty widać szczegóły bieżącego pobytu, a u zwierzęcia poza placówką szczegóły ostatniego. Czynność zakończenia jest na końcu bieżącego pobytu. |
| Anulowanie ponownego przyjęcia przenosiło do kartoteki. Przy korekcie archiwalnego wydania łatwo było stracić orientację, w którym pobycie trwa edycja. | Anulowanie wraca do tej samej karty. Wybranie braku otwiera jego pobyt i właściwe pole. Ręczne przełączenie między pobytami w otwartej karcie zachowuje rozpoczętą edycję. |

## Próby do powtórzenia

| Scenariusz | Przebieg i wynik |
| --- | --- |
| Przyjęcie przy niepełnych danych | Wybrano „Inny gatunek”, wpisano „Ptak” i zapisano kartę bez imienia i numeru. Na karcie pojawiło się potwierdzenie, a w „Do uzupełnienia” sześć spraw. |
| Powrót znanego zwierzęcia | W grupie Figi EW-000108 otwarto dane poprzedniego wydania. Najpierw anulowano „Przyjmij ponownie” i wrócono do Figi. Za drugim razem zapisano przyjęcie do Gminy C. Wybór pobytu pokazał także poprzednie wydanie dla Gminy A. |
| Korekta dawnego wydania po powrocie | Z „Do uzupełnienia” wybrano adres nabywcy. Kursor trafił do brakującego pola. Wpisano adres, przełączono się na bieżący pobyt i wrócono do edycji. Po zapisie adres widniał w wydaniu z 2025 r., a liczba spraw Figi spadła z 7 do 6. |
| Czip i fotografia | Wybrano brak czipa w bieżącym pobycie psa. Po zapisie karta pokazała koniec kwarantanny 16 grudnia i planowany termin czipowania 23 grudnia. W „Brakujących zdjęciach” wyszukano psa po numerze. Wybranie akcji skierowało klawiaturę na przycisk dodania zdjęcia. |

## Karta zwierzęcia z historią

Szkic pokazuje kartę otwartą podczas korekty poprzedniego wydania. Status obok imienia opisuje dzisiejszą sytuację zwierzęcia. Zakres dat w nagłówku szczegółów wskazuje, którego pobytu dotyczy edycja.

```text
Figa                                        W schronisku
Pies   ·   EW-000108   ·   numer czipa         Fotografia
Sprawy w tej karcie (7)

Pobyty
  1.12.2026 – obecnie     │ Zakończony pobyt · 3.01.2025 – 2.08.2025
  Gmina C                 │ Gmina A
                          │
▸ 3.01 – 2.08.2025        │ Wydanie zwierzęcia
  Wydanie · Gmina A       │ Adres zamieszkania
                          │ Miejscowość     Ulica, numer i kod pocztowy
                          │ Puck            [                         ]
                          │ [Zapisz zmiany]  [Anuluj]
```

Przy rozbudowie karty o wagę i stan zdrowia proponuję dopisywać pomiary i obserwacje z datą w obrębie wybranego pobytu. Przykładowo dwa ważenia w odstępie tygodnia powinny być widoczne razem, z jednostką przy każdej wartości. Pozwoli to odczytać zmianę w czasie bez przechodzenia do poprzedniego przyjęcia. Zasadność tego układu warto sprawdzić w placówce na karcie zwierzęcia z wielomiesięcznym pobytem.
