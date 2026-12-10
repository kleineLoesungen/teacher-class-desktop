//! Tests des Speicherorts der Datenbank.

use teacher_class_core::class::{self, ClassInput};
use teacher_class_core::{App, Config, Error, ErrorCode, Paths};

#[test]
fn ohne_wahl_liegt_die_datenbank_am_standardort_und_wird_angelegt() {
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths::under(dir.path());

    let app = App::open(paths.clone()).unwrap();

    assert_eq!(app.paths().db_file(), paths.default_db_file());
    assert!(paths.default_db_file().is_file());
}

#[test]
fn eine_neue_datenbank_wird_angelegt_und_beim_naechsten_start_benutzt() {
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths::under(dir.path());
    let ziel = dir.path().join("usb").join("klassen.sqlite3");

    let app = App::create_database(&paths, &ziel).unwrap();
    class::create(app.conn(), ClassInput::new("7a", 2025)).unwrap();
    assert_eq!(app.paths().db_file(), ziel);
    assert!(ziel.is_file());
    drop(app);

    let again = App::open(paths).unwrap();
    assert_eq!(again.paths().db_file(), ziel);
    assert_eq!(class::list(again.conn()).unwrap().len(), 1);
}

#[test]
fn eine_vorhandene_datenbank_wird_uebernommen() {
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths::under(dir.path());
    let ziel = dir.path().join("alt.sqlite3");
    let app = App::create_database(&paths, &ziel).unwrap();
    class::create(app.conn(), ClassInput::new("8b", 2024)).unwrap();
    drop(app);
    App::use_default_database(&paths).unwrap();

    let app = App::use_database(&paths, &ziel).unwrap();

    assert_eq!(class::list(app.conn()).unwrap()[0].name, "8b");
    assert_eq!(app.config().db_file.as_deref(), ziel.to_str());
}

#[test]
fn fehlt_die_datei_am_gewaehlten_ort_wird_nichts_still_angelegt() {
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths::under(dir.path());
    let ziel = dir.path().join("weg.sqlite3");
    drop(App::create_database(&paths, &ziel).unwrap());
    std::fs::remove_file(&ziel).unwrap();

    let err = App::open(paths).err().expect("Fehler erwartet");

    assert!(matches!(err, Error::DatabaseMissing { ref path } if *path == ziel));
    assert_eq!(err.code(), ErrorCode::DatabaseMissing);
    assert!(!ziel.exists(), "es darf keine leere Datei entstanden sein");
}

#[test]
fn zurueck_zum_standardort_vergisst_die_wahl() {
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths::under(dir.path());
    drop(App::create_database(&paths, &dir.path().join("x.sqlite3")).unwrap());

    let app = App::use_default_database(&paths).unwrap();

    assert_eq!(app.paths().db_file(), paths.default_db_file());
    assert_eq!(app.config().db_file, None);
    assert_eq!(Config::load(&paths.config_file()).unwrap().db_file, None);
}

#[test]
fn neu_anlegen_ueberschreibt_nie_eine_vorhandene_datei() {
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths::under(dir.path());
    let ziel = dir.path().join("wichtig.txt");
    std::fs::write(&ziel, "nicht anfassen").unwrap();

    let err = App::create_database(&paths, &ziel).err().unwrap();

    assert_eq!(err.fields().unwrap()[0].field, "db_file");
    assert_eq!(std::fs::read_to_string(&ziel).unwrap(), "nicht anfassen");
}

#[test]
fn eine_fehlende_datei_laesst_sich_nicht_als_vorhandene_waehlen() {
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths::under(dir.path());

    let err = App::use_database(&paths, &dir.path().join("nix.sqlite3"))
        .err()
        .unwrap();

    assert_eq!(err.fields().unwrap()[0].field, "db_file");
}

#[test]
fn eine_fremde_datei_wird_abgelehnt_und_der_alte_ort_bleibt() {
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths::under(dir.path());
    let fremd = dir.path().join("brief.txt");
    std::fs::write(
        &fremd,
        "Das ist keine Datenbank, sondern ein Brief an die Eltern.",
    )
    .unwrap();

    assert!(App::use_database(&paths, &fremd).is_err());

    let app = App::open(paths.clone()).unwrap();
    assert_eq!(app.config().db_file, None);
    assert_eq!(app.paths().db_file(), paths.default_db_file());
}

