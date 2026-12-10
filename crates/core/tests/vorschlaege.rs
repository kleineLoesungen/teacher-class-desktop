//! Fächer und die zentrale Vorschlagsliste: anlegen, ändern, löschen, beim
//! Bewerten übernehmen und je Fach vorschlagen.

use rusqlite::Connection;
use teacher_class_core::class::{self, ClassInput};
use teacher_class_core::exam::{self, ExamInput, GradeInput, GroupInput, ItemInput};
use teacher_class_core::grading::{self, RemarkInput, ScoreInput, SuggestInput, SuggestKind};
use teacher_class_core::subject::{self, SubjectInput};
use teacher_class_core::suggestion::{self, SuggestionInput};
use teacher_class_core::{Error, db, student};
use uuid::Uuid;

fn felder(err: &Error) -> Vec<&'static str> {
    err.fields()
        .expect("Eingabefehler erwartet")
        .iter()
        .map(|f| f.field)
        .collect()
}

fn pruefung(class_id: Uuid, subject_id: Option<Uuid>) -> ExamInput {
    ExamInput {
        name: "Klassenarbeit".into(),
        class_ids: vec![class_id],
        groups: vec![GroupInput {
            name: "Aufgabe 1".into(),
            items: vec![ItemInput {
                name: "a".into(),
                max_points: 10.0,
                ..Default::default()
            }],
        }],
        grades: vec![
            GradeInput {
                name: "6".into(),
                from_points: 0.0,
            },
            GradeInput {
                name: "1".into(),
                from_points: 8.0,
            },
        ],
        with_notes: true,
        variants: Vec::new(),
        subject_id,
    }
}

struct Aufbau {
    conn: Connection,
    class: Uuid,
    max: Uuid,
    eva: Uuid,
    mathe: Uuid,
    deutsch: Uuid,
}

fn aufbau() -> Aufbau {
    let conn = db::open_in_memory().unwrap();
    let c = class::create(&conn, ClassInput::new("7a", 2025)).unwrap();
    let s = student::add_many(&conn, c.id, "Muster, Max\nBeispiel, Eva").unwrap();
    let id_of = |last: &str| s.iter().find(|x| x.last_name == last).unwrap().id;
    let mathe = subject::create(&conn, SubjectInput::new("Mathe"))
        .unwrap()
        .id;
    let deutsch = subject::create(&conn, SubjectInput::new("Deutsch"))
        .unwrap()
        .id;
    Aufbau {
        class: c.id,
        max: id_of("Muster"),
        eva: id_of("Beispiel"),
        mathe,
        deutsch,
        conn,
    }
}

fn vorschlag(kind: SuggestKind, text: &str, subject_id: Option<Uuid>) -> SuggestionInput {
    SuggestionInput {
        kind,
        text: text.into(),
        subject_id,
    }
}

fn begruendung(student_id: Uuid, points: Option<f64>, note: &str) -> ScoreInput {
    ScoreInput {
        student_id,
        group: 0,
        item: 0,
        points,
        note: note.into(),
    }
}

fn vorschlaege(conn: &Connection, exam: Uuid, kind: SuggestKind) -> Vec<String> {
    grading::suggest(
        conn,
        exam,
        SuggestInput {
            kind,
            query: String::new(),
        },
    )
    .unwrap()
}

/// Die Liste als (Art, Text, Fach), in der Reihenfolge von `suggestion::list`.
fn liste(conn: &Connection) -> Vec<(SuggestKind, String, Option<Uuid>)> {
    suggestion::list(conn)
        .unwrap()
        .into_iter()
        .map(|s| (s.kind, s.text, s.subject_id))
        .collect()
}

// --- Fächer ----------------------------------------------------------------

#[test]
fn ein_fach_wird_getrimmt_alphabetisch_gelistet_und_umbenannt() {
    let a = aufbau();
    let bio = subject::create(&a.conn, SubjectInput::new("  Biologie ")).unwrap();
    assert_eq!(bio.name, "Biologie");

    let namen: Vec<String> = subject::list(&a.conn)
        .unwrap()
        .into_iter()
        .map(|s| s.name)
        .collect();
    assert_eq!(namen, vec!["Biologie", "Deutsch", "Mathe"]);

    let neu = subject::update(&a.conn, a.mathe, SubjectInput::new("Mathematik")).unwrap();
    assert_eq!(neu.name, "Mathematik");
}

