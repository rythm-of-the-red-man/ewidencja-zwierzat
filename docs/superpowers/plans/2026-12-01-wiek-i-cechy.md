# Wiek i cechy rozpoznawcze

Opis należy do zwierzęcia i można go uzupełnić podczas pierwszego przyjęcia lub później w karcie. Znana data urodzenia i oszacowany wiek to dwa sposoby opisu wieku. Data oszacowania jest pomocnicza. Pracownik może też jawnie zapisać, że nie stwierdzono znaków szczególnych. [Brief funkcjonalny](../specs/2026-11-30-ewidencja-jednostanowiskowa.md) · [§ 11 pkt 1 lit. c, e–h](https://eli.gov.pl/api/acts/DU/2026/154/text.pdf#page=5)

1. Migracja 0012 i Diesel. Przechowywać wersje opisu wspólne dla pobytów. Sprawdzić korektę, ponowienie zapisu oraz zgodność daty urodzenia z pierwszym przyjęciem.
2. Przyjęcie, karta i lista spraw. Zapis przyjęcia razem z opisem ma być atomowy. Przy powrocie zachować wcześniej wpisane dane. U psów i kotów pokazywać jedną sprawę dla brakujących cech, z przejściem do właściwego pola.
3. Udostępnić wspólne pola Vue w opcjonalnej sekcji przyjęcia i w karcie. Sprawdzić wpis szacunkowy, podanie znanej daty po czasie oraz różnicę między pustym polem a potwierdzonym brakiem znaków szczególnych.
4. Sprawdzić migrację z 0.5.0, wygenerowany schemat, testy i wydanie macOS.
