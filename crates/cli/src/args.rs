//! Die Befehlsstruktur.
//!
//! Hier steht **nur**, wie Argumente aussehen. Was passiert, steht in
//! `commands/`. Die Trennung hält diese Datei lesbar und erlaubt es, die
//! Hilfetexte zu überfliegen, ohne Logik zu lesen.
//!
//! Hilfetexte sind deutsch, Bezeichner und Optionsnamen englisch — wie überall
//! in der App.

use std::path::PathBuf;

use clap::{Parser, Subcommand};

#[derive(Debug, Parser)]
#[command(
    name = "teacher-class",
    version,
    about = "Klassen, Schüler und Prüfungen für Lehrkräfte",
    long_about = "Verwaltet Klassen und Schüler. Dieselbe Fachlogik bedient die \
                  Oberfläche `teacher-class-desktop`.",
    propagate_version = true
)]
pub struct Cli {
    /// Ausgabe als JSON statt für Menschen.
    ///
    /// Gilt auch für Fehler: dann steht auf stderr ein JSON-Objekt mit
    /// `error.code`, `error.message` und gegebenenfalls `error.fields`.
    #[arg(long, global = true)]
    pub json: bool,

    /// Mehr Protokoll auf stderr. Zweimal für noch mehr.
    #[arg(short, long, global = true, action = clap::ArgAction::Count)]
    pub verbose: u8,

    /// Datenverzeichnis überschreiben (sonst der Ort der Plattform).
    #[arg(
        long,
        global = true,
        value_name = "VERZEICHNIS",
        env = "TEACHER_CLASS_DATA_DIR"
    )]
    pub data_dir: Option<PathBuf>,

    /// Konfigurationsverzeichnis überschreiben.
    #[arg(
        long,
        global = true,
        value_name = "VERZEICHNIS",
        env = "TEACHER_CLASS_CONFIG_DIR"
    )]
    pub config_dir: Option<PathBuf>,

    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Klassen verwalten.
    #[command(subcommand)]
    Class(ClassCommand),

    /// Schüler einer Klasse verwalten.
    #[command(subcommand)]
    Student(StudentCommand),

    /// Prüfungen verwalten und als Excel exportieren.
    #[command(subcommand)]
    Exam(ExamCommand),

    /// Fächer verwalten (für Prüfungen und Textvorschläge).
    #[command(subcommand)]
    Subject(SubjectCommand),

    /// Textvorschläge für die Bewertung verwalten.
    #[command(subcommand)]
    Suggestion(SuggestionCommand),

    /// Einstellungen anzeigen und ändern.
    #[command(subcommand)]
    Config(ConfigCommand),

    /// Speicherort der Datenbank wählen.
    #[command(subcommand)]
    Db(DbCommand),

    /// Zeigt, wo die Anwendung ihre Dateien ablegt.
    Paths,

    /// Vervollständigung für die Shell ausgeben.
    ///
    /// Beispiel: `teacher-class completions zsh > ~/.zfunc/_teacher-class`
    Completions {
        #[arg(value_enum)]
        shell: Shell,
    },

    /// Handbuchseiten nach VERZEICHNIS schreiben.
    Man {
        #[arg(long, value_name = "VERZEICHNIS", default_value = "dist/man")]
        out: PathBuf,
    },
}

#[derive(Debug, Subcommand)]
pub enum ClassCommand {
    /// Neue Klasse anlegen, z. B. `class add 7a 2025`.
    Add {
        /// Name: nur Buchstaben und Zahlen.
        name: String,

        /// Vierstelliges Jahr.
        year: i32,
    },

    /// Alle Klassen auflisten.
    #[command(alias = "ls")]
    List,

    /// Name oder Jahr einer Klasse ändern.
    Edit {
        /// Kennung oder ein eindeutiges Ende davon.
        id: String,

        #[arg(long)]
        name: Option<String>,

        #[arg(long)]
        year: Option<i32>,
    },

