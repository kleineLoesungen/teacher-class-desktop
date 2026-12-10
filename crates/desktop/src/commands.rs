//! Die Befehle, die das Webview aufrufen kann.
//!
//! **Jeder Befehl ist dünn:** Argumente annehmen, eine Funktion in
//! `teacher_class_core` rufen, das Ergebnis zurückgeben. Prüfung und SQL stehen in
//! core — sonst gälten sie für die Kommandozeile nicht.
//! `crates/core/tests/layering.rs` sucht hier nach `execute(` und `Validator`.
//!
//! Drei Tauri-Eigenheiten, die hier zusammenkommen (ausführlich in CLAUDE.md):
//!
//! 1. **`async fn`, nicht `fn`.** Ein synchroner Befehl läuft auf dem
//!    Hauptfaden und friert das Fenster ein, solange er arbeitet.
//! 2. **Argumentnamen werden in JavaScript zu camelCase.** `note_id` hieße im
//!    Webview `noteId`. Hier sind deshalb alle Argumente einwortig.
//! 3. **Neuer Befehl = drei Stellen:** hier, `generate_handler!` in `lib.rs`,
//!    `ui/src/api.ts`. `tests/ipc_contract.rs` prüft, dass keine fehlt.

use serde::Serialize;
use tauri::State;
use teacher_class_core::class::{self, Class, ClassInput};
use teacher_class_core::exam::{self, Exam, ExamInput, Preview};
use teacher_class_core::grading::{
    self, ClassGradeKey, GradeKey, RemarkInput, ScoreInput, StudentResult, SuggestInput,
    VariantChoice,
};
use teacher_class_core::student::{self, Student, StudentInput};
use teacher_class_core::subject::{self, Subject, SubjectInput};
use teacher_class_core::suggestion::{self, Suggestion, SuggestionInput};
use teacher_class_core::template::TemplateList;
use teacher_class_core::{App, Config, Paths};
use teacher_class_core::{export, export_pdf};
use ts_rs::TS;
use uuid::Uuid;

use crate::error::{ApiError, ApiResult};
use crate::state::AppState;

// --- Klassen ---------------------------------------------------------------

#[tauri::command]
pub async fn class_list(state: State<'_, AppState>) -> ApiResult<Vec<Class>> {
    state.with(|app| class::list(app.conn()))
}

#[tauri::command]
pub async fn class_create(state: State<'_, AppState>, input: ClassInput) -> ApiResult<Class> {
    state.with(|app| class::create(app.conn(), input))
}

#[tauri::command]
pub async fn class_update(
    state: State<'_, AppState>,
    id: Uuid,
    input: ClassInput,
) -> ApiResult<Class> {
    state.with(|app| class::update(app.conn(), id, input))
}

/// Archiviert die Klasse `id` (`archived = true`) oder holt sie zurück.
#[tauri::command]
pub async fn class_archive(
    state: State<'_, AppState>,
    id: Uuid,
    archived: bool,
) -> ApiResult<Class> {
    state.with(|app| class::set_archived(app.conn(), id, archived))
}

/// Löscht die Klasse samt ihren Schülern.
#[tauri::command]
pub async fn class_delete(state: State<'_, AppState>, id: Uuid) -> ApiResult<()> {
    state.with(|app| class::delete(app.conn(), id))
}

// --- Fächer ----------------------------------------------------------------

#[tauri::command]
pub async fn subject_list(state: State<'_, AppState>) -> ApiResult<Vec<Subject>> {
    state.with(|app| subject::list(app.conn()))
}

#[tauri::command]
pub async fn subject_create(state: State<'_, AppState>, input: SubjectInput) -> ApiResult<Subject> {
    state.with(|app| subject::create(app.conn(), input))
}

#[tauri::command]
pub async fn subject_update(
    state: State<'_, AppState>,
    id: Uuid,
    input: SubjectInput,
) -> ApiResult<Subject> {
    state.with(|app| subject::update(app.conn(), id, input))
}

/// Prüfungen und Vorschläge des Fachs bleiben, ohne Fach.
#[tauri::command]
pub async fn subject_delete(state: State<'_, AppState>, id: Uuid) -> ApiResult<()> {
    state.with(|app| subject::delete(app.conn(), id))
}