#[test]
fn ein_relativer_pfad_ist_ein_eingabefehler() {
    let config = Config {
        db_file: Some("daten.sqlite3".into()),
        ..Config::default()
    };

    let err = config.validate().unwrap_err();

    assert_eq!(err.fields().unwrap()[0].field, "db_file");
}

#[test]
fn set_config_aendert_den_speicherort_nicht() {
    // Sonst stünde in der Datei ein Ort, an dem die laufende Anwendung nicht
    // arbeitet.
    let dir = tempfile::tempdir().unwrap();
    let mut app = App::open(Paths::under(dir.path())).unwrap();
    let config = Config {
        db_file: Some(dir.path().join("anders.sqlite3").display().to_string()),
        ..app.config().clone()
    };

    let err = app.set_config(config).unwrap_err();

    assert_eq!(err.fields().unwrap()[0].field, "db_file");
}

/// Eine Datenbank im Stand vor den Varianten (Schemastand 6), mit Daten, wie
/// sie eine produktive Datei hat — angelegt mit den damaligen Migrationen.
fn datenbank_im_stand_6(file: &std::path::Path) {
    let conn = rusqlite::Connection::open(file).unwrap();
    for sql in [
        include_str!("../migrations/0001_init.sql"),
        include_str!("../migrations/0002_klassen.sql"),
        include_str!("../migrations/0003_pruefungen.sql"),
        include_str!("../migrations/0004_bewertung.sql"),
        include_str!("../migrations/0005_archiv.sql"),
        include_str!("../migrations/0006_abschluss.sql"),
    ] {
        conn.execute_batch(sql).unwrap();
    }
    conn.execute_batch(
        "PRAGMA user_version = 6;
         INSERT INTO classes (id, name, year, created_at)
             VALUES ('0190a000-0000-7000-8000-000000000001', '7a', 2025, '2025-09-01T08:00:00Z');
         INSERT INTO students (id, class_id, last_name, first_name, created_at)
             VALUES ('0190a000-0000-7000-8000-000000000002', '0190a000-0000-7000-8000-000000000001',
                     'Muster', 'Max', '2025-09-01T08:00:00Z');
         INSERT INTO exams (id, name, created_at, with_notes)
             VALUES ('0190a000-0000-7000-8000-000000000003', 'Klassenarbeit 1',
                     '2025-09-15T08:00:00Z', 1);
         INSERT INTO exam_classes (exam_id, class_id)
             VALUES ('0190a000-0000-7000-8000-000000000003', '0190a000-0000-7000-8000-000000000001');
         INSERT INTO exam_groups (id, exam_id, position, name)
             VALUES (1, '0190a000-0000-7000-8000-000000000003', 0, 'Aufgabe 1');
         INSERT INTO exam_items (group_id, position, name, max_half, description)
             VALUES (1, 0, 'a', 20, 'Rechenweg');
         INSERT INTO exam_grades (exam_id, name, from_half)
             VALUES ('0190a000-0000-7000-8000-000000000003', '6', 0),
                    ('0190a000-0000-7000-8000-000000000003', '1', 16);
         INSERT INTO exam_scores (exam_id, student_id, group_pos, item_pos, points_half, note)
             VALUES ('0190a000-0000-7000-8000-000000000003', '0190a000-0000-7000-8000-000000000002',
                     0, 0, 17, 'sauber gerechnet');
         INSERT INTO exam_remarks (exam_id, student_id, text)
             VALUES ('0190a000-0000-7000-8000-000000000003', '0190a000-0000-7000-8000-000000000002',
                     'Weiter so');",
    )
    .unwrap();
}

#[test]
fn eine_vorhandene_datenbank_behaelt_beim_aktualisieren_alle_daten() {
    use teacher_class_core::{db, exam, grading};
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("klassen.sqlite3");
    datenbank_im_stand_6(&file);

    let conn = db::open(&file).unwrap();

    let exams = exam::list(&conn).unwrap();
    assert_eq!(exams.len(), 1);
    let e = &exams[0];
    assert_eq!(e.name, "Klassenarbeit 1");
    assert!(e.with_notes);
    assert_eq!(e.groups[0].items[0].description, "Rechenweg");
    assert_eq!(e.groups[0].items[0].max_points, 10.0);
    assert!(
        !e.groups[0].items[0].optional,
        "alte Punkte sind nicht optional"
    );
    assert!(e.variants.is_empty());
    let results = grading::results(&conn, e.id, e.class_ids[0]).unwrap();
    assert_eq!(results[0].student.last_name, "Muster");
    assert_eq!(results[0].total, 8.5);
    assert_eq!(results[0].grade.as_deref(), Some("1"));
    assert_eq!(results[0].groups[0].scores[0].note, "sauber gerechnet");
    assert_eq!(results[0].remark, "Weiter so");
    assert_eq!(results[0].variant, None);
    assert_eq!(e.subject_id, None, "alte Prüfungen haben kein Fach");
}

