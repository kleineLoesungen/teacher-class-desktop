//! Optionale Punkte, Notenschlüssel-Varianten und Kopien von Prüfungen.

use std::io::{Cursor, Read};

use rusqlite::Connection;
use teacher_class_core::class::{self, ClassInput};
use teacher_class_core::exam::{
    self, ExamInput, GradeInput, GroupInput, ItemInput, ItemRef, VariantInput,
};
use teacher_class_core::grading::{
    self, RemarkInput, ScoreInput, SuggestInput, SuggestKind, VariantChoice,
};
use teacher_class_core::{Error, db, export, export_pdf, student, template};
use uuid::Uuid;

fn felder(err: &Error) -> Vec<&'static str> {
    err.fields()
        .expect("Eingabefehler erwartet")
        .iter()
        .map(|f| f.field)
        .collect()
}

fn meldungen(err: &Error) -> String {
    err.fields()
        .expect("Eingabefehler erwartet")
        .iter()
        .map(|f| f.message.clone())
        .collect::<Vec<_>>()
        .join(" | ")
}

fn item(name: &str, max: f64, optional: bool) -> ItemInput {
    ItemInput {
        name: name.into(),
        max_points: max,
        optional,
        ..Default::default()
    }
}

fn grade(name: &str, from: f64) -> GradeInput {
    GradeInput {
        name: name.into(),
        from_points: from,
    }
}

fn at(group: u32, item: u32) -> ItemRef {
    ItemRef { group, item }
}

/// 20 Punkte: Aufgabe (16) und Sprache mit Rechtschreibung (2, optional) und
/// Ausdruck (2, optional). Eine Variante ohne Rechtschreibung (18 Punkte).
fn beispiel(class_ids: Vec<Uuid>) -> ExamInput {
    ExamInput {
        name: "Aufsatz".into(),
        class_ids,
        groups: vec![
            GroupInput {
                name: "Inhalt".into(),
                items: vec![item("Aufgabe", 16.0, false)],
            },
            GroupInput {
                name: "Sprache".into(),
                items: vec![
                    item("Rechtschreibung", 2.0, true),
                    item("Ausdruck", 2.0, true),
                ],
            },
        ],
        grades: vec![grade("6", 0.0), grade("3", 10.0), grade("1", 17.0)],
        with_notes: false,
        variants: vec![VariantInput {
            omitted: vec![at(1, 0)],
            grades: vec![grade("6", 0.0), grade("3", 9.0), grade("1", 15.0)],
        }],
    }
}

struct Aufbau {
    conn: Connection,
    exam: Uuid,
    class: Uuid,
    max: Uuid,
    eva: Uuid,
}

fn aufbau() -> Aufbau {
    let conn = db::open_in_memory().unwrap();
    let c = class::create(&conn, ClassInput::new("7a", 2025)).unwrap();
    let s = student::add_many(&conn, c.id, "Muster, Max\nBeispiel, Eva").unwrap();
    let id_of = |last: &str| s.iter().find(|x| x.last_name == last).unwrap().id;
    let e = exam::create(&conn, beispiel(vec![c.id])).unwrap();
    Aufbau {
        exam: e.id,
        class: c.id,
        max: id_of("Muster"),
        eva: id_of("Beispiel"),
        conn,
    }
}

fn punkte(a: &Aufbau, student_id: Uuid, group: u32, item: u32, points: f64) {
    grading::set(
        &a.conn,
        a.exam,
        ScoreInput {
            student_id,
            group,
            item,
            points: Some(points),
            note: String::new(),
        },
    )
    .unwrap();
}

fn waehle(a: &Aufbau, student_id: Uuid, omitted: Vec<ItemRef>) -> grading::StudentResult {
    grading::set_variant(
        &a.conn,
        a.exam,
        VariantChoice {
            student_id,
            omitted,
        },
    )
    .unwrap()
}

// --- Prüfung ---------------------------------------------------------------

