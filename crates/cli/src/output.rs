//! Ausgabe — für Menschen oder als JSON.
//!
//! **Jeder Befehl kann beides.** Wer einen neuen Unterbefehl schreibt, gibt
//! ihm beide Fassungen; ein `--json`, das bei manchen Befehlen nichts tut, ist
//! schlimmer als keins, weil ein Skript es nicht vorhersehen kann.
//!
//! Regeln für die JSON-Fassung:
//!
//! * Listen sind ein Array, kein Objekt mit Zähler — `jq '.[] | .name'`
//!   soll ohne Umweg gehen.
//! * Zeitstempel in UTC als RFC-3339-Text (macht `teacher_class_core` schon).

use teacher_class_core::class::Class;
use teacher_class_core::exam::Exam;
use teacher_class_core::grading::{GradeKey, StudentResult};
use teacher_class_core::student::Student;
use teacher_class_core::subject::Subject;
use teacher_class_core::suggestion::{SuggestKind, Suggestion};
use teacher_class_core::{Config, Paths, ids};
use uuid::Uuid;

pub struct Out {
    pub json: bool,
}

impl Out {
    /// Kurzform der Kennung, wie die Befehle sie wieder entgegennehmen. Die
    /// Begründung für „hinten statt vorn" steht in [`teacher_class_core::ids`].
    pub fn short_id(id: Uuid) -> String {
        ids::short_id(id)
    }

    pub fn classes(&self, classes: &[Class]) {
        if self.json {
            self.print(classes);
            return;
        }
        if classes.is_empty() {
            println!("Keine Klassen. Anlegen mit:  teacher-class class add 7a 2025");
            return;
        }
        let width = classes
            .iter()
            .map(|c| c.label().chars().count())
            .max()
            .unwrap_or(6)
            .clamp(6, 40);

        println!("{:<8}  {:<width$}  SCHÜLER", "ID", "KLASSE");
        for class in classes {
            println!(
                "{:<8}  {:<width$}  {}",
                Self::short_id(class.id),
                class.label(),
                class.student_count
            );
        }
    }

    pub fn students(&self, students: &[Student]) {
        if self.json {
            self.print(students);
            return;
        }
        if students.is_empty() {
            println!(
                "Keine Schüler. Anlegen mit:  teacher-class student add <KLASSE> \"Nachname, Vorname\""
            );
            return;
        }
        println!("{:<8}  NAME", "ID");
        for student in students {
            println!("{:<8}  {}", Self::short_id(student.id), student.label());
        }
    }

    pub fn exams(&self, exams: &[Exam]) {
        if self.json {
            self.print(exams);
            return;
        }
        if exams.is_empty() {
            println!(
                "Keine Prüfungen. Anlegen mit:  teacher-class exam add \"Name\" --class <KLASSE> \
                 --group \"Aufgabe 1: a=4\" --grade 6=0 --grade 1=3"
            );
            return;
        }
        let width = exams
            .iter()
            .map(|e| e.name.chars().count())
            .max()
            .unwrap_or(7)
            .clamp(7, 40);
        println!("{:<8}  {:<width$}  KLASSEN  PUNKTE", "ID", "PRÜFUNG");
        for exam in exams {
            println!(
                "{:<8}  {:<width$}  {:>7}  {:>6}",
                Self::short_id(exam.id),
                exam.name,
                exam.class_ids.len(),
                exam.max_points
            );
        }
    }

