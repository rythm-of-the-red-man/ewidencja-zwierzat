# Masa ciała i ocena kondycji

Etap obejmuje datowane wpisy powiązane z pobytem, ich korektę, historię pobytu i roczne liczniki na karcie zwierzęcia. Zakres całej aplikacji opisuje [brief funkcjonalny](../specs/2026-11-30-ewidencja-jednostanowiskowa.md).

1. W migracji 0011 dodać wpisy z identyfikatorem i wersją. Zapis przyjmuje dodatnią masę w gramach albo opis kondycji. Poprzednia wersja pozostaje w bazie. Sprawdzić ponowienie zapisu oraz zmianę dat przyjęcia i wydania po dodaniu wpisu.
2. W Rust policzyć udokumentowane czynności osobno dla psa lub kota i roku. W bieżącym pobycie wskazać brakujące wpisy w roku. Dla wcześniejszych pełnych lat ciągłego pobytu wskazać dokumentację do sprawdzenia. Krótkie zakończone pobyty pozostają dostępne do uzupełnienia. Sprawdzić dwa pobyty w roku, zmianę roku i gatunek spoza rozporządzenia.
3. W Vue umieścić oba formularze przy historii wybranego pobytu, pokazać datę i wynik, dodać korektę oraz bezpośrednie przejście z listy spraw. Przetestować polski zapis dziesiętny, błąd zapisu, ponowienie, historyczny pobyt i rozróżnienie danych przyjęcia od późniejszych ocen.
4. Sprawdzić migrację z 0.4.0, pełne testy Rust i Vue, budowanie wydania oraz instalator macOS. Uzupełnić instrukcję użytkownika.