// --- Vorschläge ------------------------------------------------------------

#[tauri::command]
pub async fn suggestion_list(state: State<'_, AppState>) -> ApiResult<Vec<Suggestion>> {
    state.with(|app| suggestion::list(app.conn()))
}

#[tauri::command]
pub async fn suggestion_create(
    state: State<'_, AppState>,
    input: SuggestionInput,
) -> ApiResult<Suggestion> {
    state.with(|app| suggestion::create(app.conn(), input))
}

#[tauri::command]
pub async fn suggestion_update(
    state: State<'_, AppState>,
    id: Uuid,
    input: SuggestionInput,
) -> ApiResult<Suggestion> {
    state.with(|app| suggestion::update(app.conn(), id, input))
}

#[tauri::command]
pub async fn suggestion_delete(state: State<'_, AppState>, id: Uuid) -> ApiResult<()> {
    state.with(|app| suggestion::delete(app.conn(), id))
}

// --- Schüler ---------------------------------------------------------------

/// Die Schüler der Klasse `id`.
#[tauri::command]
pub async fn student_list(state: State<'_, AppState>, id: Uuid) -> ApiResult<Vec<Student>> {
    state.with(|app| student::list(app.conn(), id))
}

/// Legt Schüler in der Klasse `id` an: eine Zeile `Nachname, Vorname` je
/// Schüler. Entweder alle oder keine; Fehler tragen `fields` für `students`.
#[tauri::command]
pub async fn student_add(
    state: State<'_, AppState>,
    id: Uuid,
    text: String,
) -> ApiResult<Vec<Student>> {
    state.with(|app| student::add_many(app.conn(), id, &text))
}

#[tauri::command]
pub async fn student_update(
    state: State<'_, AppState>,
    id: Uuid,
    input: StudentInput,
) -> ApiResult<Student> {
    state.with(|app| student::update(app.conn(), id, input))
}

#[tauri::command]
pub async fn student_delete(state: State<'_, AppState>, id: Uuid) -> ApiResult<()> {
    state.with(|app| student::delete(app.conn(), id))
}

// --- Prüfungen -------------------------------------------------------------

#[tauri::command]
pub async fn exam_list(state: State<'_, AppState>) -> ApiResult<Vec<Exam>> {
    state.with(|app| exam::list(app.conn()))
}

/// Schema und Matrix kommen als Ganzes; Fehler tragen `fields` für `name`,
/// `classes`, `groups` und `grades`.
#[tauri::command]
pub async fn exam_create(state: State<'_, AppState>, input: ExamInput) -> ApiResult<Exam> {
    state.with(|app| exam::create(app.conn(), input))
}

/// Ersetzt Name, Klassen, Schema und Matrix der Prüfung `id`.
#[tauri::command]
pub async fn exam_update(
    state: State<'_, AppState>,
    id: Uuid,
    input: ExamInput,
) -> ApiResult<Exam> {
    state.with(|app| exam::update(app.conn(), id, input))
}

/// Rechnet einen ungespeicherten Entwurf durch (Gruppensummen, Gesamtpunkte,
/// „bis“ der Noten). Prüft nichts und schreibt nichts.
#[tauri::command]
pub async fn exam_preview(input: ExamInput) -> ApiResult<Preview> {
    Ok(exam::preview(&input))
}

/// Archiviert die Prüfung `id` (`archived = true`) oder holt sie zurück.
#[tauri::command]
pub async fn exam_archive(state: State<'_, AppState>, id: Uuid, archived: bool) -> ApiResult<Exam> {
    state.with(|app| exam::set_archived(app.conn(), id, archived))
}

/// Kopie der Prüfung `id` ohne Bewertung, mit „ (Kopie)“ im Namen.
#[tauri::command]
pub async fn exam_duplicate(state: State<'_, AppState>, id: Uuid) -> ApiResult<Exam> {
    state.with(|app| exam::duplicate(app.conn(), id))
}

