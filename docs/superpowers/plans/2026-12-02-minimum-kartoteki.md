# Trzy uzupełnienia kartoteki zwierzęcia

Zakres uzgodniony po ocenie wersji 0.12.0. Wszystkie próby wykorzystują fikcyjne dane.

1. W `animalPrint.ts` porównać daty kwarantanny z dniem wydruku i zakończeniem danego pobytu. Ten sam przypadek wcześniejszej śmierci, trwającej kwarantanny i pełnego okresu sprawdzić w testach karty oraz dokumentacji weterynaryjnej.
2. W formularzach przyjęcia i korekty rozróżnić przekazującego i zakład pochodzenia. Zapisać miejsce oraz numer zakładu przy pobycie. Sprawdzić ponowne przyjęcie, warunkowe braki, starsze dane oraz zakres każdego wydruku.
3. Przy zakończonym pobycie umożliwić wybór zakresu danych do usunięcia. Pokazać liczbę objętych operacją wpisów i dokumentów. Po sprawdzeniu okresów i potwierdzeniu pracownika wykonać zmianę wraz z historią w jednej transakcji. Sprawdzić cofnięcie decyzji przed zatwierdzeniem, nieaktualny podgląd, pozostawienie innych pobytów i zabezpieczenie importu wcześniejszego ZIP.

Sprawdzić migrację poprzedniej wersji, eksport i import, testy Rust i Vue oraz kompilację aplikacji desktopowej. Zachować pozostałe ustalenia oceny jako informacje o zakresie działalności placówki.
