# Dom tymczasowy i adres przy zwrocie

Uzgodniony zakres to krajowa kartoteka zwierzęcia. Dom tymczasowy jest wpisem przy konkretnym pobycie. Pracownik zapisuje od kiedy, komu i pod jaki adres powierzył zwierzę, a następnie może odnotować powrót lub poprawić wpis. Wydanie lub śmierć kończą pobyt także wtedy, gdy zwierzę pozostawało w domu tymczasowym. Wypis dla odbiorcy i wydruk weterynaryjny mają własny zakres danych.

1. W formularzu zwrotu dotychczasowemu właścicielowi udostępnić miejscowość i szczegóły adresu, w jednym bloku. Umożliwić poprawienie starszego zwrotu. Sprawdzić zapis w SQLite, wydruk karty i usunięcie danych w ramach dotychczasowej retencji odbiorcy.
2. Dodać migrację i zapis okresów w domu tymczasowym przy pobycie. Zachować kolejność zdarzeń, obsłużyć korektę oraz konflikty zapisu. Na fikcyjnych danych porównać kwarantannę, listę zadań i termin szczepienia przed powierzeniem, w trakcie i po powrocie.
3. Pokazać bieżące umieszczenie i wcześniejsze wpisy w wybranym pobycie, zgodnie z audytem nawigacji. Weryfikacja obejmuje zmianę wybranego pobytu, pełny wydruk i prywatność danych kontaktowych.
4. Uwzględnić dane osoby prowadzącej dom w retencji i ochronie przed przywróceniem starszego eksportu. Sprawdzić migrację, przeniesienie rejestru w ZIP, testy i kompilację wydania.
