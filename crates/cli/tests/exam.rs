//! Abnahmetests der Kommandozeile für Prüfungen und Excel-Export.
//!
//! Wie `cli.rs`: geprüft wird, was ein Benutzer sieht. Die fachlichen Regeln
//! stehen in `crates/core/tests/exam.rs`.

use std::process::Command;

use tempfile::TempDir;

const FILTERS: &[(&str, &str)] = &[
    (
        r"[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}",
        "[uuid]",
    ),
    (r"\b[0-9a-f]{8}\b", "[id]"),
    (r"\d{4}-\d{2}-\d{2}T[0-9:.]+Z", "[zeit]"),
];

struct Ctx {
    dir: TempDir,
}

struct Output {
    stdout: String,
    stderr: String,
    code: i32,
}

impl Output {
    fn ok(self) -> Self {
        assert_eq!(
            self.code, 0,
            "erwartet 0, bekam {}:\n{}",
            self.code, self.stderr
        );
        self
    }
}

impl Ctx {
    fn new() -> Self {
        Self {
            dir: tempfile::Builder::new()
                .prefix("teacher-class-test-")
                .tempdir()
                .unwrap(),
        }
    }

    fn run(&self, args: &[&str]) -> Output {
        let out = Command::new(env!("CARGO_BIN_EXE_teacher-class"))
            .args(args)
            .arg("--data-dir")
            .arg(self.dir.path().join("data"))
            .arg("--config-dir")
            .arg(self.dir.path().join("config"))
            .stdin(std::process::Stdio::null())
            .output()
            .expect("teacher-class startbar");
        Output {
            stdout: String::from_utf8(out.stdout).unwrap(),
            stderr: String::from_utf8(out.stderr).unwrap(),
            code: out.status.code().expect("kein Signal"),
        }
    }

    /// Kurzkennung aus einer Rückmeldung wie `Angelegt: a1b2c3d4  Name`.
    fn id_of(out: &Output) -> String {
        out.stdout
            .split_whitespace()
            .nth(1)
            .expect("Kurzkennung in der Rückmeldung")
            .to_string()
    }

    fn seed_class(&self) -> String {
        let id = Self::id_of(&self.run(&["class", "add", "7a", "2025"]).ok());
        self.run(&["student", "add", &id, "Muster, Max\nBeispiel, Eva"])
            .ok();
        id
    }

    fn seed_exam(&self, class: &str) -> String {
        Self::id_of(
            &self
                .run(&[
                    "exam",
                    "add",
                    "Klassenarbeit 1",
                    "--class",
                    class,
                    "--group",
                    "Aufgabe 1: a=4; b=2,5",
                    "--group",
                    "Aufgabe 2: a=13.5",
                    "--grade",
                    "6=0",
                    "--grade",
                    "3=10",
                    "--grade",
                    "1=17",
                ])
                .ok(),
        )
    }
}

fn snapshot(name: &str, text: &str) {
    let text = text
        .lines()
        .map(str::trim_end)
        .collect::<Vec<_>>()
        .join("\n");
    insta::with_settings!({filters => FILTERS.to_vec()}, {
        insta::assert_snapshot!(name, text);
    });
}

#[test]
fn pruefung_zeigt_schema_und_berechnete_matrix() {
    let ctx = Ctx::new();
    let class = ctx.seed_class();
    let id = ctx.seed_exam(&class);
    snapshot("pruefung", &ctx.run(&["exam", "show", &id]).ok().stdout);
}

#[test]
fn pruefungsliste_ist_eine_tabelle() {
    let ctx = Ctx::new();
    let class = ctx.seed_class();
    ctx.seed_exam(&class);
    snapshot("pruefungen", &ctx.run(&["exam", "list"]).ok().stdout);
}

#[test]
fn leere_pruefungsliste_sagt_wie_es_weitergeht() {
    let ctx = Ctx::new();
    let out = ctx.run(&["exam", "list"]).ok().stdout;
    assert!(out.contains("exam add"), "{out}");
}

#[test]
fn pruefungsliste_als_json_ist_ein_array() {
    let ctx = Ctx::new();
    let class = ctx.seed_class();
    ctx.seed_exam(&class);
    let out = ctx.run(&["exam", "list", "--json"]).ok().stdout;
    let list: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(list[0]["max_points"], 20.0);
    assert_eq!(list[0]["grades"][0]["to_points"], 9.5);
}