#[test]
fn optionale_punkte_und_varianten_werden_gespeichert_und_berechnet() {
    let a = aufbau();
    let e = exam::get(&a.conn, a.exam).unwrap();

    assert!(!e.groups[0].items[0].optional);
    assert!(e.groups[1].items[0].optional);
    assert_eq!(e.variants.len(), 1);
    let v = &e.variants[0];
    assert_eq!(v.omitted, vec![at(1, 0)]);
    assert_eq!(v.label, "ohne Rechtschreibung");
    assert_eq!(v.max_points, 18.0);
    // „bis“ der besten Note ist die Gesamtpunktzahl der Variante.
    let bis: Vec<f64> = v.grades.iter().map(|g| g.to_points).collect();
    assert_eq!(bis, vec![8.5, 14.5, 18.0]);
}

#[test]
fn eine_variante_darf_nur_optionale_punkte_weglassen() {
    let conn = db::open_in_memory().unwrap();
    let c = class::create(&conn, ClassInput::new("7a", 2025)).unwrap();
    let mut input = beispiel(vec![c.id]);
    input.variants[0].omitted = vec![at(0, 0)];

    let err = exam::create(&conn, input).unwrap_err();

    assert_eq!(felder(&err), vec!["variants"]);
    assert!(
        meldungen(&err).contains("Gruppe 1, Punkt 1 ist kein optionaler Punkt"),
        "{}",
        meldungen(&err)
    );
}

#[test]
fn eine_variante_muss_etwas_weglassen_und_jede_kombination_gibt_es_einmal() {
    let conn = db::open_in_memory().unwrap();
    let c = class::create(&conn, ClassInput::new("7a", 2025)).unwrap();
    let mut leer = beispiel(vec![c.id]);
    leer.variants[0].omitted.clear();
    let err = exam::create(&conn, leer).unwrap_err();
    assert!(meldungen(&err).contains("mindestens einen optionalen Punkt weglassen"));

    let mut doppelt = beispiel(vec![c.id]);
    let mut zweite = doppelt.variants[0].clone();
    zweite.omitted = vec![at(1, 0), at(1, 0)];
    doppelt.variants.push(zweite);
    let err = exam::create(&conn, doppelt).unwrap_err();
    assert!(
        meldungen(&err).contains("diese Kombination gibt es schon"),
        "{}",
        meldungen(&err)
    );
}

#[test]
fn die_matrix_einer_variante_folgt_den_regeln_der_hauptmatrix() {
    let conn = db::open_in_memory().unwrap();
    let c = class::create(&conn, ClassInput::new("7a", 2025)).unwrap();
    let mut input = beispiel(vec![c.id]);
    // 19 liegt über den 18 Punkten der Variante (aber nicht über den 20).
    input.variants[0].grades = vec![grade("6", 0.0), grade("1", 19.0)];

    let err = exam::create(&conn, input).unwrap_err();

    assert_eq!(felder(&err), vec!["variants"]);
    let text = meldungen(&err);
    assert!(text.contains("Variante 1 (ohne Rechtschreibung)"), "{text}");
    assert!(text.contains("liegt über der Gesamtpunktzahl 18"), "{text}");
}

#[test]
fn mehrere_optionale_punkte_ergeben_mehrere_kombinationen() {
    let conn = db::open_in_memory().unwrap();
    let c = class::create(&conn, ClassInput::new("7a", 2025)).unwrap();
    let mut input = beispiel(vec![c.id]);
    input.variants.push(VariantInput {
        omitted: vec![at(1, 1), at(1, 0)],
        grades: vec![grade("6", 0.0), grade("1", 14.0)],
    });

    let e = exam::create(&conn, input).unwrap();

    assert_eq!(
        e.variants[1].omitted,
        vec![at(1, 0), at(1, 1)],
        "aufsteigend"
    );
    assert_eq!(e.variants[1].label, "ohne Rechtschreibung, Ausdruck");
    assert_eq!(e.variants[1].max_points, 16.0);
}

#[test]
fn die_vorschau_rechnet_varianten_ohne_zu_pruefen() {
    let input = beispiel(Vec::new());
    let p = exam::preview(&input);
    assert_eq!(p.variants.len(), 1);
    assert_eq!(p.variants[0].label, "ohne Rechtschreibung");
    assert_eq!(p.variants[0].max_points, 18.0);
    assert_eq!(
        p.variants[0].grade_to_points,
        vec![Some(8.5), Some(14.5), Some(18.0)]
    );
}

