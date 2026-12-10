// ERZEUGT aus den Rust-Typen — nicht von Hand ändern.
// Neu schreiben mit:  just bindings
// Quelle: crates/desktop/tests/bindings.rs

export type ApiError = { code: ErrorCode, message: string, fields?: Array<FieldError>, matches?: Array<string>, };

/**
 * Wo die Dateien liegen — dieselben Pfade wie `teacher-class paths --json`.
 */
export type AppInfo = { version: string, data_dir: string, config_file: string, db_file: string, log_file: string, };

export type Class = { id: string, name: string, year: number, 
/**
 * Wie viele Schüler in der Klasse sind.
 */
student_count: number, 
/**
 * Archivierte Klassen blendet die Oberfläche aus; gelöscht sind sie nicht.
 */
archived: boolean, created_at: string, };

/**
 * Was von außen hereinkommt — ungeprüft.
 */
export type ClassInput = { name: string, year: number, };

export type Config = { 
/**
 * Fenstertitel und Name in der Oberfläche.
 */
app_name: string, 
/**
 * Hell, dunkel oder der Systemeinstellung folgen.
 */
theme: Theme, 
/**
 * Akzentfarbe als `#rrggbb`. Siehe docs/DESIGN.md.
 */
accent: string, 
/**
 * Ort der Datenbankdatei, absolut. Fehlt er, gilt der Standardort
 * (`Paths::db_file`). Geändert wird er nur über `App::use_database` und
 * Verwandte, nicht über `set_config` — sonst stünde hier ein Ort, an dem
 * die laufende Anwendung gar nicht arbeitet.
 */
db_file: string | null, };

/**
 * Maschinenlesbare Fehlerart.
 *
 * Dieselben Namen stehen im JSON der Kommandozeile (`error.code`) und in der
 * Fehlerhülle der Desktop-Schale. Ein Skript und die Oberfläche können sich
 * darauf verlassen — ein Name wird deshalb nie umbenannt, nur ergänzt.
 */
export type ErrorCode = "not_found" | "validation_failed" | "ambiguous_id" | "config_invalid" | "database_missing" | "internal_error";

export type Exam = { id: string, name: string, class_ids: Array<string>, groups: Array<Group>, 
/**
 * Aufsteigend nach „ab“: die schlechteste Note zuerst.
 */
grades: Array<Grade>, 
/**
 * Gesamtpunktzahl. Berechnet.
 */
max_points: number, 
/**
 * Ob zu jedem Prüfkriterium eine Begründung gepflegt wird.
 */
with_notes: boolean, 
/**
 * Notenschlüssel-Varianten; leer, wenn immer alle Punkte zählen.
 */
variants: Array<Variant>, 
/**
 * Das Fach ([`crate::subject`]); bestimmt die Vorschläge beim Bewerten.
 */
subject_id: string | null, 
/**
 * Archivierte Prüfungen blendet die Oberfläche aus; gelöscht sind sie nicht.
 */
archived: boolean, created_at: string, };

/**
 * Was von außen hereinkommt — ungeprüft.
 */
export type ExamInput = { name: string, class_ids: Array<string>, groups: Array<GroupInput>, grades: Array<GradeInput>, 
/**
 * Ob zu jedem Prüfkriterium eine Begründung gepflegt wird.
 */
with_notes: boolean, variants: Array<VariantInput>, 
/**
 * Das Fach; leer = ohne Fach.
 */
subject_id: string | null, };

/**
 * Eine Meldung, die zu genau einem Eingabefeld gehört.
 *
 * `field` ist englisch und entspricht dem Feldnamen im Modell (`title`,
 * `body`). `message` ist deutsch und für Menschen.
 */
export type FieldError = { field: string, message: string, };

export type Grade = { name: string, from_points: number, 
/**
 * Berechnet, siehe Moduldoku.
 */
to_points: number, };

export type GradeInput = { name: string, from_points: number, };

export type Group = { name: string, items: Array<Item>, 
/**
 * Summe der Punkte der Gruppe. Berechnet.
 */
max_points: number, };

export type GroupInput = { name: string, items: Array<ItemInput>, };