#[tauri::command]
pub async fn exam_delete(state: State<'_, AppState>, id: Uuid) -> ApiResult<()> {
    state.with(|app| exam::delete(app.conn(), id))
}

/// Schreibt die Prüfung `id` als `.xlsx` nach `path`. Den Pfad liefert der
/// Speichern-Dialog der Oberfläche.
#[tauri::command]
pub async fn exam_export(state: State<'_, AppState>, id: Uuid, path: String) -> ApiResult<()> {
    state.with(|app| export::write_xlsx(app.conn(), id, std::path::Path::new(&path)))
}

/// Schreibt die Klasse `class` der Prüfung `id` als PDF nach `path`, gesetzt aus
/// der Druckvorlage `template` (Dateiname, siehe `template_list`). Den Pfad
/// liefert der Speichern-Dialog der Oberfläche. Ein Fehler in der Vorlage kommt
/// als Eingabefehler am Feld `template` zurück; geschrieben wird dann nichts.
#[tauri::command]
pub async fn exam_export_pdf(
    state: State<'_, AppState>,
    id: Uuid,
    class: Uuid,
    template: String,
    path: String,
) -> ApiResult<()> {
    state.with(|app| {
        let dir = app.paths().templates_dir();
        export_pdf::write_pdf(
            app.conn(),
            &dir,
            id,
            class,
            &template,
            std::path::Path::new(&path),
        )
    })
}

/// Die Druckvorlagen im Ordner neben der Datenbank (legt Ordner und
/// Standardvorlagen bei Bedarf an) und der Ordner selbst.
#[tauri::command]
pub async fn template_list(state: State<'_, AppState>) -> ApiResult<TemplateList> {
    state.with(|app| export_pdf::templates(&app.paths().templates_dir()))
}

// --- Bewertung -------------------------------------------------------------

/// Die Bewertung aller Schüler der Klasse `class` in der Prüfung `id`:
/// Punkte, Begründungen, Summen und Note — berechnet von core.
#[tauri::command]
pub async fn exam_results(
    state: State<'_, AppState>,
    id: Uuid,
    class: Uuid,
) -> ApiResult<Vec<StudentResult>> {
    state.with(|app| grading::results(app.conn(), id, class))
}

/// Trägt Punkte und Begründung zu einem Prüfkriterium ein und liefert die neu
/// berechnete Bewertung des Schülers. Fehler tragen `fields` für `points`,
/// `note` und `item`.
#[tauri::command]
pub async fn exam_score(
    state: State<'_, AppState>,
    id: Uuid,
    input: ScoreInput,
) -> ApiResult<StudentResult> {
    state.with(|app| grading::set(app.conn(), id, input))
}

/// Setzt den Abschluss-Satz eines Schülers (leer löscht ihn) und liefert dessen
/// Bewertung. Fehler tragen `fields` für `remark`.
#[tauri::command]
pub async fn exam_remark(
    state: State<'_, AppState>,
    id: Uuid,
    input: RemarkInput,
) -> ApiResult<StudentResult> {
    state.with(|app| grading::set_remark(app.conn(), id, input))
}

/// Legt fest, welche Notenschlüssel-Variante für einen Schüler gilt (leer: alle
/// Punkte zählen), und liefert dessen Bewertung. Fehler tragen `fields` für
/// `variant`.
#[tauri::command]
pub async fn exam_variant(
    state: State<'_, AppState>,
    id: Uuid,
    input: VariantChoice,
) -> ApiResult<StudentResult> {
    state.with(|app| grading::set_variant(app.conn(), id, input))
}

/// Textvorschläge aus den Texten anderer Schüler derselben Prüfung und der
/// Prüfungen, aus denen sie kopiert wurde.
#[tauri::command]
pub async fn exam_suggest(
    state: State<'_, AppState>,
    id: Uuid,
    input: SuggestInput,
) -> ApiResult<Vec<String>> {
    state.with(|app| grading::suggest(app.conn(), id, input))
}

/// Der Notenschlüssel der Klasse `class` in der Prüfung `id`: Anzahl je Note
/// und Durchschnitt — berechnet von core.
#[tauri::command]
pub async fn exam_grade_key(
    state: State<'_, AppState>,
    id: Uuid,
    class: Uuid,
) -> ApiResult<GradeKey> {
    state.with(|app| grading::grade_key(app.conn(), id, class))
}