// --- Duplikat --------------------------------------------------------------

#[test]
fn eine_kopie_uebernimmt_alles_ausser_der_bewertung() {
    let a = aufbau();
    punkte(&a, a.max, 0, 0, 12.0);
    waehle(&a, a.max, vec![at(1, 0)]);

    let copy = exam::duplicate(&a.conn, a.exam).unwrap();

    let source = exam::get(&a.conn, a.exam).unwrap();
    assert_ne!(copy.id, source.id);
    assert_eq!(copy.name, "Aufsatz (Kopie)");
    assert_eq!(copy.class_ids, source.class_ids);
    assert_eq!(copy.groups, source.groups);
    assert_eq!(copy.grades, source.grades);
    assert_eq!(copy.variants, source.variants);
    assert_eq!(copy.with_notes, source.with_notes);
    let results = grading::results(&a.conn, copy.id, a.class).unwrap();
    assert!(
        results
            .iter()
            .all(|r| r.grade.is_none() && r.variant.is_none())
    );
    // Die Vorlage bleibt unverändert.
    let old = grading::results(&a.conn, a.exam, a.class).unwrap();
    assert!(old.iter().any(|r| r.total == 12.0));
}

#[test]
fn ein_langer_name_bleibt_als_kopie_im_erlaubten_rahmen() {
    let a = aufbau();
    let mut input = exam::get(&a.conn, a.exam).unwrap().to_input();
    input.name = "x".repeat(exam::NAME_MAX);
    exam::update(&a.conn, a.exam, input).unwrap();

    let copy = exam::duplicate(&a.conn, a.exam).unwrap();

    assert_eq!(copy.name.chars().count(), exam::NAME_MAX);
    assert!(copy.name.ends_with(" (Kopie)"));
}

#[test]
fn die_kopie_schlaegt_die_texte_ihrer_vorlage_vor() {
    let a = aufbau();
    grading::set_remark(
        &a.conn,
        a.exam,
        RemarkInput {
            student_id: a.max,
            text: "Tolle Leistung".into(),
        },
    )
    .unwrap();
    let copy = exam::duplicate(&a.conn, a.exam).unwrap();
    let kopie_der_kopie = exam::duplicate(&a.conn, copy.id).unwrap();

    for id in [copy.id, kopie_der_kopie.id] {
        let list = grading::suggest(
            &a.conn,
            id,
            SuggestInput {
                kind: SuggestKind::Remark,
                query: "toll".into(),
                // In der Kopie ist Max nicht der Verfasser — sein Text aus der
                // Vorlage zählt.
                exclude_student_id: Some(a.max),
            },
        )
        .unwrap();
        assert_eq!(list, vec!["Tolle Leistung".to_string()]);
    }

    // Ist die Vorlage gelöscht, bleibt die Kopie, nur ohne diese Vorschläge.
    exam::delete(&a.conn, a.exam).unwrap();
    let list = grading::suggest(
        &a.conn,
        copy.id,
        SuggestInput {
            kind: SuggestKind::Remark,
            query: String::new(),
            exclude_student_id: None,
        },
    )
    .unwrap();
    assert!(list.is_empty());
    assert!(exam::get(&a.conn, copy.id).is_ok());
}

// --- Bewertung -------------------------------------------------------------

#[test]
fn ohne_wahl_zaehlen_alle_punkte_und_die_hauptmatrix() {
    let a = aufbau();
    punkte(&a, a.eva, 0, 0, 14.0);
    punkte(&a, a.eva, 1, 0, 2.0);

    let r = &grading::results(&a.conn, a.exam, a.class).unwrap()[0];

    assert_eq!(r.student.last_name, "Beispiel");
    assert_eq!(r.variant, None);
    assert_eq!(r.max_points, 20.0);
    assert_eq!(r.total, 16.0);
    assert_eq!(r.grade.as_deref(), Some("3"));
}