export type GroupResult = { 
/**
 * Je Punkt der Gruppe, in der Reihenfolge des Schemas.
 */
scores: Array<Score>, 
/**
 * Summe der eingetragenen Punkte. Berechnet.
 */
points: number, 
/**
 * Höchstpunktzahl der Gruppe für diesen Schüler, ohne entfallende Punkte.
 * Berechnet.
 */
max_points: number, };

export type Item = { name: string, 
/**
 * Optional, leer = keine.
 */
description: string, max_points: number, 
/**
 * Kann bei einzelnen Schülern entfallen (siehe Moduldoku).
 */
optional: boolean, };

export type ItemInput = { name: string, description: string, max_points: number, optional: boolean, };

/**
 * Die Stelle eines Punktes im Schema: Gruppe und Punkt, beide nullbasiert.
 */
export type ItemRef = { group: number, item: number, };

/**
 * Die berechneten Werte eines noch nicht gespeicherten Entwurfs.
 *
 * Anders als [`create`] lehnt die Vorschau nichts ab: Unlesbares oder
 * Ungültiges ergibt `None` an genau dieser Stelle, alles Übrige wird
 * trotzdem gerechnet. Geschrieben wird nichts.
 */
export type Preview = { 
/**
 * Je Gruppe (in der Reihenfolge der Eingabe): Summe der gültigen Punkte.
 */
group_max_points: Array<number>, 
/**
 * Summe aller gültigen Punkte.
 */
max_points: number, 
/**
 * Je Note (in der Reihenfolge der Eingabe): das „bis“, oder `None`, wenn
 * das „ab“ ungültig ist oder eine andere Note bei demselben „ab“ beginnt.
 */
grade_to_points: Array<number | null>, 
/**
 * Je Variante (in der Reihenfolge der Eingabe).
 */
variants: Array<VariantPreview>, };

/**
 * Der Eintrag zu einem Prüfkriterium.
 */
export type Score = { 
/**
 * `None`: noch nicht bewertet.
 */
points: number | null, 
/**
 * Begründung, leer = keine.
 */
note: string, 
/**
 * Entfällt bei diesem Schüler (Variante); die Punkte zählen dann nicht.
 */
omitted: boolean, };

/**
 * Ein Eintrag, ungeprüft. Ersetzt den bisherigen Eintrag zu diesem Punkt.
 */
export type ScoreInput = { student_id: string, 
/**
 * Stelle der Gruppe im Schema, nullbasiert.
 */
group: number, 
/**
 * Stelle des Punktes in der Gruppe, nullbasiert.
 */
item: number, 
/**
 * `None` löscht die Punkte.
 */
points: number | null, note: string, };

/**
 * Der Abschluss-Satz eines Schülers, ungeprüft. Leer löscht ihn.
 */
export type RemarkInput = { student_id: string, text: string, };

/**
 * Anfrage nach Textvorschlägen.
 */
export type SuggestInput = { kind: SuggestKind, 
/**
 * Das bisher Getippte; Vorschläge enthalten jedes Wort daraus.
 */
query: string, };

/**
 * Wofür ein Vorschlag gedacht ist.
 */
export type SuggestKind = "note" | "remark";

export type Subject = { id: string, name: string, 
/**
 * Wie viele Vorschläge diesem Fach gehören.
 */
suggestion_count: number, 
/**
 * Wie viele Prüfungen diesem Fach zugeordnet sind.
 */
exam_count: number, created_at: string, };

/**
 * Was von außen hereinkommt — ungeprüft.
 */
export type SubjectInput = { name: string, };

export type Suggestion = { id: string, kind: SuggestKind, text: string, 
/**
 * Das Fach; `None` = gilt für jede Prüfung.
 */
subject_id: string | null, 
/**
 * Wie oft der Text in Bewertungen steht, über alle Prüfungen.
 */
uses: number, created_at: string, };

/**
 * Was von außen hereinkommt — ungeprüft.
 */
export type SuggestionInput = { kind: SuggestKind, text: string, 
/**
 * Das Fach; leer = ohne Fach.
 */
subject_id: string | null, };

export type Student = { id: string, class_id: string, last_name: string, first_name: string, };

/**
 * Ein Schüler, ungeprüft.
 */
export type StudentInput = { last_name: string, first_name: string, };