#[test]
fn die_niedrigste_note_braucht_null_punkte() {
    let ctx = Ctx::new();
    let class = ctx.seed_class();
    let out = ctx.run(&[
        "exam", "add", "Test", "--class", &class, "--group", "A: a=4", "--grade", "1=2",
    ]);
    assert_eq!(out.code, 4, "{}", out.stderr);
    assert!(out.stderr.contains("0 Punkten"), "{}", out.stderr);
}

#[test]
fn eine_unlesbare_gruppe_ist_ein_aufrufsfehler() {
    let ctx = Ctx::new();
    let class = ctx.seed_class();
    let out = ctx.run(&[
        "exam",
        "add",
        "Test",
        "--class",
        &class,
        "--group",
        "ohne Doppelpunkt",
        "--grade",
        "1=0",
    ]);
    assert_eq!(out.code, 2, "{}", out.stderr);
}

#[test]
fn export_schreibt_eine_xlsx_datei() {
    let ctx = Ctx::new();
    let class = ctx.seed_class();
    let id = ctx.seed_exam(&class);
    let target = ctx.dir.path().join("pruefung.xlsx");
    ctx.run(&["exam", "export", &id, "--out", target.to_str().unwrap()])
        .ok();
    let bytes = std::fs::read(&target).unwrap();
    assert_eq!(&bytes[..2], b"PK");

    let wrong = ctx.dir.path().join("pruefung.csv");
    let out = ctx.run(&["exam", "export", &id, "--out", wrong.to_str().unwrap()]);
    assert_eq!(out.code, 4, "{}", out.stderr);
}

#[test]
fn export_pdf_schreibt_ein_pdf_je_klasse() {
    let ctx = Ctx::new();
    let class = ctx.seed_class();
    let id = ctx.seed_exam(&class);
    let target = ctx.dir.path().join("klasse.pdf");
    ctx.run(&[
        "exam",
        "export-pdf",
        &id,
        &class,
        "--out",
        target.to_str().unwrap(),
    ])
    .ok();
    assert_eq!(&std::fs::read(&target).unwrap()[..5], b"%PDF-");

    let wrong = ctx.dir.path().join("klasse.xlsx");
    let out = ctx.run(&[
        "exam",
        "export-pdf",
        &id,
        &class,
        "--out",
        wrong.to_str().unwrap(),
    ]);
    assert_eq!(out.code, 4, "{}", out.stderr);
}

/// Prüfung mit Beschreibung und Begründungen; gibt (Prüfung, Max) zurück.
fn seed_graded(ctx: &Ctx, class: &str) -> (String, String) {
    let exam = Ctx::id_of(
        &ctx.run(&[
            "exam",
            "add",
            "Klassenarbeit 1",
            "--class",
            class,
            "--group",
            "Aufgabe 1: a=4|Rechenweg angeben; b=2,5",
            "--group",
            "Aufgabe 2: a=13.5",
            "--grade",
            "6=0",
            "--grade",
            "3=10",
            "--grade",
            "1=17",
            "--notes",
        ])
        .ok(),
    );
    let list = ctx.run(&["student", "list", class]).ok().stdout;
    let max = list
        .lines()
        .find(|l| l.contains("Muster, Max"))
        .and_then(|l| l.split_whitespace().next())
        .expect("Max in der Liste")
        .to_string();
    (exam, max)
}

#[test]
fn die_beschreibung_steht_in_der_pruefungsansicht() {
    let ctx = Ctx::new();
    let class = ctx.seed_class();
    let (exam, _) = seed_graded(&ctx, &class);
    snapshot(
        "pruefung_mit_beschreibung",
        &ctx.run(&["exam", "show", &exam]).ok().stdout,
    );
}

#[test]
fn abschluss_satz_und_vorschlaege() {
    let ctx = Ctx::new();
    let class = ctx.seed_class();
    let (exam, max) = seed_graded(&ctx, &class);

    let text = ctx
        .run(&["exam", "remark", &exam, &max, "Tolle Leistung! Weiter so"])
        .ok()
        .stdout;
    assert!(text.contains("Abschluss-Satz gesetzt"), "{text}");

    let json = ctx
        .run(&["exam", "results", &exam, "--class", &class, "--json"])
        .ok()
        .stdout;
    let results: serde_json::Value = serde_json::from_str(&json).unwrap();
    let remarks: Vec<&str> = results
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["remark"].as_str().unwrap())
        .collect();
    assert!(
        remarks.contains(&"Tolle Leistung! Weiter so"),
        "{remarks:?}"
    );

    let json = ctx
        .run(&["exam", "suggest", &exam, "weiter", "--remark", "--json"])
        .ok()
        .stdout;
    let list: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(list, serde_json::json!(["Tolle Leistung! Weiter so"]));

    let text = ctx
        .run(&["exam", "suggest", &exam, "gibtsnicht"])
        .ok()
        .stdout;
    assert!(text.contains("Keine Vorschläge"), "{text}");

    // Der Satz steht jetzt in der zentralen Liste; dort bleibt er, auch wenn
    // er beim Schüler wieder gelöscht wird.
    ctx.run(&["exam", "remark", &exam, &max]).ok();
    let text = ctx.run(&["exam", "suggest", &exam, "--remark"]).ok().stdout;
    assert!(text.contains("Tolle Leistung! Weiter so"), "{text}");
}