    /// Schema und Matrix einer Prüfung.
    pub fn exam_detail(&self, exam: &Exam, labels: &[String], subject: Option<&str>) {
        if self.json {
            self.print(exam);
            return;
        }
        println!("{}  ({})", exam.name, Self::short_id(exam.id));
        println!("Klassen: {}", labels.join(", "));
        if let Some(name) = subject {
            println!("Fach: {name}");
        }
        println!(
            "Begründungen: {}",
            if exam.with_notes { "ja" } else { "nein" }
        );
        println!();
        println!("Prüfungsschema");
        for (gi, group) in exam.groups.iter().enumerate() {
            println!("  {}. {}  (max. {})", gi + 1, group.name, group.max_points);
            for (ii, item) in group.items.iter().enumerate() {
                let label = format!("{}. {}", ii + 1, item.name);
                let line = if item.description.is_empty() {
                    format!("    {:<20} {}", label, item.max_points)
                } else {
                    format!(
                        "    {:<20} {:<6} {}",
                        label, item.max_points, item.description
                    )
                };
                if item.optional {
                    println!("{line}  (optional)");
                } else {
                    println!("{line}");
                }
            }
        }
        println!("  Gesamt: {}", exam.max_points);
        println!();
        println!("Bewertungsmatrix");
        println!("  {:<12} {:>6}  {:>6}", "NOTE", "AB", "BIS");
        for grade in &exam.grades {
            println!(
                "  {:<12} {:>6}  {:>6}",
                grade.name, grade.from_points, grade.to_points
            );
        }
        for variant in &exam.variants {
            let refs: Vec<String> = variant
                .omitted
                .iter()
                .map(|r| format!("{}.{}", r.group + 1, r.item + 1))
                .collect();
            println!();
            println!(
                "Bewertungsmatrix {}  ({}, max. {})",
                variant.label,
                refs.join(","),
                variant.max_points
            );
            println!("  {:<12} {:>6}  {:>6}", "NOTE", "AB", "BIS");
            for grade in &variant.grades {
                println!(
                    "  {:<12} {:>6}  {:>6}",
                    grade.name, grade.from_points, grade.to_points
                );
            }
        }
    }

    /// Die Bewertung der Schüler einer Klasse.
    pub fn results(&self, exam: &Exam, results: &[StudentResult]) {
        if self.json {
            self.print(results);
            return;
        }
        if results.is_empty() {
            println!("Keine Schüler in dieser Klasse.");
            return;
        }
        let width = results
            .iter()
            .map(|r| r.student.label().chars().count())
            .max()
            .unwrap_or(4)
            .clamp(4, 40);
        println!(
            "{:<8}  {:<width$}  {:>6}  NOTE   (max. {})",
            "ID", "NAME", "PUNKTE", exam.max_points
        );
        for r in results {
            let line = format!(
                "{:<8}  {:<width$}  {:>6}  {}",
                Self::short_id(r.student.id),
                r.student.label(),
                r.total,
                r.grade.as_deref().unwrap_or("–")
            );
            match r.variant.and_then(|i| exam.variants.get(i as usize)) {
                Some(v) => println!("{line}   {} (max. {})", v.label, v.max_points),
                None => println!("{line}"),
            }
        }
    }

    /// Textvorschläge, ein Text je Zeile.
    pub fn suggestions(&self, list: &[String]) {
        if self.json {
            self.print(list);
            return;
        }
        if list.is_empty() {
            println!("Keine Vorschläge.");
            return;
        }
        for text in list {
            println!("{text}");
        }
    }

    /// Die Fächer mit der Zahl ihrer Vorschläge und Prüfungen.
    pub fn subjects(&self, list: &[Subject]) {
        if self.json {
            self.print(list);
            return;
        }
        if list.is_empty() {
            println!("Keine Fächer. Anlegen mit:  teacher-class subject add Mathe");
            return;
        }
        let width = list
            .iter()
            .map(|s| s.name.chars().count())
            .max()
            .unwrap_or(4)
            .clamp(4, 40);
        println!("{:<8}  {:<width$}  VORSCHLÄGE  PRÜFUNGEN", "ID", "FACH");
        for s in list {
            println!(
                "{:<8}  {:<width$}  {:>10}  {:>9}",
                Self::short_id(s.id),
                s.name,
                s.suggestion_count,
                s.exam_count
            );
        }
    }