#[test]
fn ein_fach_braucht_einen_eindeutigen_namen() {
    let a = aufbau();
    let leer = subject::create(&a.conn, SubjectInput::new("  ")).unwrap_err();
    assert_eq!(felder(&leer), vec!["name"]);
    let lang = subject::create(&a.conn, SubjectInput::new("x".repeat(41))).unwrap_err();
    assert_eq!(felder(&lang), vec!["name"]);
    let doppelt = subject::create(&a.conn, SubjectInput::new("mathe")).unwrap_err();
    assert_eq!(felder(&doppelt), vec!["name"]);
    let umbenannt = subject::update(&a.conn, a.deutsch, SubjectInput::new("MATHE")).unwrap_err();
    assert_eq!(felder(&umbenannt), vec!["name"]);
    // Den eigenen Namen behalten geht.
    subject::update(&a.conn, a.mathe, SubjectInput::new("Mathe")).unwrap();
}

#[test]
fn ein_fach_findet_sich_am_namen_oder_an_der_kennung() {
    let a = aufbau();
    assert_eq!(subject::resolve(&a.conn, "mathe").unwrap(), a.mathe);
    let ende = a.deutsch.to_string();
    let ende = &ende[ende.len() - 8..];
    assert_eq!(subject::resolve(&a.conn, ende).unwrap(), a.deutsch);
    assert!(matches!(
        subject::resolve(&a.conn, "Physik"),
        Err(Error::NotFound)
    ));
}

#[test]
fn eine_pruefung_traegt_ihr_fach_und_die_kopie_auch() {
    let a = aufbau();
    let e = exam::create(&a.conn, pruefung(a.class, Some(a.mathe))).unwrap();
    assert_eq!(e.subject_id, Some(a.mathe));
    assert_eq!(subject::get(&a.conn, a.mathe).unwrap().exam_count, 1);

    let kopie = exam::duplicate(&a.conn, e.id).unwrap();
    assert_eq!(kopie.subject_id, Some(a.mathe));

    let mut input = e.to_input();
    input.subject_id = None;
    assert_eq!(exam::update(&a.conn, e.id, input).unwrap().subject_id, None);
}

#[test]
fn eine_pruefung_mit_unbekanntem_fach_wird_am_feld_abgelehnt() {
    let a = aufbau();
    let err = exam::create(&a.conn, pruefung(a.class, Some(Uuid::now_v7()))).unwrap_err();
    assert_eq!(felder(&err), vec!["subject_id"]);
}

#[test]
fn ein_geloeschtes_fach_laesst_pruefungen_und_vorschlaege_ohne_fach_zurueck() {
    let a = aufbau();
    let e = exam::create(&a.conn, pruefung(a.class, Some(a.mathe))).unwrap();
    use SuggestKind::Note;
    suggestion::create(&a.conn, vorschlag(Note, "Rechenweg fehlt", Some(a.mathe))).unwrap();
    suggestion::create(&a.conn, vorschlag(Note, "Einheit fehlt", Some(a.mathe))).unwrap();
    suggestion::create(&a.conn, vorschlag(Note, "Einheit fehlt", None)).unwrap();
    suggestion::create(&a.conn, vorschlag(Note, "Komma fehlt", Some(a.deutsch))).unwrap();

    subject::delete(&a.conn, a.mathe).unwrap();

    assert_eq!(exam::get(&a.conn, e.id).unwrap().subject_id, None);
    // Kein Text geht verloren; was es ohne Fach schon gab, steht dort einmal.
    assert_eq!(
        liste(&a.conn),
        vec![
            (Note, "Einheit fehlt".into(), None),
            (Note, "Komma fehlt".into(), Some(a.deutsch)),
            (Note, "Rechenweg fehlt".into(), None),
        ]
    );
    assert!(matches!(
        subject::get(&a.conn, a.mathe),
        Err(Error::NotFound)
    ));
}

// --- Vorschläge zentral ----------------------------------------------------

#[test]
fn ein_vorschlag_wird_angelegt_geaendert_und_geloescht() {
    let a = aufbau();
    use SuggestKind::{Note, Remark};
    let v = suggestion::create(&a.conn, vorschlag(Note, "  Rechenweg fehlt ", None)).unwrap();
    assert_eq!(v.text, "Rechenweg fehlt");
    assert_eq!(v.subject_id, None);
    assert_eq!(v.uses, 0);
    assert_eq!(subject::get(&a.conn, a.mathe).unwrap().suggestion_count, 0);

    let v =
        suggestion::update(&a.conn, v.id, vorschlag(Remark, "Weiter so", Some(a.mathe))).unwrap();
    assert_eq!(v.kind, Remark);
    assert_eq!(v.subject_id, Some(a.mathe));
    assert_eq!(subject::get(&a.conn, a.mathe).unwrap().suggestion_count, 1);

    suggestion::delete(&a.conn, v.id).unwrap();
    assert!(liste(&a.conn).is_empty());
    assert!(matches!(
        suggestion::delete(&a.conn, v.id),
        Err(Error::NotFound)
    ));
}

