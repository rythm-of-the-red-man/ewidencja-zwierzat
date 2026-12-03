// @generated automatically by Diesel CLI.

diesel::table! {
    animal_descriptions (animal_id, revision) {
        animal_id -> Text,
        revision -> Integer,
        born_on -> Nullable<Text>,
        estimated_age -> Nullable<Text>,
        estimated_on -> Nullable<Text>,
        sex -> Nullable<Text>,
        breed -> Nullable<Text>,
        coat -> Nullable<Text>,
        marks -> Nullable<Text>,
        recorded_at -> Text,
    }
}

diesel::table! {
    animals (id) {
        id -> Text,
        species -> Text,
        species_name -> Nullable<Text>,
        registry_number -> Nullable<Text>,
        name -> Nullable<Text>,
        chip -> Nullable<Text>,
    }
}

diesel::table! {
    care_history (id) {
        id -> Integer,
        stay_id -> Text,
        replaced_at -> Text,
        previous_data -> Text,
    }
}

diesel::table! {
    chip_submissions (stay_id, marked_on, marked_number, revision) {
        stay_id -> Text,
        marked_on -> Text,
        marked_number -> Text,
        revision -> Integer,
        withdrawn -> Bool,
        submitted_on -> Text,
        database_name -> Text,
    }
}

diesel::table! {
    clinical_records (id) {
        id -> Text,
        stay_id -> Text,
        follow_up_of -> Nullable<Text>,
    }
}

diesel::table! {
    clinical_revisions (id, revision) {
        id -> Text,
        revision -> Integer,
        kind -> Text,
        occurred_on -> Text,
        note -> Text,
        external -> Bool,
        due_on -> Nullable<Text>,
        voided -> Bool,
        recorded_at -> Text,
    }
}

diesel::table! {
    discharge_issuer (id) {
        id -> Integer,
        name -> Text,
        details -> Text,
        revision -> Integer,
    }
}

diesel::table! {
    discharge_versions (stay_id, version) {
        stay_id -> Text,
        version -> Integer,
        created_on -> Text,
        document -> Text,
        pdf -> Binary,
        handed_on -> Nullable<Text>,
    }
}

diesel::table! {
    foster_placements (id, revision) {
        id -> Text,
        revision -> Integer,
        stay_id -> Text,
        started_on -> Text,
        returned_on -> Nullable<Text>,
        caregiver_name -> Nullable<Text>,
        caregiver_surname -> Nullable<Text>,
        caregiver_address -> Nullable<Text>,
        voided -> Bool,
        recorded_at -> Text,
    }
}

diesel::table! {
    health_entries (id, revision) {
        id -> Text,
        revision -> Integer,
        stay_id -> Text,
        kind -> Text,
        observed_on -> Text,
        grams -> Nullable<Integer>,
        note -> Nullable<Text>,
        recorded_at -> Text,
    }
}

diesel::table! {
    housing_entries (id, revision) {
        id -> Text,
        revision -> Integer,
        stay_id -> Text,
        sequence -> Integer,
        kind -> Text,
        day -> Text,
        end -> Nullable<Text>,
        approved_until -> Nullable<Text>,
        place -> Nullable<Text>,
        reason -> Nullable<Text>,
        vet_approved -> Bool,
        voided -> Bool,
        recorded_at -> Text,
    }
}

diesel::table! {
    housing_legacy_stays (stay_id) {
        stay_id -> Text,
        history_through -> Integer,
        imported_on -> Text,
    }
}

diesel::table! {
    local_retention_history (stay_id, category) {
        stay_id -> Text,
        category -> Text,
    }
}

diesel::table! {
    outing_exceptions (id, revision) {
        id -> Text,
        revision -> Integer,
        stay_id -> Text,
        reason -> Text,
        started_on -> Text,
        ended_on -> Nullable<Text>,
        voided -> Bool,
        recorded_at -> Text,
    }
}

diesel::table! {
    outing_records (id) {
        id -> Text,
        request_id -> Text,
        stay_id -> Text,
    }
}

diesel::table! {
    outing_revisions (id, revision) {
        id -> Text,
        revision -> Integer,
        day -> Text,
        kind -> Text,
        voided -> Bool,
        recorded_at -> Text,
    }
}

diesel::table! {
    paper_discharge_scans (id) {
        id -> Integer,
        paper_id -> Text,
        name -> Text,
        format -> Text,
        bytes -> Binary,
    }
}

diesel::table! {
    paper_discharges (id) {
        id -> Text,
        stay_id -> Text,
        recorded_on -> Text,
        handed_on -> Nullable<Text>,
        note -> Nullable<Text>,
    }
}

diesel::table! {
    photos (animal_id) {
        animal_id -> Text,
        original -> Binary,
        media_type -> Text,
        preview -> Binary,
    }
}

diesel::table! {
    quarantine_observations (id) {
        id -> Integer,
        stay_id -> Text,
        observed_on -> Text,
        note -> Text,
    }
}

diesel::table! {
    registry_counter (id) {
        id -> Integer,
        last_value -> BigInt,
    }
}

diesel::table! {
    reproduction_assessments (stay_id, revision) {
        stay_id -> Text,
        revision -> Integer,
        assessed_on -> Text,
        maturity -> Text,
        status -> Text,
        reviewed_contraindication -> Nullable<Text>,
    }
}

diesel::table! {
    retention_decisions (stay_id, category) {
        stay_id -> Text,
        category -> Text,
        decided_on -> Text,
    }
}

diesel::table! {
    retention_document_metadata (stay_id, kind, copy_key) {
        stay_id -> Text,
        kind -> Text,
        copy_key -> Text,
        created_on -> Text,
        handed_on -> Nullable<Text>,
    }
}