#[test]
fn mit_variante_entfaellt_der_punkt_und_die_note_kommt_aus_ihrer_matrix() {
    let a = aufbau();
    punkte(&a, a.max, 0, 0, 14.0);
    punkte(&a, a.max, 1, 0, 2.0);
    punkte(&a, a.max, 1, 1, 1.0);

    let r = waehle(&a, a.max, vec![at(1, 0)]);

    assert_eq!(r.variant, Some(0));
    assert_eq!(r.max_points, 18.0);
    assert!(r.groups[1].scores[0].omitted);
    assert!(!r.groups[1].scores[1].omitted);
    // Die Rechtschreibung ist gespeichert, zählt aber nicht.
    assert_eq!(r.groups[1].scores[0].points, Some(2.0));
    assert_eq!(r.groups[1].points, 1.0);
    assert_eq!(r.groups[1].max_points, 2.0);
    assert_eq!(r.groups[0].max_points, 16.0);
    assert_eq!(r.total, 15.0);
    // 15 ist in der Variante die 1, in der Hauptmatrix wäre es die 3.
    assert_eq!(r.grade.as_deref(), Some("1"));

    // Zurück zu „alle Punkte zählen“: Die Rechtschreibung zählt wieder.
    let r = waehle(&a, a.max, Vec::new());
    assert_eq!(r.variant, None);
    assert_eq!(r.total, 17.0);
}

#[test]
fn eine_kombination_ohne_notenschluessel_gibt_es_nicht() {
    let a = aufbau();
    let err = grading::set_variant(
        &a.conn,
        a.exam,
        VariantChoice {
            student_id: a.max,
            omitted: vec![at(1, 1)],
        },
    )
    .unwrap_err();
    assert_eq!(felder(&err), vec!["variant"]);
}

#[test]
fn auf_einen_entfallenden_punkt_lassen_sich_keine_punkte_eintragen() {
    let a = aufbau();
    waehle(&a, a.max, vec![at(1, 0)]);
    let err = grading::set(
        &a.conn,
        a.exam,
        ScoreInput {
            student_id: a.max,
            group: 1,
            item: 0,
            points: Some(1.0),
            note: String::new(),
        },
    )
    .unwrap_err();
    assert_eq!(felder(&err), vec!["points"]);
}

#[test]
fn faellt_die_variante_weg_zaehlen_wieder_alle_punkte() {
    let a = aufbau();
    punkte(&a, a.max, 1, 0, 2.0);
    waehle(&a, a.max, vec![at(1, 0)]);
    let mut input = exam::get(&a.conn, a.exam).unwrap().to_input();
    input.variants.clear();

    exam::update(&a.conn, a.exam, input).unwrap();

    let r = grading::results(&a.conn, a.exam, a.class)
        .unwrap()
        .into_iter()
        .find(|r| r.student.id == a.max)
        .unwrap();
    assert_eq!(r.variant, None);
    assert_eq!(r.total, 2.0);
    // Auch nach erneutem Anlegen der Variante bleibt die alte Wahl weg.
    let mut input = exam::get(&a.conn, a.exam).unwrap().to_input();
    input.variants = beispiel(Vec::new()).variants;
    exam::update(&a.conn, a.exam, input).unwrap();
    let r = grading::results(&a.conn, a.exam, a.class)
        .unwrap()
        .into_iter()
        .find(|r| r.student.id == a.max)
        .unwrap();
    assert_eq!(r.variant, None);
}

#[test]
fn bleibt_die_kombination_beim_aendern_erhalten_bleibt_auch_die_wahl() {
    let a = aufbau();
    waehle(&a, a.max, vec![at(1, 0)]);
    let mut input = exam::get(&a.conn, a.exam).unwrap().to_input();
    input.variants[0].grades = vec![grade("6", 0.0), grade("1", 12.0)];

    exam::update(&a.conn, a.exam, input).unwrap();

    let r = grading::results(&a.conn, a.exam, a.class)
        .unwrap()
        .into_iter()
        .find(|r| r.student.id == a.max)
        .unwrap();
    assert_eq!(r.variant, Some(0));
}

