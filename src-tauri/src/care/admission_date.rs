use super::{archive, observations, record, CareError, CareInput, Stay};
use crate::health::current_health_entries::dsl as health;
use crate::{
    admission::admission_date,
    db::Result,
    schema::{stay_care, stays},
};
use chrono::Days;
use diesel::{dsl::sql, prelude::*, sql_types::BigInt};

fn check_stay_dates(
    c: &mut SqliteConnection,
    stay: &Stay,
    day: &str,
) -> std::result::Result<(), CareError> {
    if stay.ended_on.as_deref().is_some_and(|end| day > end) {
        return Err(CareError(
            "Data przyjęcia wypada po zakończeniu tego pobytu.".into(),
        ));
    }
    if day < stay.admitted_on.as_str() {
        // A discharge and another admission may fall on the same calendar day.
        let visits = stays::table
            .filter(stays::animal_id.eq(&stay.animal_id))
            .order((
                stays::admitted_on,
                stays::ended_on.is_null(),
                stays::recorded_at,
                sql::<BigInt>("stays.rowid"),
            ))
            .select((stays::id, stays::ended_on))
            .load::<(String, Option<String>)>(c)?;
        let prior = visits.iter().take_while(|(id, _)| id != &stay.id).last();
        if let Some((_, Some(end))) = prior {
            if day < end.as_str() {
                return Err(CareError(format!(
                    "Poprzedni pobyt zakończył się {end}. Wybierz tę datę lub późniejszą."
                )));
            }
        }
    }
    Ok(())
}

fn check_fixed_dates(
    input: &CareInput,
    day: &str,
    start: Option<&str>,
    end: Option<&str>,
) -> Result<()> {
    for (date, label) in [
        (input.marked_on.as_deref(), "Wykonanie czipowania"),
        (
            input.booked_on.as_deref(),
            "Ręcznie ustawiony termin czipowania",
        ),
        (input.vet_due_on.as_deref(), "Termin wskazany przez lekarza"),
        (start, "Początek kwarantanny"),
        (end, "Koniec kwarantanny"),
    ] {
        if let Some(date) = date.filter(|date| *date < day) {
            return Err(format!(
                "{label} ({date}) wypada przed nową datą przyjęcia. Sprawdź obie daty."
            ));
        }
    }
    if matches!((start,end),(Some(start),Some(end)) if end < start) {
        return Err("Po zmianie daty przyjęcia koniec kwarantanny wypada przed jej początkiem. Sprawdź daty kwarantanny.".into());
    }
    for observation in &input.observations {
        let on = observation.on.as_str();
        if on < day || start.is_some_and(|start| on < start) || end.is_some_and(|end| on > end) {
            return Err(format!("Obserwacja z {on} wypada poza skorygowanym okresem pobytu lub kwarantanny. Sprawdź daty w karcie."));
        }
    }
    Ok(())
}