diesel::table! {
    stay_care (stay_id) {
        stay_id -> Text,
        initial_chip -> Nullable<Text>,
        started_on -> Nullable<Text>,
        ended_on -> Nullable<Text>,
        chip_status -> Nullable<Text>,
        admission_chip -> Nullable<Text>,
        vet_note -> Nullable<Text>,
        vet_due_on -> Nullable<Text>,
        marked_on -> Nullable<Text>,
        marked_number -> Nullable<Text>,
        booked_on -> Nullable<Text>,
        awaiting_vet -> Bool,
        manual_quarantine_start -> Bool,
        manual_quarantine_end -> Bool,
    }
}

diesel::table! {
    stay_detail_history (id) {
        id -> Integer,
        stay_id -> Text,
        replaced_at -> Text,
        condition -> Nullable<Text>,
        housing -> Nullable<Text>,
        municipality -> Nullable<Text>,
        admitted_on -> Nullable<Text>,
    }
}

diesel::table! {
    stay_exits (stay_id, revision) {
        stay_id -> Text,
        revision -> Integer,
        ended_on -> Text,
        reason -> Text,
        party -> Nullable<Text>,
        name -> Nullable<Text>,
        surname -> Nullable<Text>,
        location -> Nullable<Text>,
        address -> Nullable<Text>,
        destination_number -> Nullable<Text>,
        recorded_at -> Text,
    }
}

diesel::table! {
    stay_sender_history (id) {
        id -> Integer,
        stay_id -> Text,
        replaced_at -> Text,
        sender_kind -> Nullable<Text>,
        sender_name -> Nullable<Text>,
        sender_location -> Nullable<Text>,
        sender_address -> Nullable<Text>,
        capture_confirmed -> Bool,
        arrival_note -> Nullable<Text>,
        origin_establishment -> Bool,
        origin_place -> Nullable<Text>,
        origin_number -> Nullable<Text>,
    }
}

diesel::table! {
    stays (id) {
        id -> Text,
        animal_id -> Text,
        request_id -> Text,
        admitted_on -> Text,
        ended_on -> Nullable<Text>,
        recorded_at -> Text,
        condition -> Nullable<Text>,
        housing -> Nullable<Text>,
        sender_name -> Nullable<Text>,
        sender_location -> Nullable<Text>,
        sender_address -> Nullable<Text>,
        municipality -> Nullable<Text>,
        sender_kind -> Nullable<Text>,
        capture_confirmed -> Bool,
        arrival_note -> Nullable<Text>,
        origin_establishment -> Bool,
        origin_place -> Nullable<Text>,
        origin_number -> Nullable<Text>,
    }
}

diesel::table! {
    vaccination_entries (id, revision) {
        id -> Text,
        revision -> Integer,
        animal_id -> Text,
        stay_id -> Nullable<Text>,
        kind -> Text,
        occurred_on -> Text,
        disease_codes -> Text,
        due_on -> Nullable<Text>,
        note -> Nullable<Text>,
        recorded_at -> Text,
    }
}

diesel::joinable!(animal_descriptions -> animals (animal_id));
diesel::joinable!(care_history -> stay_care (stay_id));
diesel::joinable!(chip_submissions -> stay_care (stay_id));
diesel::joinable!(clinical_records -> stays (stay_id));
diesel::joinable!(clinical_revisions -> clinical_records (id));
diesel::joinable!(discharge_versions -> stays (stay_id));
diesel::joinable!(foster_placements -> stays (stay_id));
diesel::joinable!(health_entries -> stays (stay_id));
diesel::joinable!(housing_entries -> stays (stay_id));
diesel::joinable!(housing_legacy_stays -> stays (stay_id));
diesel::joinable!(outing_exceptions -> stays (stay_id));
diesel::joinable!(outing_records -> stays (stay_id));
diesel::joinable!(outing_revisions -> outing_records (id));
diesel::joinable!(paper_discharge_scans -> paper_discharges (paper_id));
diesel::joinable!(paper_discharges -> stays (stay_id));
diesel::joinable!(photos -> animals (animal_id));
diesel::joinable!(quarantine_observations -> stay_care (stay_id));
diesel::joinable!(reproduction_assessments -> stays (stay_id));
diesel::joinable!(retention_decisions -> stays (stay_id));
diesel::joinable!(retention_document_metadata -> stays (stay_id));
diesel::joinable!(stay_care -> stays (stay_id));
diesel::joinable!(stay_detail_history -> stays (stay_id));
diesel::joinable!(stay_exits -> stays (stay_id));
diesel::joinable!(stay_sender_history -> stays (stay_id));
diesel::joinable!(stays -> animals (animal_id));
diesel::joinable!(vaccination_entries -> animals (animal_id));
diesel::joinable!(vaccination_entries -> stays (stay_id));

diesel::allow_tables_to_appear_in_same_query!(
    animal_descriptions,
    animals,
    care_history,
    chip_submissions,
    clinical_records,
    clinical_revisions,
    discharge_issuer,
    discharge_versions,
    foster_placements,
    health_entries,
    housing_entries,
    housing_legacy_stays,
    local_retention_history,
    outing_exceptions,
    outing_records,
    outing_revisions,
    paper_discharge_scans,
    paper_discharges,
    photos,
    quarantine_observations,
    registry_counter,
    reproduction_assessments,
    retention_decisions,
    retention_document_metadata,
    stay_care,
    stay_detail_history,
    stay_exits,
    stay_sender_history,
    stays,
    vaccination_entries,
);