#[test]
fn faecher_und_vorschlaege_lassen_sich_zentral_pflegen() {
    let ctx = Ctx::new();
    let class = ctx.seed_class();
    ctx.run(&["subject", "add", "Mathe"]).ok();
    ctx.run(&["subject", "add", "Deutsch"]).ok();
    ctx.run(&["suggestion", "add", "Rechenweg fehlt", "--subject", "mathe"])
        .ok();
    ctx.run(&["suggestion", "add", "Komma fehlt", "--subject", "Deutsch"])
        .ok();
    let allgemein = Ctx::id_of(&ctx.run(&["suggestion", "add", "Sauber gearbeitet"]).ok());

    let (exam, max) = seed_graded(&ctx, &class);
    let text = ctx.run(&["exam", "subject", &exam, "Mathe"]).ok().stdout;
    assert!(text.contains("Fach: Mathe"), "{text}");
    let show = ctx.run(&["exam", "show", &exam]).ok().stdout;
    assert!(show.contains("Fach: Mathe"), "{show}");

    // Beim Bewerten: die des Fachs und die ohne Fach, nicht die aus Deutsch.
    let json = ctx.run(&["exam", "suggest", &exam, "--json"]).ok().stdout;
    let list: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(
        list,
        serde_json::json!(["Rechenweg fehlt", "Sauber gearbeitet"])
    );

    // Ein neuer Text aus der Bewertung landet mit dem Fach in der Liste.
    ctx.run(&[
        "exam",
        "score",
        &exam,
        &max,
        "1",
        "1",
        "--points",
        "3",
        "--note",
        "Skizze fehlt",
    ])
    .ok();
    let text = ctx
        .run(&["suggestion", "list", "--subject", "Mathe"])
        .ok()
        .stdout;
    assert!(text.contains("Skizze fehlt"), "{text}");
    assert!(text.contains("Rechenweg fehlt"), "{text}");
    assert!(!text.contains("Komma"), "{text}");

    ctx.run(&["suggestion", "edit", &allgemein, "--subject", "Deutsch"])
        .ok();
    let text = ctx.run(&["suggestion", "list", "--general"]).ok().stdout;
    assert!(text.contains("Keine Vorschläge"), "{text}");
    ctx.run(&["suggestion", "rm", &allgemein]).ok();

    let text = ctx.run(&["subject", "list"]).ok().stdout;
    assert!(text.contains("Mathe"), "{text}");
    ctx.run(&["subject", "rm", "Mathe", "--yes"]).ok();
    let show = ctx.run(&["exam", "show", &exam]).ok().stdout;
    assert!(!show.contains("Fach:"), "{show}");
    let text = ctx.run(&["suggestion", "list", "--general"]).ok().stdout;
    assert!(text.contains("Rechenweg fehlt"), "{text}");
}

#[test]
fn ein_doppeltes_fach_ist_ein_eingabefehler() {
    let ctx = Ctx::new();
    ctx.run(&["subject", "add", "Mathe"]).ok();
    let out = ctx.run(&["subject", "add", "mathe"]);
    assert_eq!(out.code, 4, "{}", out.stderr);
    let out = ctx.run(&["exam", "subject", "abcdef12", "Physik"]);
    assert_ne!(out.code, 0);
}

