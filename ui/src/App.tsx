// Die einzige Komponente, die api.ts benutzt.
//
// Hier liegt der Zustand der Oberfläche, und hier wird aus einem Wunsch einer
// Komponente ein Befehl an Rust:
//
//   Komponente  ──onSave()──▶  App.tsx  ──api.classes.update()──▶  Rust
//
// Fachliche Regeln stehen hier nicht. Ob ein Klassenname gültig ist oder eine
// Schülerzeile das Format `Nachname, Vorname` hat, entscheidet crates/core —
// hier wird nur angezeigt, was von dort zurückkommt.

import { useCallback, useEffect, useState } from "react";
import { ApiError, api } from "./api";
import type {
  AppInfo,
  Class,
  ClassGradeKey,
  ClassInput,
  Config,
  Exam,
  GradeKey,
  Preview,
  RemarkInput,
  ScoreInput,
  Student,
  StudentResult,
  Subject,
  SuggestInput,
  Suggestion,
  SuggestionInput,
  TemplateList,
  VariantChoice,
} from "./bindings";
import { ClassEditor } from "./components/ClassEditor";
import { ClassList } from "./components/ClassList";
import { ConfirmDialog } from "./components/ConfirmDialog";
import { DatabaseMissing } from "./components/DatabaseMissing";
import { EmptyState } from "./components/EmptyState";
import { ExamEditor } from "./components/ExamEditor";
import { ExamList } from "./components/ExamList";
import { GradingView } from "./components/GradingView";
import { SettingsDialog } from "./components/SettingsDialog";
import { type SubjectFilter, SubjectList } from "./components/SubjectList";
import { SuggestionsView, type SuggestionTarget } from "./components/SuggestionsView";
import { draftFromExam, type ExamDraft, emptyExamDraft, sameDraft, toExamInput } from "./lib/exam";
import { classLabel } from "./lib/format";
import { loadSidebarOpen, saveSidebarOpen } from "./lib/sidebar";
import { applyTheme } from "./lib/theme";

type Selection = { kind: "none" } | { kind: "new" } | { kind: "class"; id: string };
type ExamSelection = { kind: "none" } | { kind: "new" } | { kind: "exam"; id: string };

type View = "classes" | "exams" | "suggestions";

/** Die eingebaute Vorlage je Schüler: Vorgabe, auch wenn die Liste fehlt. */
const STANDARD_TEMPLATE = "print_test_student_standard.md";

type Dialog =
  | "settings"
  | "delete-class"
  | "delete-exam"
  | "delete-subject"
  | { student: Student }
  | null;

/** Eine neue Klasse beginnt im laufenden Jahr; das Jahr ist nur ein Vorschlag. */
function emptyDraft(): ClassInput {
  return { name: "", year: new Date().getFullYear() };
}