#[test]
fn der_notenschluessel_der_klasse_zaehlt_noten_aus_allen_varianten() {
    let a = aufbau();
    punkte(&a, a.max, 0, 0, 15.0);
    waehle(&a, a.max, vec![at(1, 0)]);
    punkte(&a, a.eva, 0, 0, 15.0);

    let key = grading::grade_key(&a.conn, a.exam, a.class).unwrap();

    let count = |g: &str| key.counts.iter().find(|c| c.grade == g).unwrap().count;
    assert_eq!(count("1"), 1, "Max: 15 von 18");
    assert_eq!(count("3"), 1, "Eva: 15 von 20");
    assert_eq!(key.graded, 2);
}

#[test]
fn der_entwurf_rechnet_mit_den_varianten_des_entwurfs() {
    let a = aufbau();
    punkte(&a, a.max, 0, 0, 15.0);
    waehle(&a, a.max, vec![at(1, 0)]);
    let mut input = exam::get(&a.conn, a.exam).unwrap().to_input();
    // Im Entwurf braucht die 1 in der Variante 16 Punkte.
    input.variants[0].grades = vec![grade("6", 0.0), grade("3", 9.0), grade("1", 16.0)];

    let keys = grading::draft_keys(&a.conn, a.exam, &input).unwrap();

    let count = |g: &str| {
        keys[0]
            .key
            .counts
            .iter()
            .find(|c| c.grade == g)
            .unwrap()
            .count
    };
    assert_eq!(count("3"), 1);
    assert_eq!(count("1"), 0);
}

// --- Export ----------------------------------------------------------------

fn xlsx_sheet(bytes: Vec<u8>, name: &str) -> String {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut s = String::new();
    zip.by_name(name).unwrap().read_to_string(&mut s).unwrap();
    s
}

#[test]
fn im_excel_export_steht_die_variante_mit_eigener_matrix() {
    let a = aufbau();
    punkte(&a, a.max, 0, 0, 15.0);
    punkte(&a, a.max, 1, 0, 2.0);
    waehle(&a, a.max, vec![at(1, 0)]);
    let bytes = export::build(&a.conn, a.exam).unwrap();
    let strings = xlsx_sheet(bytes.clone(), "xl/sharedStrings.xml");
    let grading_sheet = xlsx_sheet(bytes.clone(), "xl/worksheets/sheet1.xml");
    let class_sheet = xlsx_sheet(bytes, "xl/worksheets/sheet2.xml");

    assert!(
        strings.contains("Bewertungsmatrix ohne Rechtschreibung"),
        "{strings}"
    );
    assert!(strings.contains("Optional"), "{strings}");
    assert!(strings.contains(export::OMITTED), "{strings}");
    // Gesamtpunkte der Variante: alle Punkte minus Rechtschreibung (C8).
    assert!(grading_sheet.contains("<f>C11-C8</f>"), "{grading_sheet}");
    // Zwei Notenformeln mit verschiedenen Matrizen: die Hauptmatrix ab Zeile
    // 15, die der Variante weiter unten.
    let formulas: Vec<&str> = class_sheet
        .match_indices("INDEX(Bewertung!$A$")
        .map(|(i, _)| &class_sheet[i..i + 30])
        .collect();
    assert_eq!(formulas.len(), 2, "{class_sheet}");
    assert_ne!(formulas[0], formulas[1], "{formulas:?}");
    // Die Spalte, welche Matrix gilt, steht hinter der Note.
    assert!(strings.contains("Notenschlüssel"), "{strings}");
}

/// Text, wie er im Inhaltsstrom des PDF steht (WinAnsi, hexadezimal).
fn hex(text: &str) -> String {
    text.chars()
        .map(|c| {
            let byte = match c {
                'ä' => 0xE4,
                'ü' => 0xFC,
                'ö' => 0xF6,
                c => c as u8,
            };
            format!("{byte:02X}")
        })
        .collect()
}

fn pdf_text(a: &Aufbau, dir: &std::path::Path, file: &str) -> String {
    String::from_utf8_lossy(&export_pdf::build(&a.conn, dir, a.exam, a.class, file).unwrap())
        .into_owned()
}