pub(crate) fn correct_admission_date(
    c: &mut SqliteConnection,
    stay_id: &str,
    raw: &str,
) -> Result<()> {
    let day = admission_date(raw)?;
    c.immediate_transaction::<_, CareError, _>(|c| {
        let (stay, species, stored) = record(c, stay_id)?;
        if stay.admitted_on == raw {
            return Ok(());
        }
        check_stay_dates(c, &stay, raw)?;
        if crate::foster::before_admission(c, stay_id, raw)? {
            return Err(CareError("Data przyjęcia wypada po zapisanym przekazaniu do domu tymczasowego.".into()));
        }
        if crate::housing::before_admission(c, stay_id, raw)? {
            return Err(CareError("Data przyjęcia wypada po zapisanym przeniesieniu lub początku odstępstwa dotyczącego zakwaterowania.".into()));
        }
        use crate::outing_exceptions::current_outing_exceptions::dsl as exception;
        let before_admission = exception::current_outing_exceptions
            .filter(exception::stay_id.eq(stay_id))
            .filter(exception::started_on.lt(raw));
        if diesel::select(diesel::dsl::exists(before_admission)).get_result::<bool>(c)? {
            return Err(CareError("Data przyjęcia wypada po zapisanym początku wyjątku od częstotliwości wyjść. Sprawdź daty w karcie psa.".into()));
        }

        if raw < stay.admitted_on.as_str() {
            let profile = crate::description::read(c, &stay.animal_id).map_err(CareError)?;
            if profile.and_then(|row| row.description.born_on).as_deref().is_some_and(|birth| raw < birth) {
                return Err(CareError("Data przyjęcia poprzedza zapisaną datę urodzenia. Sprawdź obie daty.".into()));
            }
        }
        if crate::care_duties::assessed_on(c, stay_id)?.is_some_and(|on| raw > on.as_str()) {
            return Err(CareError("Data przyjęcia wypada po zapisanej ocenie dojrzałości płciowej w tym pobycie.".into()));
        }
        use crate::clinical::current_clinical_entries::dsl as e;
        let outside_dates = e::current_clinical_entries.filter(e::stay_id.eq(stay_id))
            .filter(e::voided.eq(false))
            .filter(e::external.eq(true).and(e::occurred_on.gt(raw))
                .or(e::external.eq(false).and(e::occurred_on.lt(raw))));
        if diesel::select(diesel::dsl::exists(outside_dates)).get_result::<bool>(c)? {
            return Err(CareError("Data przyjęcia koliduje z datą czynności weterynaryjnej lub dokumentacji sprzed przyjęcia.".into()));
        }
        use crate::outings::current_outings::dsl as o;
        let earlier_outing = o::current_outings.filter(o::stay_id.eq(stay_id)).filter(o::day.lt(raw));
        if diesel::select(diesel::dsl::exists(earlier_outing)).get_result::<bool>(c)? {
            return Err(CareError("Data przyjęcia wypada po zapisanym spacerze lub wybiegu tego psa.".into()));
        }
        use crate::vaccination::current_vaccinations::dsl as v;
        let earlier_vaccination = v::current_vaccinations
            .filter(v::stay_id.eq(stay_id))
            .filter(v::occurred_on.lt(raw));
        if diesel::select(diesel::dsl::exists(earlier_vaccination)).get_result::<bool>(c)? {
            return Err(CareError("Data przyjęcia wypada po zapisanej czynności dotyczącej szczepienia w tym pobycie.".into()));
        }
        let earliest = health::current_health_entries
            .filter(health::stay_id.eq(stay_id))
            .select(diesel::dsl::min(health::observed_on))
            .first::<Option<String>>(c)?;
        if let Some(on) = earliest.filter(|on| raw > on.as_str()) {
            return Err(CareError(format!("Ważenie lub ocenę kondycji zapisano z datą {on}. Przyjęcie musi przypadać najpóźniej tego dnia.")));
        }
        let clinical = matches!(species.as_str(), "dog" | "cat");
        let start = if clinical && !stored.manual_quarantine_start && stored.started_on.is_some() {
            Some(raw.to_owned())
        } else {
            stored.started_on.clone()
        };
        let end = if clinical && !stored.manual_quarantine_end && stored.ended_on.is_some() {
            Some(
                day.checked_add_days(Days::new(15))
                    .ok_or_else(|| CareError("Nie można wyliczyć końca kwarantanny.".into()))?
                    .to_string(),
            )
        } else {
            stored.ended_on.clone()
        };
        let previous = stored.input(observations(c, stay_id)?);
        check_fixed_dates(&previous, raw, start.as_deref(), end.as_deref()).map_err(CareError)?;
        diesel::update(stays::table.find(stay_id))
            .set(stays::admitted_on.eq(raw))
            .execute(c)?;
        if start != previous.started_on || end != previous.ended_on {
            archive(c, stay_id, &previous)?;
            diesel::update(stay_care::table.find(stay_id))
                .set((stay_care::started_on.eq(start), stay_care::ended_on.eq(end)))
                .execute(c)?;
        }
        Ok(())
    })
    .map_err(|err| err.0)
}