    /// Eine Klasse archivieren (ausblenden, nicht löschen).
    Archive {
        /// Kennung oder ein eindeutiges Ende davon.
        id: String,
    },

    /// Eine archivierte Klasse zurückholen.
    Unarchive {
        /// Kennung oder ein eindeutiges Ende davon.
        id: String,
    },

    /// Eine Klasse samt ihren Schülern löschen.
    #[command(alias = "delete")]
    Rm {
        /// Kennung oder ein eindeutiges Ende davon.
        id: String,

        /// Nicht nachfragen.
        #[arg(short = 'y', long)]
        yes: bool,
    },
}

#[derive(Debug, Subcommand)]
pub enum StudentCommand {
    /// Schüler anlegen: eine Zeile `Nachname, Vorname` je Schüler.
    Add {
        /// Kennung der Klasse oder ein eindeutiges Ende davon.
        class: String,

        /// Die Namen, getrennt durch Zeilenumbrüche. `-` liest von stdin.
        text: String,
    },

    /// Die Schüler einer Klasse auflisten.
    #[command(alias = "ls")]
    List {
        /// Kennung der Klasse oder ein eindeutiges Ende davon.
        class: String,
    },

    /// Einen Schüler löschen.
    #[command(alias = "delete")]
    Rm {
        /// Kennung oder ein eindeutiges Ende davon.
        id: String,

        /// Nicht nachfragen.
        #[arg(short = 'y', long)]
        yes: bool,
    },
}