#[test]
fn bewerten_traegt_ein_und_die_ergebnisse_zeigen_summe_und_note() {
    let ctx = Ctx::new();
    let class = ctx.seed_class();
    let (exam, max) = seed_graded(&ctx, &class);

    ctx.run(&[
        "exam",
        "score",
        &exam,
        &max,
        "1",
        "1",
        "--points",
        "4",
        "--note",
        "Rechenweg ok",
    ])
    .ok();
    ctx.run(&["exam", "score", &exam, &max, "2", "1", "--points", "13,5"])
        .ok();

    snapshot(
        "ergebnisse",
        &ctx.run(&["exam", "results", &exam, "--class", &class])
            .ok()
            .stdout,
    );

    let json = ctx
        .run(&["exam", "results", &exam, "--class", &class, "--json"])
        .ok()
        .stdout;
    let results: serde_json::Value = serde_json::from_str(&json).unwrap();
    let max = results
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["student"]["last_name"] == "Muster")
        .unwrap();
    assert_eq!(max["total"], 17.5);
    assert_eq!(max["grade"], "1");
    assert_eq!(max["groups"][0]["scores"][0]["note"], "Rechenweg ok");

    // Notenschlüssel: Anzahl je Note und Schnitt.
    let json = ctx
        .run(&["exam", "key", &exam, "--class", &class, "--json"])
        .ok()
        .stdout;
    let key: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(key["graded"], 1);
    assert_eq!(key["average"], 1.0);
    let text = ctx
        .run(&["exam", "key", &exam, "--class", &class])
        .ok()
        .stdout;
    assert!(text.contains("Schnitt 1.00"), "{text}");
}

#[test]
fn ungueltige_punkte_sind_ein_eingabefehler() {
    let ctx = Ctx::new();
    let class = ctx.seed_class();
    let (exam, max) = seed_graded(&ctx, &class);
    let out = ctx.run(&["exam", "score", &exam, &max, "1", "1", "--points", "5"]);
    assert_eq!(out.code, 4, "{}", out.stderr);
    // Gruppe 0 gibt es auf der Kommandozeile nicht (sie zählt ab 1).
    let out = ctx.run(&["exam", "score", &exam, &max, "0", "1", "--points", "1"]);
    assert_eq!(out.code, 4, "{}", out.stderr);
}

#[test]
fn begruendungen_ohne_notes_werden_abgelehnt() {
    let ctx = Ctx::new();
    let class = ctx.seed_class();
    let exam = ctx.seed_exam(&class);
    let list = ctx.run(&["student", "list", &class]).ok().stdout;
    let max = list
        .lines()
        .find(|l| l.contains("Muster, Max"))
        .and_then(|l| l.split_whitespace().next())
        .unwrap()
        .to_string();
    let out = ctx.run(&[
        "exam", "score", &exam, &max, "1", "1", "--points", "1", "--note", "x",
    ]);
    assert_eq!(out.code, 4, "{}", out.stderr);
}

#[test]
fn loeschen_verlangt_bestaetigung() {
    let ctx = Ctx::new();
    let class = ctx.seed_class();
    let id = ctx.seed_exam(&class);
    let out = ctx.run(&["exam", "rm", &id]);
    assert_ne!(out.code, 0);
    assert!(out.stderr.contains("--yes"), "{}", out.stderr);
    ctx.run(&["exam", "rm", &id, "--yes"]).ok();
    assert_eq!(ctx.run(&["exam", "show", &id]).code, 3);
}

#[test]
fn export_pdf_nimmt_eine_klassenvorlage_und_listet_die_vorlagen() {
    let ctx = Ctx::new();
    let class = ctx.seed_class();
    let id = ctx.seed_exam(&class);

    // Die Liste legt Ordner und Standards an und nennt den Ordner.
    let list = ctx.run(&["exam", "templates"]).ok().stdout;
    assert!(list.contains("print_test_student_standard.md"), "{list}");
    assert!(list.contains("print_test_class_standard.md"), "{list}");
    assert!(list.contains("Ordner:"), "{list}");
    let json = ctx.run(&["--json", "exam", "templates"]).ok().stdout;
    assert!(
        json.contains("\"class\"") && json.contains("\"templates\""),
        "{json}"
    );

    let target = ctx.dir.path().join("uebersicht.pdf");
    ctx.run(&[
        "exam",
        "export-pdf",
        &id,
        &class,
        "--out",
        target.to_str().unwrap(),
        "--template",
        "print_test_class_standard.md",
    ])
    .ok();
    assert_eq!(&std::fs::read(&target).unwrap()[..5], b"%PDF-");
}

#[test]
fn export_pdf_bricht_bei_einem_vorlagenfehler_ab_und_schreibt_nichts() {
    let ctx = Ctx::new();
    let class = ctx.seed_class();
    let id = ctx.seed_exam(&class);
    ctx.run(&["exam", "templates"]).ok();
    let dir = ctx.dir.path().join("data").join("Templates");
    std::fs::write(
        dir.join("print_test_student_kaputt.md"),
        "# {{gibtsnicht}}\n",
    )
    .unwrap();

    let target = ctx.dir.path().join("kaputt.pdf");
    let out = ctx.run(&[
        "exam",
        "export-pdf",
        &id,
        &class,
        "--out",
        target.to_str().unwrap(),
        "--template",
        "print_test_student_kaputt.md",
    ]);
    assert_eq!(out.code, 4, "{}", out.stderr);
    assert!(
        out.stderr.contains("print_test_student_kaputt.md, Zeile 1"),
        "{}",
        out.stderr
    );
    assert!(!target.exists());
}