#[test]
fn texte_aus_alten_bewertungen_werden_einmal_vorschlaege_ohne_fach() {
    use teacher_class_core::grading::{self, SuggestInput, SuggestKind};
    use teacher_class_core::{db, suggestion};
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("klassen.sqlite3");
    datenbank_im_stand_6(&file);
    // Ein zweiter Schüler mit demselben Text: daraus wird kein zweiter Vorschlag.
    let old = rusqlite::Connection::open(&file).unwrap();
    old.execute_batch(
        "INSERT INTO students (id, class_id, last_name, first_name, created_at)
             VALUES ('0190a000-0000-7000-8000-000000000004', '0190a000-0000-7000-8000-000000000001',
                     'Beispiel', 'Eva', '2025-09-01T08:00:00Z');
         INSERT INTO exam_scores (exam_id, student_id, group_pos, item_pos, points_half, note)
             VALUES ('0190a000-0000-7000-8000-000000000003', '0190a000-0000-7000-8000-000000000004',
                     0, 0, 10, 'sauber gerechnet');
         INSERT INTO exam_remarks (exam_id, student_id, text)
             VALUES ('0190a000-0000-7000-8000-000000000003', '0190a000-0000-7000-8000-000000000004',
                     'Weiter so');",
    )
    .unwrap();
    drop(old);

    let conn = db::open(&file).unwrap();

    let list: Vec<_> = suggestion::list(&conn)
        .unwrap()
        .into_iter()
        .map(|s| (s.kind, s.text, s.subject_id, s.uses))
        .collect();
    assert_eq!(
        list,
        vec![
            (SuggestKind::Note, "sauber gerechnet".to_string(), None, 2),
            (SuggestKind::Remark, "Weiter so".to_string(), None, 2),
        ]
    );
    let exam_id = teacher_class_core::exam::list(&conn).unwrap()[0].id;
    let vorschlag = grading::suggest(
        &conn,
        exam_id,
        SuggestInput {
            kind: SuggestKind::Note,
            query: "sauber".into(),
        },
    )
    .unwrap();
    assert_eq!(vorschlag, vec!["sauber gerechnet"]);
    // Die Bewertungen selbst sind unverändert.
    let scores: i64 = conn
        .query_row("SELECT count(*) FROM exam_scores", [], |r| r.get(0))
        .unwrap();
    assert_eq!(scores, 2);
}

#[test]
fn vor_dem_aktualisieren_entsteht_eine_sicherung_des_alten_stands() {
    use teacher_class_core::db;
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("klassen.sqlite3");
    datenbank_im_stand_6(&file);

    drop(db::open(&file).unwrap());

    let backup = db::backup_file(&file, 6);
    assert_eq!(backup, dir.path().join("klassen.sqlite3.v6.bak"));
    let old = rusqlite::Connection::open(&backup).unwrap();
    let version: i64 = old
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap();
    assert_eq!(version, 6, "die Sicherung ist der Stand vor der Migration");
    let scores: i64 = old
        .query_row("SELECT count(*) FROM exam_scores", [], |r| r.get(0))
        .unwrap();
    assert_eq!(scores, 1);

    // Beim nächsten Öffnen ist nichts mehr zu migrieren, und die Sicherung
    // bleibt, wie sie ist.
    let before = std::fs::read(&backup).unwrap();
    drop(db::open(&file).unwrap());
    assert_eq!(std::fs::read(&backup).unwrap(), before);
}

#[test]
fn eine_neue_datenbank_braucht_keine_sicherung() {
    use teacher_class_core::db;
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("neu.sqlite3");

    drop(db::open(&file).unwrap());

    let entries: Vec<_> = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n.ends_with(".bak"))
        .collect();
    assert!(entries.is_empty(), "{entries:?}");
}