#[derive(Debug, Subcommand)]
pub enum ExamCommand {
    /// Neue Prüfung anlegen.
    ///
    /// Beispiel:
    ///   exam add "Klassenarbeit 1" --class a1b2c3d4 \
    ///     --group "Aufgabe 1: a=4; b=2.5" --group "Aufgabe 2: a=13.5" \
    ///     --grade 6=0 --grade 3=10 --grade 1=17
    ///
    /// Punkte sind ganz oder halb. Bei den Noten wird nur „ab“ angegeben;
    /// „bis“ berechnet sich. Die niedrigste Note beginnt bei 0.
    ///
    /// Zu jedem Punkt kann eine Beschreibung folgen, abgetrennt mit `|`:
    ///   --group "Aufgabe 1: a=4|Rechenweg angeben; b=2.5"
    ///
    /// Ein `*` hinter der Punktzahl macht den Punkt optional (er kann bei
    /// einzelnen Schülern entfallen). Für jede Kombination entfallender Punkte,
    /// die vorkommen soll, eine eigene Matrix mit `--variant` (Punkte als
    /// Gruppe.Punkt ab 1, dann die Noten):
    ///   --group "Sprache: Rechtschreibung=2*; Ausdruck=2*" \
    ///     --variant "2.1: 6=0 3=9 1=15"
    Add {
        /// Name der Prüfung.
        name: String,

        /// Kennung einer Klasse oder ein eindeutiges Ende davon. Mehrfach
        /// möglich.
        #[arg(long, required = true, value_name = "KLASSE")]
        class: Vec<String>,

        /// Eine Gruppe: `Name: Punkt=Höchstpunkte|Beschreibung; Punkt=Höchstpunkte`.
        #[arg(
            long,
            required = true,
            value_name = "GRUPPE",
            value_parser = crate::commands::exam::parse_group
        )]
        group: Vec<teacher_class_core::exam::GroupInput>,

        /// Eine Note: `Note=ab-Punkte`.
        #[arg(
            long,
            required = true,
            value_name = "NOTE=AB",
            value_parser = crate::commands::exam::parse_grade
        )]
        grade: Vec<teacher_class_core::exam::GradeInput>,

        /// Zu jedem Punkt eine Begründung pflegen. Sie erscheint im
        /// PDF-Ausdruck (`exam export-pdf`), nicht im Excel-Export.
        #[arg(long)]
        notes: bool,

        /// Eine Notenschlüssel-Variante: `Gruppe.Punkt,…: Note=ab Note=ab`.
        /// Mehrfach möglich.
        #[arg(
            long,
            value_name = "VARIANTE",
            value_parser = crate::commands::exam::parse_variant
        )]
        variant: Vec<teacher_class_core::exam::VariantInput>,

        /// Fach: Name oder Kennung. Beim Bewerten erscheinen dessen Vorschläge.
        #[arg(long, value_name = "FACH")]
        subject: Option<String>,
    },

    /// Das Fach einer Prüfung setzen; ohne Fach wird es entfernt.
    ///
    /// Beispiel:  exam subject 3f9a2b1c Mathe
    Subject {
        /// Kennung der Prüfung oder ein eindeutiges Ende davon.
        id: String,

        /// Name oder Kennung des Fachs. Ohne Angabe: kein Fach.
        subject: Option<String>,
    },

    /// Eine Prüfung kopieren: Schema, Matrizen, Varianten und Klassen, ohne
    /// Bewertung. Die Texte der Vorlage erscheinen in `exam suggest` der Kopie.
    #[command(alias = "copy")]
    Duplicate {
        /// Kennung oder ein eindeutiges Ende davon.
        id: String,
    },

    /// Festlegen, welche Notenschlüssel-Variante für einen Schüler gilt.
    ///
    /// Die entfallenden Punkte als Gruppe.Punkt (ab 1), wie in `exam show`;
    /// die Kombination muss eine Variante der Prüfung sein. Ohne Angabe zählen
    /// wieder alle Punkte.
    ///
    /// Beispiel:  exam variant 3f9a2b1c 7d41e0aa 2.1
    Variant {
        /// Kennung der Prüfung oder ein eindeutiges Ende davon.
        id: String,

        /// Kennung des Schülers oder ein eindeutiges Ende davon.
        student: String,

        /// Entfallende Punkte, z. B. `2.1`.
        #[arg(value_parser = crate::commands::exam::parse_item_ref)]
        omitted: Vec<teacher_class_core::exam::ItemRef>,
    },

    /// Punkte und Begründung eines Schülers zu einem Prüfkriterium eintragen.
    ///
    /// Gruppe und Punkt zählen ab 1, wie in `exam show`. Ohne `--points` werden
    /// die Punkte gelöscht; ohne `--note` die Begründung.
    ///
    /// Beispiel:  exam score 3f9a2b1c 7d41e0aa 1 2 --points 2.5 --note "Rechenweg fehlt"
    Score {
        /// Kennung der Prüfung oder ein eindeutiges Ende davon.
        id: String,

        /// Kennung des Schülers oder ein eindeutiges Ende davon.
        student: String,

        /// Nummer der Gruppe (ab 1).
        group: u32,

        /// Nummer des Punktes in der Gruppe (ab 1).
        item: u32,

        /// Erreichte Punkte, ganz oder halb.
        #[arg(long, value_parser = crate::commands::exam::parse_points)]
        points: Option<f64>,

        /// Begründung. Nur für Prüfungen mit `--notes`.
        #[arg(long, default_value = "")]
        note: String,
    },

    /// Den Abschluss-Satz eines Schülers setzen, z. B. „Tolle Leistung! Weiter so“.
    ///
    /// Ohne Text wird er gelöscht. Gilt für jede Prüfung, auch ohne `--notes`.
    ///
    /// Beispiel:  exam remark 3f9a2b1c 7d41e0aa "Tolle Leistung! Weiter so"
    Remark {
        /// Kennung der Prüfung oder ein eindeutiges Ende davon.
        id: String,

        /// Kennung des Schülers oder ein eindeutiges Ende davon.
        student: String,

        /// Der Satz. Leer = löschen.
        #[arg(default_value = "")]
        text: String,
    },

    /// Textvorschläge für die Begründungen (oder Abschluss-Sätze) der Prüfung.
    ///
    /// Aus der zentralen Liste (`suggestion list`): die des Fachs der Prüfung
    /// und die ohne Fach, die alle gegebenen Wörter enthalten, die in
    /// Bewertungen häufigsten zuerst.
    ///
    /// Beispiel:  exam suggest 3f9a2b1c rechenweg
    Suggest {
        /// Kennung der Prüfung oder ein eindeutiges Ende davon.
        id: String,

        /// Wörter, die im Text vorkommen sollen. Ohne Angabe: die häufigsten.
        #[arg(default_value = "")]
        query: String,

        /// Abschluss-Sätze statt Begründungen durchsuchen.
        #[arg(long)]
        remark: bool,
    },

    /// Den Notenschlüssel einer Klasse zeigen: Anzahl je Note und Durchschnitt.
    Key {
        /// Kennung der Prüfung oder ein eindeutiges Ende davon.
        id: String,

        /// Kennung der Klasse oder ein eindeutiges Ende davon.
        #[arg(long, value_name = "KLASSE")]
        class: String,
    },

    /// Die Bewertung der Schüler einer Klasse zeigen.
    Results {
        /// Kennung der Prüfung oder ein eindeutiges Ende davon.
        id: String,

        /// Kennung der Klasse oder ein eindeutiges Ende davon.
        #[arg(long, value_name = "KLASSE")]
        class: String,
    },

    /// Alle Prüfungen auflisten.
    #[command(alias = "ls")]
    List,

    /// Schema und Bewertungsmatrix einer Prüfung anzeigen.
    Show {
        /// Kennung oder ein eindeutiges Ende davon.
        id: String,
    },

    /// Eine Prüfung archivieren (ausblenden, nicht löschen).
    Archive {
        /// Kennung oder ein eindeutiges Ende davon.
        id: String,
    },

    /// Eine archivierte Prüfung zurückholen.
    Unarchive {
        /// Kennung oder ein eindeutiges Ende davon.
        id: String,
    },

    /// Eine Prüfung löschen.
    #[command(alias = "delete")]
    Rm {
        /// Kennung oder ein eindeutiges Ende davon.
        id: String,

        /// Nicht nachfragen.
        #[arg(short = 'y', long)]
        yes: bool,
    },

    /// Eine Prüfung als Excel-Datei (.xlsx) exportieren.
    Export {
        /// Kennung oder ein eindeutiges Ende davon.
        id: String,

        /// Zieldatei, muss auf .xlsx enden.
        #[arg(long, value_name = "DATEI")]
        out: PathBuf,
    },

    /// Eine Klasse einer Prüfung als PDF ausdrucken, aus einer Druckvorlage.
    ///
    /// Ohne --template eine Seite je Schüler (Standardvorlage). Eine Vorlage
    /// ist eine Markdown-Datei im Ordner `Templates` neben der Datenbank;
    /// `exam templates` listet sie.
    ///
    /// Beispiel:  exam export-pdf 3f9a2b1c 7d41e0aa --out 7a.pdf
    ExportPdf {
        /// Kennung der Prüfung oder ein eindeutiges Ende davon.
        id: String,

        /// Kennung der Klasse oder ein eindeutiges Ende davon.
        class: String,

        /// Zieldatei, muss auf .pdf enden.
        #[arg(long, value_name = "DATEI")]
        out: PathBuf,

        /// Dateiname der Vorlage, z. B. print_test_class_standard.md.
        #[arg(
            long,
            value_name = "VORLAGE",
            default_value = "print_test_student_standard.md"
        )]
        template: String,
    },

    /// Die Druckvorlagen auflisten und den Vorlagenordner nennen.
    ///
    /// `print_test_student_*.md` wird je Schüler ausgefüllt,
    /// `print_test_class_*.md` einmal je Klasse. Welche Platzhalter es gibt,
    /// steht in `placeholder.md` im selben Ordner.
    Templates,
}