export function App() {
  const [classes, setClasses] = useState<Class[]>([]);
  const [selection, setSelection] = useState<Selection>({ kind: "none" });
  const [draft, setDraft] = useState<ClassInput>(emptyDraft);
  const [saved, setSaved] = useState<ClassInput>(emptyDraft);
  const [students, setStudents] = useState<Student[]>([]);
  const [studentText, setStudentText] = useState("");
  const [saving, setSaving] = useState(false);

  const [view, setView] = useState<View>("classes");
  const [exams, setExams] = useState<Exam[]>([]);
  const [examSelection, setExamSelection] = useState<ExamSelection>({ kind: "none" });
  const [examDraft, setExamDraft] = useState<ExamDraft>(emptyExamDraft);
  const [examSaved, setExamSaved] = useState<ExamDraft>(emptyExamDraft);
  // Die von Rust berechneten Werte des *Entwurfs* (Summen, „bis“), nicht des
  // gespeicherten Stands. Wird beim Tippen nachgezogen.
  const [examPreview, setExamPreview] = useState<Preview | null>(null);
  // Notenverteilung je Klasse für den Entwurf der Bewertungsmatrix.
  const [draftKeys, setDraftKeys] = useState<ClassGradeKey[]>([]);
  const [notice, setNotice] = useState<string | null>(null);
  // Bewertung: ist sie offen, ersetzt sie den Prüfungseditor.
  const [grading, setGrading] = useState<{ classId: string; studentId: string | null } | null>(
    null,
  );
  const [results, setResults] = useState<StudentResult[]>([]);
  // Notenschlüssel der Klasse in der Bewertung, von Rust berechnet.
  const [gradeKey, setGradeKey] = useState<GradeKey | null>(null);
  // Druckvorlagen neben der Datenbank; gewählt wird in der Bewertung.
  const [templates, setTemplates] = useState<TemplateList>({ dir: "", templates: [] });
  const [template, setTemplate] = useState(STANDARD_TEMPLATE);

  // Bereich „Vorschläge“: Fächer und die zentrale Vorschlagsliste.
  const [subjects, setSubjects] = useState<Subject[]>([]);
  const [suggestions, setSuggestions] = useState<Suggestion[]>([]);
  const [subjectFilter, setSubjectFilter] = useState<SubjectFilter>({ kind: "all" });
  const [subjectName, setSubjectName] = useState("");
  const [subjectSaved, setSubjectSaved] = useState("");
  // Zu welchem Feld im Bereich „Vorschläge“ ein Eingabefehler gehört.
  const [suggestionTarget, setSuggestionTarget] = useState<SuggestionTarget | null>(null);

  const [sidebarOpen, setSidebarOpen] = useState(loadSidebarOpen);

  const [config, setConfig] = useState<Config | null>(null);
  const [info, setInfo] = useState<AppInfo | null>(null);
  const [dialog, setDialog] = useState<Dialog>(null);
  // Gesetzt, wenn am gewählten Ort keine Datenbank liegt: die Meldung aus Rust.
  const [missingDb, setMissingDb] = useState<string | null>(null);

  // Zwei Sorten Fehler, wie überall in der App: mit Feldern an die Felder,
  // ohne Felder als Meldung oben.
  const [fieldError, setFieldError] = useState<ApiError | null>(null);
  const [banner, setBanner] = useState<string | null>(null);

  const dirty = draft.name !== saved.name || draft.year !== saved.year;
  const examDirty = !sameDraft(examDraft, examSaved);

  // Vorschau der berechneten Werte: kurz nach der letzten Eingabe bei Rust
  // nachfragen. Nichts wird gespeichert, Fehler bleiben still — die Meldungen
  // kommen beim Speichern.
  useEffect(() => {
    if (examSelection.kind === "none") {
      setExamPreview(null);
      return;
    }
    let current = true;
    const timer = window.setTimeout(() => {
      api.exams.preview(toExamInput(examDraft)).then(
        (result) => {
          if (current) setExamPreview(result ?? null);
        },
        () => {
          if (current) setExamPreview(null);
        },
      );
    }, 150);
    return () => {
      current = false;
      window.clearTimeout(timer);
    };
  }, [examDraft, examSelection.kind]);

  // Notenverteilung je Klasse mit dem Entwurf der Matrix, ebenfalls von Rust
  // gerechnet. Nur für eine gespeicherte Prüfung (nur die hat Punkte); kommt
  // die Bewertung wieder zu, wird neu gefragt, weil sich Punkte geändert haben.
  const examId = examSelection.kind === "exam" ? examSelection.id : null;
  const gradingClosed = grading === null;
  // biome-ignore lint/correctness/useExhaustiveDependencies: gradingClosed stößt nur die Abfrage neu an
  useEffect(() => {
    if (examId === null) {
      setDraftKeys([]);
      return;
    }
    let current = true;
    const timer = window.setTimeout(() => {
      api.exams.draftKeys(examId, toExamInput(examDraft)).then(
        (result) => {
          if (current) setDraftKeys(result ?? []);
        },
        () => {
          if (current) setDraftKeys([]);
        },
      );
    }, 150);
    return () => {
      current = false;
      window.clearTimeout(timer);
    };
  }, [examDraft, examId, gradingClosed]);

  /** Ein fehlgeschlagener Befehl: ans Feld oder nach oben. */
  const fail = useCallback((raw: unknown) => {
    const err = ApiError.from(raw);
    if (err.isValidation) {
      setFieldError(err);
    } else {
      setBanner(err.message);
    }
  }, []);

  const reload = useCallback(async () => {
    try {
      setClasses(await api.classes.list());
    } catch (raw) {
      fail(raw);
    }
  }, [fail]);

  const reloadSuggestions = useCallback(async () => {
    try {
      const [subjectList, suggestionList] = await Promise.all([
        api.subjects.list(),
        api.suggestions.list(),
      ]);
      setSubjects(subjectList);
      setSuggestions(suggestionList);
    } catch (raw) {
      fail(raw);
    }
  }, [fail]);

  const reloadExams = useCallback(async () => {
    try {
      setExams(await api.exams.list());
    } catch (raw) {
      fail(raw);
    }
  }, [fail]);

  // --- Start ---------------------------------------------------------------
  const start = useCallback(async () => {
    try {
      const [loaded, appInfo] = await Promise.all([api.config.get(), api.appInfo()]);
      setConfig(loaded);
      setInfo(appInfo);
      setMissingDb(null);
    } catch (raw) {
      const err = ApiError.from(raw);
      if (err.code === "database_missing") {
        // Kein Fehlerbalken: die Arbeitsfläche weicht der Auswahl eines Ortes.
        setMissingDb(err.message);
        return;
      }
      fail(err);
    }
    await Promise.all([reload(), reloadExams(), reloadSuggestions()]);
  }, [fail, reload, reloadExams, reloadSuggestions]);

  // biome-ignore lint/correctness/useExhaustiveDependencies: nur einmal beim Start
  useEffect(() => {
    void start();
  }, []);

  useEffect(() => saveSidebarOpen(sidebarOpen), [sidebarOpen]);

  useEffect(() => {
    if (!config) return;
    applyTheme(config);
    document.title = config.app_name;
    api.setWindowTitle(config.app_name).catch(() => {
      // Ohne Fenster (Tests, Browser) gibt es keinen Titel zu setzen.
    });
  }, [config]);

  // --- Klassen -------------------------------------------------------------

  function open(next: Selection, input: ClassInput, nextStudents: Student[] = []) {
    setSelection(next);
    setDraft(input);
    setSaved(input);
    setStudents(nextStudents);
    setStudentText("");
    setFieldError(null);
  }

  async function save(): Promise<boolean> {
    setSaving(true);
    try {
      const input = { name: draft.name, year: draft.year };
      const cls =
        selection.kind === "class"
          ? await api.classes.update(selection.id, input)
          : await api.classes.create(input);
      // Rust hat aufgeräumt (Leerzeichen am Rand) — das Ergebnis übernehmen.
      const list =
        selection.kind === "class" && selection.id === cls.id
          ? students
          : await api.students.list(cls.id);
      open({ kind: "class", id: cls.id }, { name: cls.name, year: cls.year }, list);
      await reload();
      return true;
    } catch (raw) {
      fail(raw);
      return false;
    } finally {
      setSaving(false);
    }
  }

  /** Wechseln speichert. Scheitert das Speichern, bleibt die Klasse offen. */
  async function leaveCurrent(): Promise<boolean> {
    if (selection.kind === "none" || !dirty) return true;
    return save();
  }

  async function select(id: string) {
    if (selection.kind === "class" && selection.id === id) return;
    if (!(await leaveCurrent())) return;
    const cls = classes.find((c) => c.id === id);
    if (!cls) return;
    try {
      open({ kind: "class", id }, { name: cls.name, year: cls.year }, await api.students.list(id));
    } catch (raw) {
      fail(raw);
    }
  }

  async function createNew() {
    if (!(await leaveCurrent())) return;
    open({ kind: "new" }, emptyDraft());
  }

  async function archiveClass(archived: boolean) {
    if (selection.kind !== "class") return;
    try {
      await api.classes.archive(selection.id, archived);
      await reload();
    } catch (raw) {
      fail(raw);
    }
  }

  async function removeClass() {
    setDialog(null);
    if (selection.kind !== "class") return;
    try {
      await api.classes.remove(selection.id);
      open({ kind: "none" }, emptyDraft());
      // Prüfungen verlieren die gelöschte Klasse.
      await Promise.all([reload(), reloadExams()]);
    } catch (raw) {
      fail(raw);
    }
  }

  // --- Schüler -------------------------------------------------------------

  async function addStudents() {
    if (selection.kind !== "class") return;
    try {
      await api.students.add(selection.id, studentText);
      setStudents(await api.students.list(selection.id));
      setStudentText("");
      setFieldError(null);
      await reload();
    } catch (raw) {
      fail(raw);
    }
  }

  async function removeStudent(student: Student) {
    setDialog(null);
    if (selection.kind !== "class") return;
    try {
      await api.students.remove(student.id);
      setStudents(await api.students.list(selection.id));
      await reload();
    } catch (raw) {
      fail(raw);
    }
  }

  // --- Prüfungen -----------------------------------------------------------

  function openExam(next: ExamSelection, input: ExamDraft) {
    setExamSelection(next);
    setExamDraft(input);
    setExamSaved(input);
    setFieldError(null);
    setNotice(null);
    setGrading(null);
  }

  /** Die gespeicherte Prüfung, oder `null`, wenn Rust sie abgelehnt hat. */
  async function saveExam(): Promise<Exam | null> {
    setSaving(true);
    try {
      const input = toExamInput(examDraft);
      const exam =
        examSelection.kind === "exam"
          ? await api.exams.update(examSelection.id, input)
          : await api.exams.create(input);
      openExam({ kind: "exam", id: exam.id }, draftFromExam(exam));
      await reloadExams();
      return exam;
    } catch (raw) {
      fail(raw);
      return null;
    } finally {
      setSaving(false);
    }
  }

  /** Neue Prüfung verwerfen oder die Änderungen auf den gespeicherten Stand zurücksetzen. */
  function cancelExam() {
    if (examSelection.kind === "new") openExam({ kind: "none" }, emptyExamDraft());
    else openExam(examSelection, examSaved);
  }

  async function leaveCurrentExam(): Promise<boolean> {
    if (examSelection.kind === "none" || !examDirty) return true;
    return (await saveExam()) !== null;
  }

  // --- Bewertung -----------------------------------------------------------

  /** Öffnet die Bewertung einer Klasse der Prüfung; speichert zuerst. */
  async function openGrading(classId?: string) {
    if (examSelection.kind !== "exam") return;
    let exam = exams.find((e) => e.id === examSelection.id) ?? null;
    if (examDirty) exam = await saveExam();
    const target = classId ?? exam?.class_ids[0];
    if (!exam || !target) return;
    try {
      const list = await api.exams.results(exam.id, target);
      setResults(list);
      setGradeKey(await api.exams.gradeKey(exam.id, target));
      // Die Vorlagen frisch holen: Wer eine neue Datei in den Ordner gelegt
      // hat, soll sie sehen, ohne die App neu zu starten.
      const available = await api.templates.list();
      setTemplates(available);
      if (!available.templates.some((t) => t.file === template)) setTemplate(STANDARD_TEMPLATE);
      setGrading({ classId: target, studentId: list[0]?.student.id ?? null });
      setFieldError(null);
      setNotice(null);
    } catch (raw) {
      fail(raw);
    }
  }

  async function scoreStudent(input: ScoreInput) {
    if (examSelection.kind !== "exam") return;
    try {
      const updated = await api.exams.score(examSelection.id, input);
      setResults((all) => all.map((r) => (r.student.id === updated.student.id ? updated : r)));
      if (grading) setGradeKey(await api.exams.gradeKey(examSelection.id, grading.classId));
      setFieldError(null);
    } catch (raw) {
      fail(raw);
    }
  }

  async function remarkStudent(input: RemarkInput) {
    if (examSelection.kind !== "exam") return;
    try {
      const updated = await api.exams.remark(examSelection.id, input);
      setResults((all) => all.map((r) => (r.student.id === updated.student.id ? updated : r)));
      setFieldError(null);
    } catch (raw) {
      fail(raw);
    }
  }

  async function chooseVariant(input: VariantChoice) {
    if (examSelection.kind !== "exam") return;
    try {
      const updated = await api.exams.variant(examSelection.id, input);
      setResults((all) => all.map((r) => (r.student.id === updated.student.id ? updated : r)));
      if (grading) setGradeKey(await api.exams.gradeKey(examSelection.id, grading.classId));
      setFieldError(null);
    } catch (raw) {
      fail(raw);
    }
  }

  /** Vorschläge sind eine Hilfe: ein Fehler soll das Tippen nicht stören. */
  async function suggestTexts(input: SuggestInput): Promise<string[]> {
    if (examSelection.kind !== "exam") return [];
    try {
      return await api.exams.suggest(examSelection.id, input);
    } catch {
      return [];
    }
  }

  async function selectExam(id: string) {
    if (examSelection.kind === "exam" && examSelection.id === id) return;
    if (!(await leaveCurrentExam())) return;
    const exam = exams.find((e) => e.id === id);
    if (exam) openExam({ kind: "exam", id }, draftFromExam(exam));
  }

  async function createNewExam() {
    if (!(await leaveCurrentExam())) return;
    openExam({ kind: "new" }, emptyExamDraft());
  }

  async function archiveExam(archived: boolean) {
    if (examSelection.kind !== "exam") return;
    try {
      await api.exams.archive(examSelection.id, archived);
      await reloadExams();
    } catch (raw) {
      fail(raw);
    }
  }

  /** Speichert zuerst, legt die Kopie an und öffnet sie. */
  async function duplicateExam() {
    if (examSelection.kind !== "exam") return;
    if (examDirty && !(await saveExam())) return;
    try {
      const copy = await api.exams.duplicate(examSelection.id);
      await reloadExams();
      openExam({ kind: "exam", id: copy.id }, draftFromExam(copy));
      setNotice(`Kopiert: ${copy.name}`);
    } catch (raw) {
      fail(raw);
    }
  }

  async function removeExam() {
    setDialog(null);
    if (examSelection.kind !== "exam") return;
    try {
      await api.exams.remove(examSelection.id);
      openExam({ kind: "none" }, emptyExamDraft());
      await reloadExams();
    } catch (raw) {
      fail(raw);
    }
  }

  /** Speichert zuerst, dann fragt der Dialog nach dem Ziel. */
  async function exportExam() {
    if (examSelection.kind !== "exam") return;
    if (examDirty && !(await saveExam())) return;
    const exam = exams.find((e) => e.id === examSelection.id);
    try {
      const path = await api.pickExportPath(`${exam?.name ?? examDraft.name}.xlsx`);
      if (path === null) return;
      await api.exams.export(examSelection.id, path);
      setBanner(null);
      setNotice(`Gespeichert: ${path}`);
    } catch (raw) {
      setNotice(null);
      fail(raw);
    }
  }

  /** Die im Druckdialog gewählte Klasse als PDF. Die Prüfung ist
   *  hier schon gespeichert, denn die Bewertung öffnet erst danach. */
  async function exportClassPdf(classId: string) {
    if (examSelection.kind !== "exam" || grading === null) return;
    const exam = exams.find((e) => e.id === examSelection.id);
    const cls = classes.find((c) => c.id === classId);
    try {
      const name = [exam?.name, cls ? classLabel(cls) : null].filter(Boolean).join(" ");
      const path = await api.pickPdfPath(`${name}.pdf`);
      if (path === null) return;
      await api.exams.exportPdf(examSelection.id, classId, template, path);
      setBanner(null);
      setNotice(`Gespeichert: ${path}`);
    } catch (raw) {
      setNotice(null);
      // Ein Fehler in der Vorlage (Datei, Zeile, Grund) gehört nach oben in die
      // Leiste: Es gibt kein Feld, an dem er stehen könnte, und gedruckt wurde nichts.
      const err = ApiError.from(raw);
      const problems = err.isValidation ? err.fieldMessages("template") : [];
      if (problems.length > 0) setBanner(problems.join(" "));
      else fail(raw);
    }
  }

  async function leaveView(): Promise<boolean> {
    if (view === "classes") return leaveCurrent();
    if (view === "exams") return leaveCurrentExam();
    return leaveSubject();
  }

  async function switchView(next: View) {
    if (next === view) return;
    if (!(await leaveView())) return;
    setGrading(null);
    setFieldError(null);
    setNotice(null);
    setView(next);
    // Beim Bewerten sind womöglich neue Vorschläge entstanden.
    if (next === "suggestions") await reloadSuggestions();
  }

  // --- Fächer und Vorschläge -----------------------------------------------

  const subjectDirty = subjectName !== subjectSaved;

  function openSubjectFilter(next: SubjectFilter, name = "") {
    setSubjectFilter(next);
    setSubjectName(name);
    setSubjectSaved(name);
    setFieldError(null);
    setSuggestionTarget(null);
  }

  /** Fehler im Bereich „Vorschläge“: ans Feld der Stelle, die ihn ausgelöst hat. */
  function failAt(target: SuggestionTarget, raw: unknown) {
    setSuggestionTarget(target);
    fail(raw);
  }

  async function saveSubject(): Promise<boolean> {
    if (subjectFilter.kind !== "subject" && subjectFilter.kind !== "new") return true;
    setSaving(true);
    try {
      const input = { name: subjectName };
      const subject =
        subjectFilter.kind === "subject"
          ? await api.subjects.update(subjectFilter.id, input)
          : await api.subjects.create(input);
      openSubjectFilter({ kind: "subject", id: subject.id }, subject.name);
      await reloadSuggestions();
      return true;
    } catch (raw) {
      failAt("subject", raw);
      return false;
    } finally {
      setSaving(false);
    }
  }

  /** Wechseln speichert einen geänderten Namen; ein neues Fach ohne Speichern entfällt. */
  async function leaveSubject(): Promise<boolean> {
    if (subjectFilter.kind !== "subject" || !subjectDirty) return true;
    return saveSubject();
  }

  async function selectSubjectFilter(next: SubjectFilter) {
    if (!(await leaveSubject())) return;
    const name =
      next.kind === "subject" ? (subjects.find((s) => s.id === next.id)?.name ?? "") : "";
    openSubjectFilter(next, name);
  }

  async function createSubject() {
    if (!(await leaveSubject())) return;
    openSubjectFilter({ kind: "new" });
  }

  async function removeSubject() {
    setDialog(null);
    if (subjectFilter.kind !== "subject") return;
    try {
      await api.subjects.remove(subjectFilter.id);
      openSubjectFilter({ kind: "all" });
      // Prüfungen und Vorschläge verlieren das Fach.
      await Promise.all([reloadSuggestions(), reloadExams()]);
    } catch (raw) {
      fail(raw);
    }
  }

  async function createSuggestion(input: SuggestionInput): Promise<boolean> {
    try {
      await api.suggestions.create(input);
      setFieldError(null);
      setSuggestionTarget(null);
      await reloadSuggestions();
      return true;
    } catch (raw) {
      failAt("new", raw);
      return false;
    }
  }

  async function updateSuggestion(id: string, input: SuggestionInput) {
    try {
      const updated = await api.suggestions.update(id, input);
      setSuggestions((all) => all.map((s) => (s.id === id ? updated : s)));
      setFieldError(null);
      setSuggestionTarget(null);
      // Die Zahl der Vorschläge je Fach kann sich geändert haben.
      setSubjects(await api.subjects.list());
    } catch (raw) {
      failAt({ id }, raw);
    }
  }

  async function removeSuggestion(suggestion: Suggestion) {
    try {
      await api.suggestions.remove(suggestion.id);
      await reloadSuggestions();
    } catch (raw) {
      fail(raw);
    }
  }

  // --- Einstellungen -------------------------------------------------------

  async function saveConfig(next: Config) {
    try {
      setConfig(await api.config.set(next));
      setFieldError(null);
      setDialog(null);
    } catch (raw) {
      fail(raw);
    }
  }

  /**
   * Den Ort der Datenbank wechseln: Dialog fragen, Rust prüfen und öffnen
   * lassen, dann alles neu laden — die Anzeige gehörte zur alten Datenbank.
   */
  async function changeDatabase(kind: "use" | "create" | "reset") {
    try {
      setFieldError(null);
      if (kind === "reset") {
        await api.db.reset();
      } else {
        const path = await (kind === "use" ? api.pickDatabase() : api.pickNewDatabase());
        if (path === null) return;
        await (kind === "use" ? api.db.use(path) : api.db.create(path));
      }
    } catch (raw) {
      fail(raw);
      return;
    }
    open({ kind: "none" }, emptyDraft());
    setExamSelection({ kind: "none" });
    setExamDraft(emptyExamDraft());
    setExamSaved(emptyExamDraft());
    setGrading(null);
    setResults([]);
    openSubjectFilter({ kind: "all" });
    setBanner(null);
    setNotice(null);
    setDialog(null);
    await start();
  }

  /** Der Ordner mit der Datenbank im Dateimanager; den Pfad kennt Rust. */
  async function revealDatabase() {
    try {
      await api.db.reveal();
    } catch (raw) {
      fail(raw);
    }
  }

  // --- Tastatur ------------------------------------------------------------
  // Cmd auf macOS, Strg auf Linux.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (!(e.metaKey || e.ctrlKey) || dialog) return;
      if (e.key === "b") {
        e.preventDefault();
        setSidebarOpen((open) => !open);
        return;
      }
      if (view === "suggestions") {
        if (e.key === "s") {
          e.preventDefault();
          void saveSubject();
        } else if (e.key === "n") {
          e.preventDefault();
          void createSubject();
        }
        return;
      }
      const inClasses = view === "classes";
      if (e.key === "s" && (inClasses ? selection.kind : examSelection.kind) !== "none") {
        e.preventDefault();
        void (inClasses ? save() : saveExam());
      } else if (e.key === "n") {
        e.preventDefault();
        void (inClasses ? createNew() : createNewExam());
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });

  // --- Zeichnen ------------------------------------------------------------

  const fieldMessage = (field: string) => fieldError?.fieldMessage(field);
  const selected = selection.kind === "class" ? classes.find((c) => c.id === selection.id) : null;
  const gradingExam =
    examSelection.kind === "exam" ? (exams.find((e) => e.id === examSelection.id) ?? null) : null;

  return (
    <div className={sidebarOpen ? "app" : "app sidebar-closed"}>
      {!sidebarOpen ? (
        <aside className="sidebar sidebar-rail">
          <button
            type="button"
            className="ghost sidebar-toggle"
            aria-label="Seitenleiste ausklappen"
            title="Seitenleiste ausklappen (⌘B / Strg+B)"
            onClick={() => setSidebarOpen(true)}
          >
            »
          </button>
        </aside>
      ) : (
        <aside className="sidebar">
          <div className="brand">
            <span className="brand-name">{config?.app_name ?? " "}</span>
            <button
              type="button"
              className="ghost sidebar-toggle"
              aria-label="Seitenleiste einklappen"
              title="Seitenleiste einklappen (⌘B / Strg+B)"
              onClick={() => setSidebarOpen(false)}
            >
              «
            </button>
          </div>
          <div className="view-tabs">
            <button
              type="button"
              className="ghost"
              aria-pressed={view === "classes"}
              onClick={() => void switchView("classes")}
            >
              Klassen
            </button>
            <button
              type="button"
              className="ghost"
              aria-pressed={view === "exams"}
              onClick={() => void switchView("exams")}
            >
              Prüfungen
            </button>
            <button
              type="button"
              className="ghost"
              aria-pressed={view === "suggestions"}
              onClick={() => void switchView("suggestions")}
            >
              Vorschläge
            </button>
          </div>
          {view === "suggestions" ? (
            <SubjectList
              subjects={subjects}
              total={suggestions.length}
              general={suggestions.filter((s) => s.subject_id === null).length}
              selected={subjectFilter}
              onSelect={(next) => void selectSubjectFilter(next)}
              onCreate={() => void createSubject()}
            />
          ) : view === "classes" ? (
            <ClassList
              classes={classes}
              selectedId={selection.kind === "class" ? selection.id : null}
              onSelect={(id) => void select(id)}
              onCreate={() => void createNew()}
            />
          ) : (
            <ExamList
              exams={exams}
              selectedId={examSelection.kind === "exam" ? examSelection.id : null}
              onSelect={(id) => void selectExam(id)}
              onCreate={() => void createNewExam()}
            />
          )}
          <button
            type="button"
            className="ghost settings-button"
            disabled={!config}
            onClick={() => {
              setFieldError(null);
              setDialog("settings");
            }}
          >
            Einstellungen
          </button>
        </aside>
      )}

      <main className="main">
        {banner && (
          <div className="banner" role="alert">
            <span>{banner}</span>
            <button type="button" className="ghost" onClick={() => setBanner(null)}>
              Schließen
            </button>
          </div>
        )}

        {notice && (
          <div className="notice" role="status">
            <span>{notice}</span>
            <button type="button" className="ghost" onClick={() => setNotice(null)}>
              Schließen
            </button>
          </div>
        )}

        {missingDb !== null ? (
          <DatabaseMissing
            message={missingDb}
            fieldMessage={fieldMessage}
            onUse={() => void changeDatabase("use")}
            onCreate={() => void changeDatabase("create")}
            onReset={() => void changeDatabase("reset")}
          />
        ) : view === "suggestions" ? (
          <SuggestionsView
            filter={subjectFilter}
            subjects={subjects}
            suggestions={suggestions}
            subjectName={subjectName}
            subjectDirty={subjectDirty}
            saving={saving}
            errorFor={dialog ? null : suggestionTarget}
            fieldMessage={fieldMessage}
            onSubjectNameChange={setSubjectName}
            onSaveSubject={() => void saveSubject()}
            onCancelNew={() => openSubjectFilter({ kind: "all" })}
            onDeleteSubject={() => setDialog("delete-subject")}
            onCreate={createSuggestion}
            onUpdate={(id, input) => void updateSuggestion(id, input)}
            onDelete={(s) => void removeSuggestion(s)}
          />
        ) : view === "exams" ? (
          examSelection.kind === "none" ? (
            <EmptyState
              title={exams.length > 0 ? "Keine Prüfung ausgewählt" : "Noch keine Prüfungen"}
              text="Eine Prüfung hat ein Schema aus Gruppen und Punkten und eine Bewertungsmatrix. Bewertet wird in der App oder in der Excel-Datei; jede Klasse lässt sich nach einer Druckvorlage als PDF drucken."
              action="Neue Prüfung"
              onCreate={() => void createNewExam()}
            />
          ) : grading !== null && examSelection.kind === "exam" && gradingExam ? (
            <GradingView
              exam={gradingExam}
              classes={classes.filter((c) => gradingExam.class_ids.includes(c.id))}
              classId={grading.classId}
              results={results}
              gradeKey={gradeKey}
              studentId={grading.studentId}
              messages={(field) => fieldError?.fieldMessages(field) ?? []}
              onSelectClass={(id) => void openGrading(id)}
              onSelectStudent={(id) => {
                setFieldError(null);
                setGrading({ ...grading, studentId: id });
              }}
              onScore={(input) => void scoreStudent(input)}
              onRemark={(input) => void remarkStudent(input)}
              onVariant={(input) => void chooseVariant(input)}
              onSuggest={suggestTexts}
              onBack={() => {
                setGrading(null);
                setFieldError(null);
              }}
              onExport={() => void exportExam()}
              onExportPdf={(id) => void exportClassPdf(id)}
              templates={templates.templates}
              templateDir={templates.dir}
              template={template}
              onSelectTemplate={setTemplate}
            />
          ) : (
            <ExamEditor
              draft={examDraft}
              preview={examPreview}
              classKeys={draftKeys}
              classes={classes}
              subjects={subjects}
              isNew={examSelection.kind === "new"}
              dirty={examDirty}
              saving={saving}
              fieldMessages={dialog ? () => [] : (field) => fieldError?.fieldMessages(field) ?? []}
              onChange={setExamDraft}
              onSave={() => void saveExam()}
              onCancel={cancelExam}
              onDelete={() => setDialog("delete-exam")}
              onDuplicate={() => void duplicateExam()}
              archived={gradingExam?.archived ?? false}
              onArchive={() => void archiveExam(!gradingExam?.archived)}
              onExport={() => void exportExam()}
              onGrade={() => void openGrading()}
            />
          )
        ) : selection.kind === "none" ? (
          <EmptyState
            title={classes.length > 0 ? "Keine Klasse ausgewählt" : "Willkommen"}
            text="Lege Klassen mit ihren Schülern an. Darauf bauen die Prüfungen und der Excel-Export auf."
            action="Neue Klasse"
            onCreate={() => void createNew()}
          />
        ) : (
          <ClassEditor
            draft={draft}
            isNew={selection.kind === "new"}
            dirty={dirty}
            saving={saving}
            students={students}
            studentText={studentText}
            fieldMessage={dialog ? () => undefined : fieldMessage}
            onChange={setDraft}
            onSave={() => void save()}
            onDelete={() => setDialog("delete-class")}
            archived={selected?.archived ?? false}
            onArchive={() => void archiveClass(!selected?.archived)}
            onStudentTextChange={setStudentText}
            onAddStudents={() => void addStudents()}
            onDeleteStudent={(student) => setDialog({ student })}
          />
        )}
      </main>

      {dialog === "settings" && config && (
        <SettingsDialog
          config={config}
          info={info}
          fieldMessage={fieldMessage}
          onSave={(next) => void saveConfig(next)}
          onUseDatabase={() => void changeDatabase("use")}
          onCreateDatabase={() => void changeDatabase("create")}
          onResetDatabase={() => void changeDatabase("reset")}
          onRevealDatabase={() => void revealDatabase()}
          onClose={() => {
            setFieldError(null);
            setDialog(null);
          }}
        />
      )}

      {dialog === "delete-class" && (
        <ConfirmDialog
          title="Klasse löschen"
          message={`„${classLabel(saved)}" wird mit ${selected?.student_count ?? 0} Schülern endgültig gelöscht.`}
          confirmLabel="Endgültig löschen"
          onConfirm={() => void removeClass()}
          onCancel={() => setDialog(null)}
        />
      )}

      {dialog === "delete-exam" && (
        <ConfirmDialog
          title="Prüfung löschen"
          message={`„${examSaved.name}" wird mit Schema und Bewertungsmatrix endgültig gelöscht.`}
          confirmLabel="Endgültig löschen"
          onConfirm={() => void removeExam()}
          onCancel={() => setDialog(null)}
        />
      )}

      {dialog === "delete-subject" && subjectFilter.kind === "subject" && (
        <ConfirmDialog
          title="Fach löschen"
          message={(() => {
            const subject = subjects.find((x) => x.id === subjectFilter.id);
            return `„${subjectSaved}" wird gelöscht. ${subject?.exam_count ?? 0} Prüfungen und ${subject?.suggestion_count ?? 0} Vorschläge bleiben erhalten, dann ohne Fach.`;
          })()}
          confirmLabel="Endgültig löschen"
          onConfirm={() => void removeSubject()}
          onCancel={() => setDialog(null)}
        />
      )}

      {dialog !== null && typeof dialog === "object" && (
        <ConfirmDialog
          title="Schüler entfernen"
          message={`„${dialog.student.last_name}, ${dialog.student.first_name}" wird endgültig entfernt.`}
          confirmLabel="Endgültig entfernen"
          onConfirm={() => void removeStudent(dialog.student)}
          onCancel={() => setDialog(null)}
        />
      )}
    </div>
  );
}