/**
 * Die Bewertung eines Schülers.
 */
export type StudentResult = { student: Student, 
/**
 * Je Gruppe des Schemas.
 */
groups: Array<GroupResult>, 
/**
 * Gesamtpunkte. Berechnet.
 */
total: number, 
/**
 * Note aus der Bewertungsmatrix; `None`, solange nichts eingetragen ist.
 */
grade: string | null, 
/**
 * Abschluss-Satz, leer = keiner.
 */
remark: string, 
/**
 * Stelle der Variante in `Exam::variants`; `None`: alle Punkte zählen.
 */
variant: number | null, 
/**
 * Höchstpunktzahl für diesen Schüler, ohne entfallende Punkte. Berechnet.
 */
max_points: number, };

/**
 * Wie viele Schüler eine Note erreicht haben.
 */
export type GradeCount = { grade: string, count: number, };

/**
 * Der Notenschlüssel einer Klasse: wie oft jede Note vorkommt, und der
 * Durchschnitt. Berechnet von `core`, die Oberfläche rechnet nicht nach.
 */
export type GradeKey = { 
/**
 * Je Note der Bewertungsmatrix, in deren Reihenfolge (auch mit 0).
 */
counts: Array<GradeCount>, 
/**
 * Schüler mit einer Note, also mit mindestens einem eingetragenen Punkt.
 */
graded: number, 
/**
 * Durchschnitt der Noten auf zwei Nachkommastellen. `None`, wenn noch
 * niemand eine Note hat oder ein Notenname keine Zahl ist (z. B. „A“).
 */
average: number | null, };

/**
 * Der Notenschlüssel einer Klasse für den *ungespeicherten* Entwurf.
 */
export type ClassGradeKey = { class_id: string, key: GradeKey, };

/**
 * Eine Vorlage zur Auswahl im Druckdialog.
 */
export type TemplateInfo = { 
/**
 * Dateiname, z. B. `print_test_student_standard.md`.
 */
file: string, kind: TemplateKind, 
/**
 * Der Teil nach dem Präfix, ohne `.md`: `standard`, `schulkopf`.
 */
name: string, 
/**
 * Die eingebaute Vorlage der App.
 */
standard: boolean, };

/**
 * Wofür eine Vorlage gilt.
 */
export type TemplateKind = "student" | "class";

/**
 * Die Vorlagen und wo sie liegen.
 */
export type TemplateList = { 
/**
 * Der Ordner, in dem man eigene Vorlagen ablegt.
 */
dir: string, templates: Array<TemplateInfo>, };

export type Theme = "system" | "light" | "dark";

/**
 * Eine Notenschlüssel-Variante: welche optionalen Punkte entfallen, und die
 * Matrix dazu.
 */
export type Variant = { 
/**
 * Die entfallenden Punkte, aufsteigend. Nie leer.
 */
omitted: Array<ItemRef>, 
/**
 * Zum Anzeigen, z. B. „ohne Rechtschreibung“. Berechnet.
 */
label: string, 
/**
 * Gesamtpunktzahl ohne die entfallenden Punkte. Berechnet.
 */
max_points: number, 
/**
 * Aufsteigend nach „ab“, „bis“ berechnet wie in der Hauptmatrix.
 */
grades: Array<Grade>, };

/**
 * Welche Variante für einen Schüler gilt, ungeprüft.
 */
export type VariantChoice = { student_id: string, 
/**
 * Die entfallenden Punkte, wie in einer Variante der Prüfung. Leer: alle
 * Punkte zählen.
 */
omitted: Array<ItemRef>, };

/**
 * Eine Variante, ungeprüft. Die Stellen beziehen sich auf `groups` derselben
 * Eingabe.
 */
export type VariantInput = { omitted: Array<ItemRef>, grades: Array<GradeInput>, };

export type VariantPreview = { 
/**
 * „ohne Rechtschreibung“; leer, solange kein Punkt weggelassen ist.
 */
label: string, 
/**
 * Gesamtpunktzahl ohne die weggelassenen Punkte.
 */
max_points: number, 
/**
 * Wie [`Preview::grade_to_points`], gegen `max_points`.
 */
grade_to_points: Array<number | null>, };