#[derive(Debug, Subcommand)]
pub enum SubjectCommand {
    /// Alle Fächer auflisten.
    #[command(alias = "ls")]
    List,

    /// Neues Fach anlegen, z. B. `subject add Mathe`.
    Add {
        /// Name des Fachs.
        name: String,
    },

    /// Ein Fach umbenennen.
    Rename {
        /// Name oder Kennung des Fachs.
        subject: String,

        /// Der neue Name.
        name: String,
    },

    /// Ein Fach löschen. Seine Prüfungen und Vorschläge bleiben, ohne Fach.
    #[command(alias = "delete")]
    Rm {
        /// Name oder Kennung des Fachs.
        subject: String,

        /// Nicht nachfragen.
        #[arg(short = 'y', long)]
        yes: bool,
    },
}

#[derive(Debug, Subcommand)]
pub enum SuggestionCommand {
    /// Die Vorschläge auflisten.
    #[command(alias = "ls")]
    List {
        /// Nur die dieses Fachs (Name oder Kennung).
        #[arg(long, value_name = "FACH", conflicts_with = "general")]
        subject: Option<String>,

        /// Nur die ohne Fach.
        #[arg(long)]
        general: bool,

        /// Nur Abschluss-Sätze; ohne Angabe beide Arten.
        #[arg(long, conflicts_with = "note")]
        remark: bool,

        /// Nur Begründungen.
        #[arg(long)]
        note: bool,
    },