/// Der Notenschlüssel jeder Klasse der Prüfung `id`, wie er mit dem
/// ungespeicherten Entwurf `input` aussähe — Vorschau für die Bewertungsmatrix.
/// Schreibt nichts, prüft den Entwurf nicht.
#[tauri::command]
pub async fn exam_draft_keys(
    state: State<'_, AppState>,
    id: Uuid,
    input: ExamInput,
) -> ApiResult<Vec<ClassGradeKey>> {
    state.with(|app| grading::draft_keys(app.conn(), id, &input))
}

// --- Einstellungen ---------------------------------------------------------

#[tauri::command]
pub async fn config_get(state: State<'_, AppState>) -> ApiResult<Config> {
    state.with(|app| Ok(app.config().clone()))
}

/// Prüft und speichert. Bei ungültigen Werten bleibt der alte Stand stehen,
/// und der Fehler trägt `fields` — die Oberfläche zeigt ihn am Feld.
#[tauri::command]
pub async fn config_set(state: State<'_, AppState>, config: Config) -> ApiResult<Config> {
    state.with(|app| {
        app.set_config(config)?;
        Ok(app.config().clone())
    })
}

// --- Speicherort der Datenbank ---------------------------------------------
//
// Diese drei laufen auch, wenn die Anwendung gar nicht geöffnet ist, weil am
// gewählten Ort keine Datenbank liegt (`ErrorCode::DatabaseMissing`). Den Pfad
// liefert der Dialog der Oberfläche; die Regeln stehen in `App`.

/// Nimmt eine vorhandene Datenbankdatei als Speicherort. Fehler tragen
/// `fields` für `db_file`.
#[tauri::command]
pub async fn db_use(state: State<'_, AppState>, path: String) -> ApiResult<()> {
    state.switch(|base| App::use_database(base, std::path::Path::new(&path)))
}

/// Legt eine neue Datenbank an und nimmt sie als Speicherort. Eine vorhandene
/// Datei wird abgelehnt.
#[tauri::command]
pub async fn db_create(state: State<'_, AppState>, path: String) -> ApiResult<()> {
    state.switch(|base| App::create_database(base, std::path::Path::new(&path)))
}

/// Zurück zum Standardort.
#[tauri::command]
pub async fn db_reset(state: State<'_, AppState>) -> ApiResult<()> {
    state.switch(App::use_default_database)
}

/// Zeigt die Datenbankdatei im Dateimanager des Systems (Finder, Explorer, …),
/// mit der Datei ausgewählt. Der Pfad kommt aus core, nicht aus dem Webview:
/// Die Oberfläche kann so keinen beliebigen Ort öffnen lassen.
#[tauri::command]
pub async fn db_reveal(state: State<'_, AppState>) -> ApiResult<()> {
    let file = state.with(|app| Ok(app.paths().db_file()))?;
    tauri_plugin_opener::reveal_item_in_dir(&file)
        .map_err(|err| ApiError::internal(format!("{}: {err}", file.display())))
}

// --- Über die Anwendung ----------------------------------------------------

/// Wo die Dateien liegen — dieselben Pfade wie `teacher-class paths --json`.
#[derive(Debug, Clone, Serialize, TS)]
pub struct AppInfo {
    pub version: String,
    pub data_dir: String,
    pub config_file: String,
    pub db_file: String,
    pub log_file: String,
}

impl AppInfo {
    fn new(paths: &Paths) -> Self {
        let text = |p: &std::path::Path| p.display().to_string();
        Self {
            version: env!("CARGO_PKG_VERSION").to_string(),
            data_dir: text(paths.data_dir()),
            config_file: text(&paths.config_file()),
            db_file: text(&paths.db_file()),
            log_file: text(&paths.log_file()),
        }
    }
}

#[tauri::command]
pub async fn app_info(state: State<'_, AppState>) -> ApiResult<AppInfo> {
    state.with(|app| Ok(AppInfo::new(app.paths())))
}