#[test]
fn im_pdf_steht_entfaellt_und_die_matrix_der_variante() {
    let a = aufbau();
    let dir = tempfile::tempdir().unwrap();
    punkte(&a, a.max, 0, 0, 15.0);
    waehle(&a, a.max, vec![at(1, 0)]);

    let pdf = String::from_utf8_lossy(
        &export_pdf::build(
            &a.conn,
            dir.path(),
            a.exam,
            a.class,
            template::STUDENT_STANDARD_FILE,
        )
        .unwrap(),
    )
    .into_owned();

    for expected in ["Notenschlüssel: ohne Rechtschreibung", "entfällt", "18"] {
        assert!(pdf.contains(&hex(expected)), "{expected} fehlt");
    }
    // Die bis-Grenze der Variante (14,5) steht auf Max' Seite.
    assert!(pdf.contains(&hex("14,5")), "Matrix der Variante fehlt");
}

#[test]
fn die_klassenvorlage_zaehlt_je_notenschluessel_und_kennt_die_varianten() {
    let a = aufbau();
    let dir = tempfile::tempdir().unwrap();
    punkte(&a, a.max, 0, 0, 15.0);
    waehle(&a, a.max, vec![at(1, 0)]);
    punkte(&a, a.eva, 0, 0, 15.0);
    // Jeder Wert in einem eigenen Absatz, damit er am Stück im PDF steht.
    std::fs::write(
        dir.path().join("print_test_class_zaehlen.md"),
        "{{#noten}}\nH {{name}} {{anzahl}} {{anzahl_gesamt}}\n\n{{/noten}}\
         {{#varianten}}\nV {{name}} {{max_punkte}} {{anzahl_schueler}}\n\n\
         {{#noten}}\nW {{name}} {{anzahl}} {{anzahl_gesamt}}\n\n{{/noten}}{{/varianten}}",
    )
    .unwrap();

    let pdf = pdf_text(&a, dir.path(), "print_test_class_zaehlen.md");

    // Hauptmatrix: Eva (15 von 20) hat die 3, Max zählt hier nicht mit.
    assert!(pdf.contains(&hex("H 3 1 1")), "Eva in der Hauptmatrix");
    assert!(
        pdf.contains(&hex("H 1 0 1")),
        "Max nicht in der Hauptmatrix"
    );
    // Variante: Max (15 von 18) hat die 1.
    assert!(pdf.contains(&hex("V ohne Rechtschreibung 18 1")));
    assert!(pdf.contains(&hex("W 1 1 1")), "Max in der Variante");
    assert!(pdf.contains(&hex("W 3 0 1")), "Eva nicht in der Variante");
}

#[test]
fn die_standardvorlage_je_klasse_zeigt_notenschluessel_und_varianten() {
    let a = aufbau();
    let dir = tempfile::tempdir().unwrap();
    punkte(&a, a.max, 0, 0, 15.0);
    waehle(&a, a.max, vec![at(1, 0)]);

    let pdf = pdf_text(&a, dir.path(), template::CLASS_STANDARD_FILE);

    for expected in [
        "Notenschlüssel",
        "alle Punkte",
        "15 / 18",
        "Alle Punkte zählen (Höchstpunktzahl 20)",
        "ohne Rechtschreibung (Höchstpunktzahl 18)",
        "Alle Schüler zusammen",
    ] {
        assert!(pdf.contains(&hex(expected)), "{expected} fehlt");
    }
}

#[test]
fn ohne_varianten_bleibt_die_standardvorlage_je_klasse_wie_bisher() {
    let conn = db::open_in_memory().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let c = class::create(&conn, ClassInput::new("7a", 2025)).unwrap();
    student::add_many(&conn, c.id, "Muster, Max").unwrap();
    let mut input = beispiel(vec![c.id]);
    input.variants.clear();
    let e = exam::create(&conn, input).unwrap();

    let pdf = String::from_utf8_lossy(
        &export_pdf::build(&conn, dir.path(), e.id, c.id, template::CLASS_STANDARD_FILE).unwrap(),
    )
    .into_owned();

    assert!(pdf.contains(&hex("Notenspiegel")));
    for absent in [
        "Notenschlüssel",
        "Alle Schüler zusammen",
        "Alle Punkte zählen",
    ] {
        assert!(!pdf.contains(&hex(absent)), "{absent} gehört nicht hinein");
    }
}