    /// Einen Vorschlag anlegen.
    ///
    /// Beispiel:  suggestion add "Rechenweg fehlt" --subject Mathe
    Add {
        /// Der Text.
        text: String,

        /// Fach (Name oder Kennung). Ohne Angabe gilt er für jede Prüfung.
        #[arg(long, value_name = "FACH")]
        subject: Option<String>,

        /// Ein Abschluss-Satz statt einer Begründung.
        #[arg(long)]
        remark: bool,
    },

    /// Text oder Fach eines Vorschlags ändern.
    Edit {
        /// Kennung oder ein eindeutiges Ende davon.
        id: String,

        /// Der neue Text.
        #[arg(long)]
        text: Option<String>,

        /// Das neue Fach (Name oder Kennung).
        #[arg(long, value_name = "FACH", conflicts_with = "general")]
        subject: Option<String>,

        /// Das Fach entfernen: gilt dann für jede Prüfung.
        #[arg(long)]
        general: bool,
    },

    /// Einen Vorschlag löschen. Texte in Bewertungen bleiben.
    #[command(alias = "delete")]
    Rm {
        /// Kennung oder ein eindeutiges Ende davon.
        id: String,
    },
}

#[derive(Debug, Subcommand)]
pub enum DbCommand {
    /// Eine vorhandene Datenbankdatei als Speicherort nehmen.
    ///
    /// Gilt auch für die Oberfläche, denn der Ort steht in der
    /// Einstellungsdatei. Beispiel: `db use /media/stick/klassen.sqlite3`
    Use {
        /// Die Datenbankdatei.
        file: PathBuf,
    },

    /// Eine neue, leere Datenbank anlegen und als Speicherort nehmen.
    ///
    /// Eine vorhandene Datei wird nie überschrieben.
    Create {
        /// Wo die Datei entstehen soll.
        file: PathBuf,
    },

    /// Zurück zum Standardort der Plattform.
    Reset,
}

#[derive(Debug, Subcommand)]
pub enum ConfigCommand {
    /// Aktuelle Einstellungen anzeigen.
    Show,

    /// Eine Einstellung setzen.
    ///
    /// Schlüssel: `app_name`, `theme` (system|light|dark), `accent` (#rrggbb).
    /// Den Speicherort der Datenbank ändert `db`.
    Set { key: String, value: String },

    /// Einstellungen auf die Voreinstellung zurücksetzen.
    Reset,
}

pub use clap_complete::Shell;