    /// Die zentrale Vorschlagsliste; `subjects` liefert die Namen der Fächer.
    pub fn suggestion_list(&self, list: &[Suggestion], subjects: &[Subject]) {
        if self.json {
            self.print(list);
            return;
        }
        if list.is_empty() {
            println!(
                "Keine Vorschläge. Anlegen mit:  teacher-class suggestion add \"Rechenweg fehlt\""
            );
            return;
        }
        println!(
            "{:<8}  {:<11}  {:<12}  {:>5}  TEXT",
            "ID", "ART", "FACH", "VERW."
        );
        for s in list {
            let kind = match s.kind {
                SuggestKind::Note => "Begründung",
                SuggestKind::Remark => "Abschluss",
            };
            let subject = s
                .subject_id
                .and_then(|id| subjects.iter().find(|x| x.id == id))
                .map_or("–", |x| x.name.as_str());
            println!(
                "{:<8}  {:<11}  {:<12}  {:>5}  {}",
                Self::short_id(s.id),
                kind,
                subject,
                s.uses,
                s.text.replace('\n', " ")
            );
        }
    }

    /// Die Druckvorlagen und der Ordner, in dem sie liegen.
    pub fn templates(&self, list: &teacher_class_core::template::TemplateList) {
        use teacher_class_core::template::Kind;
        if self.json {
            self.print(list);
            return;
        }
        println!("{:<34} FÜR", "VORLAGE");
        for t in &list.templates {
            let what = match t.kind {
                Kind::Student => "je Schüler",
                Kind::Class => "je Klasse",
            };
            let note = if t.standard { " (eingebaut)" } else { "" };
            println!("{:<34} {what}{note}", t.file);
        }
        println!("Ordner: {}", list.dir);
    }

    /// Der Notenschlüssel einer Klasse.
    pub fn grade_key(&self, key: &GradeKey) {
        if self.json {
            self.print(key);
            return;
        }
        println!("{:<12} {:>6}", "NOTE", "ANZAHL");
        for c in &key.counts {
            println!("{:<12} {:>6}", c.grade, c.count);
        }
        match key.average {
            Some(avg) => println!("Schnitt {avg:.2} ({} bewertet)", key.graded),
            None => println!("Schnitt –"),
        }
    }

    pub fn config(&self, config: &Config) {
        if self.json {
            self.print(config);
            return;
        }
        println!("app_name  {}", config.app_name);
        println!("theme     {:?}  ({})", config.theme, config.theme.label());
        println!("accent    {}", config.accent);
        println!(
            "db_file   {}",
            config.db_file.as_deref().unwrap_or("(Standardort)")
        );
    }

    pub fn paths(&self, paths: &Paths) {
        if self.json {
            self.print(&serde_json::json!({
                "data_dir": paths.data_dir(),
                "config_dir": paths.config_dir(),
                "db_file": paths.db_file(),
                "config_file": paths.config_file(),
                "log_file": paths.log_file(),
            }));
            return;
        }
        println!("Daten          {}", paths.data_dir().display());
        println!("Konfiguration  {}", paths.config_dir().display());
        println!("Datenbank      {}", paths.db_file().display());
        println!("Protokoll      {}", paths.log_file().display());
    }

    /// Eine Rückmeldung nach einer Änderung.
    ///
    /// Im JSON-Betrieb wird das betroffene Objekt ausgegeben, nicht der Satz —
    /// ein Skript will den Datensatz, keinen deutschen Text.
    pub fn done(&self, message: impl std::fmt::Display, value: &impl serde::Serialize) {
        if self.json {
            self.print(value);
        } else {
            println!("{message}");
        }
    }

    fn print(&self, value: &(impl serde::Serialize + ?Sized)) {
        let text = serde_json::to_string_pretty(value).expect("Ausgabe serialisierbar");
        println!("{text}");
    }
}