/// Eine Prüfung mit optionaler Rechtschreibung und einer Variante ohne sie.
fn seed_variant_exam(ctx: &Ctx, class: &str) -> String {
    Ctx::id_of(
        &ctx.run(&[
            "exam",
            "add",
            "Aufsatz",
            "--class",
            class,
            "--group",
            "Inhalt: Aufgabe=16",
            "--group",
            "Sprache: Rechtschreibung=2*; Ausdruck=2*",
            "--grade",
            "6=0",
            "--grade",
            "1=17",
            "--variant",
            "2.1: 6=0 1=15",
        ])
        .ok(),
    )
}

#[test]
fn optionale_punkte_und_varianten_stehen_in_der_pruefung() {
    let ctx = Ctx::new();
    let class = ctx.seed_class();
    let id = seed_variant_exam(&ctx, &class);
    snapshot(
        "pruefung_mit_variante",
        &ctx.run(&["exam", "show", &id]).ok().stdout,
    );

    let out = ctx.run(&["exam", "show", &id, "--json"]).ok().stdout;
    let exam: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(exam["groups"][1]["items"][0]["optional"], true);
    assert_eq!(exam["variants"][0]["label"], "ohne Rechtschreibung");
    assert_eq!(exam["variants"][0]["max_points"], 18.0);
}

#[test]
fn eine_variante_mit_einem_pflichtpunkt_ist_ein_eingabefehler() {
    let ctx = Ctx::new();
    let class = ctx.seed_class();
    let out = ctx.run(&[
        "exam",
        "add",
        "Test",
        "--class",
        &class,
        "--group",
        "A: a=4; b=2*",
        "--grade",
        "1=0",
        "--variant",
        "1.1: 1=0",
    ]);
    assert_eq!(out.code, 4, "{}", out.stderr);
    assert!(
        out.stderr.contains("kein optionaler Punkt"),
        "{}",
        out.stderr
    );
}

#[test]
fn ein_schueler_bekommt_eine_variante_und_ihre_note() {
    let ctx = Ctx::new();
    let class = ctx.seed_class();
    let id = seed_variant_exam(&ctx, &class);
    let students = ctx.run(&["student", "list", &class, "--json"]).ok().stdout;
    let students: serde_json::Value = serde_json::from_str(&students).unwrap();
    let max = students
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["last_name"] == "Muster")
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    ctx.run(&["exam", "score", &id, &max, "1", "1", "--points", "15"])
        .ok();

    let out = ctx.run(&["exam", "variant", &id, &max, "2.1"]).ok().stdout;
    assert!(out.contains("ohne Rechtschreibung, Note 1"), "{out}");
    let results = ctx
        .run(&["exam", "results", &id, "--class", &class])
        .ok()
        .stdout;
    assert!(
        results.contains("ohne Rechtschreibung (max. 18)"),
        "{results}"
    );

    // Eine Kombination ohne eigenen Notenschlüssel gibt es nicht.
    let out = ctx.run(&["exam", "variant", &id, &max, "2.2"]);
    assert_eq!(out.code, 4, "{}", out.stderr);

    // Ohne Angabe zählen wieder alle Punkte.
    let out = ctx.run(&["exam", "variant", &id, &max]).ok().stdout;
    assert!(out.contains("alle Punkte zählen, Note 6"), "{out}");
}

#[test]
fn duplicate_legt_eine_kopie_ohne_bewertung_an() {
    let ctx = Ctx::new();
    let class = ctx.seed_class();
    let id = seed_variant_exam(&ctx, &class);

    let out = ctx.run(&["exam", "duplicate", &id]).ok();
    assert!(out.stdout.contains("Aufsatz (Kopie)"), "{}", out.stdout);
    let copy = Ctx::id_of(&out);
    let shown = ctx.run(&["exam", "show", &copy, "--json"]).ok().stdout;
    let exam: serde_json::Value = serde_json::from_str(&shown).unwrap();
    assert_eq!(exam["variants"][0]["label"], "ohne Rechtschreibung");

    let json = ctx.run(&["exam", "duplicate", &id, "--json"]).ok().stdout;
    let value: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(value["name"], "Aufsatz (Kopie)");
}