#[test]
fn derselbe_text_steht_je_art_und_fach_nur_einmal() {
    let a = aufbau();
    use SuggestKind::{Note, Remark};
    suggestion::create(&a.conn, vorschlag(Note, "Gut", Some(a.mathe))).unwrap();

    let doppelt = suggestion::create(&a.conn, vorschlag(Note, "Gut", Some(a.mathe))).unwrap_err();
    assert_eq!(felder(&doppelt), vec!["text"]);

    // In einem anderen Fach, ohne Fach oder als andere Art ist er neu.
    suggestion::create(&a.conn, vorschlag(Note, "Gut", Some(a.deutsch))).unwrap();
    suggestion::create(&a.conn, vorschlag(Note, "Gut", None)).unwrap();
    let ohne = suggestion::create(&a.conn, vorschlag(Remark, "Gut", None)).unwrap();

    let err = suggestion::update(&a.conn, ohne.id, vorschlag(Note, "Gut", None)).unwrap_err();
    assert_eq!(felder(&err), vec!["text"]);
}

#[test]
fn ein_vorschlag_braucht_text_und_ein_vorhandenes_fach() {
    let a = aufbau();
    use SuggestKind::Note;
    let leer = suggestion::create(&a.conn, vorschlag(Note, "   ", None)).unwrap_err();
    assert_eq!(felder(&leer), vec!["text"]);
    let lang = suggestion::create(&a.conn, vorschlag(Note, &"x".repeat(2001), None)).unwrap_err();
    assert_eq!(felder(&lang), vec!["text"]);
    let fach =
        suggestion::create(&a.conn, vorschlag(Note, "Gut", Some(Uuid::now_v7()))).unwrap_err();
    assert_eq!(felder(&fach), vec!["subject_id"]);
}

// --- Aus der Bewertung -----------------------------------------------------

#[test]
fn ein_neuer_text_aus_der_bewertung_wird_vorschlag_mit_dem_fach_der_pruefung() {
    let a = aufbau();
    use SuggestKind::{Note, Remark};
    let e = exam::create(&a.conn, pruefung(a.class, Some(a.mathe))).unwrap();

    grading::set(
        &a.conn,
        e.id,
        begruendung(a.max, Some(5.0), "Rechenweg fehlt"),
    )
    .unwrap();
    grading::set_remark(
        &a.conn,
        e.id,
        RemarkInput {
            student_id: a.max,
            text: "Weiter so".into(),
        },
    )
    .unwrap();
    // Derselbe Text bei einem zweiten Schüler: kein zweiter Vorschlag.
    grading::set(
        &a.conn,
        e.id,
        begruendung(a.eva, Some(3.0), "Rechenweg fehlt"),
    )
    .unwrap();

    assert_eq!(
        liste(&a.conn),
        vec![
            (Note, "Rechenweg fehlt".into(), Some(a.mathe)),
            (Remark, "Weiter so".into(), Some(a.mathe)),
        ]
    );
    let gezaehlt = suggestion::list(&a.conn).unwrap();
    assert_eq!(gezaehlt[0].uses, 2, "steht bei zwei Schülern");
}

#[test]
fn gibt_es_den_text_schon_ohne_fach_entsteht_kein_zweiter() {
    let a = aufbau();
    use SuggestKind::Note;
    suggestion::create(&a.conn, vorschlag(Note, "Rechenweg fehlt", None)).unwrap();
    let e = exam::create(&a.conn, pruefung(a.class, Some(a.mathe))).unwrap();

    grading::set(
        &a.conn,
        e.id,
        begruendung(a.max, Some(5.0), "Rechenweg fehlt"),
    )
    .unwrap();

    assert_eq!(liste(&a.conn), vec![(Note, "Rechenweg fehlt".into(), None)]);
}

#[test]
fn ein_geloeschter_vorschlag_kommt_nicht_zurueck_wenn_nur_punkte_sich_aendern() {
    let a = aufbau();
    let e = exam::create(&a.conn, pruefung(a.class, Some(a.mathe))).unwrap();
    grading::set(
        &a.conn,
        e.id,
        begruendung(a.max, Some(5.0), "Rechenweg fehlt"),
    )
    .unwrap();
    let id = suggestion::list(&a.conn).unwrap()[0].id;
    suggestion::delete(&a.conn, id).unwrap();

    // Die Oberfläche schickt beim Ändern der Punkte die Begründung mit.
    grading::set(
        &a.conn,
        e.id,
        begruendung(a.max, Some(6.0), "Rechenweg fehlt"),
    )
    .unwrap();
    assert!(liste(&a.conn).is_empty());

    // Wer den Text neu schreibt, legt ihn wieder an.
    grading::set(
        &a.conn,
        e.id,
        begruendung(a.max, Some(6.0), "Rechenweg fehlt!"),
    )
    .unwrap();
    assert_eq!(liste(&a.conn).len(), 1);
}

#[test]
fn ohne_fach_der_pruefung_entsteht_ein_vorschlag_ohne_fach() {
    let a = aufbau();
    let e = exam::create(&a.conn, pruefung(a.class, None)).unwrap();
    grading::set(&a.conn, e.id, begruendung(a.max, None, "Skizze fehlt")).unwrap();
    assert_eq!(
        liste(&a.conn),
        vec![(SuggestKind::Note, "Skizze fehlt".into(), None)]
    );
}

#[test]
fn die_bewertung_bleibt_wenn_der_vorschlag_geaendert_wird() {
    let a = aufbau();
    let e = exam::create(&a.conn, pruefung(a.class, Some(a.mathe))).unwrap();
    grading::set(
        &a.conn,
        e.id,
        begruendung(a.max, Some(5.0), "Rechenweg fehlt"),
    )
    .unwrap();
    let id = suggestion::list(&a.conn).unwrap()[0].id;
    suggestion::update(
        &a.conn,
        id,
        vorschlag(SuggestKind::Note, "Der Rechenweg fehlt.", Some(a.mathe)),
    )
    .unwrap();

    let results = grading::results(&a.conn, e.id, a.class).unwrap();
    let max = results.iter().find(|r| r.student.id == a.max).unwrap();
    assert_eq!(max.groups[0].scores[0].note, "Rechenweg fehlt");
}

// --- Vorschlagen -----------------------------------------------------------

#[test]
fn beim_bewerten_erscheinen_die_vorschlaege_des_fachs_und_die_ohne_fach() {
    let a = aufbau();
    use SuggestKind::{Note, Remark};
    suggestion::create(&a.conn, vorschlag(Note, "Rechenweg fehlt", Some(a.mathe))).unwrap();
    suggestion::create(&a.conn, vorschlag(Note, "Komma fehlt", Some(a.deutsch))).unwrap();
    suggestion::create(&a.conn, vorschlag(Note, "Sauber gearbeitet", None)).unwrap();
    // Derselbe Text im Fach und ohne Fach erscheint einmal.
    suggestion::create(&a.conn, vorschlag(Note, "Gut", Some(a.mathe))).unwrap();
    suggestion::create(&a.conn, vorschlag(Note, "Gut", None)).unwrap();
    suggestion::create(&a.conn, vorschlag(Remark, "Weiter so", None)).unwrap();

    let mathe = exam::create(&a.conn, pruefung(a.class, Some(a.mathe))).unwrap();
    let ohne = exam::create(&a.conn, pruefung(a.class, None)).unwrap();

    // Ohne Verwendung: erst die des Fachs, dann alphabetisch.
    assert_eq!(
        vorschlaege(&a.conn, mathe.id, Note),
        vec!["Gut", "Rechenweg fehlt", "Sauber gearbeitet"]
    );
    assert_eq!(
        vorschlaege(&a.conn, ohne.id, Note),
        vec!["Gut", "Sauber gearbeitet"]
    );
    assert_eq!(vorschlaege(&a.conn, mathe.id, Remark), vec!["Weiter so"]);

    // Was in Bewertungen öfter steht, kommt zuerst — über alle Prüfungen.
    grading::set(
        &a.conn,
        ohne.id,
        begruendung(a.max, None, "Sauber gearbeitet"),
    )
    .unwrap();
    assert_eq!(
        vorschlaege(&a.conn, mathe.id, Note),
        vec!["Sauber gearbeitet", "Gut", "Rechenweg fehlt"]
    );
}
