// Die Oberfläche ohne Fenster durchklicken.
//
// `mockIPC` ersetzt die Rust-Seite: Jeder `invoke` aus api.ts landet in
// `backend` unten. So wird geprüft, dass die Oberfläche die richtigen Befehle
// mit den richtigen Argumentnamen schickt und Antworten richtig anzeigt.
//
// Die Attrappe hat absichtlich KEINE eigenen Regeln — sie lehnt nur ab, was
// der Test ihr sagt. Die Regeln stehen in crates/core und werden dort
// geprüft. Ob die echte Rust-Seite dieselben Namen erwartet, prüft
// crates/desktop/tests/ipc_contract.rs.

import { mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it } from "vitest";
import { App } from "./App";
import type {
  ApiError,
  Class,
  ClassInput,
  Config,
  Exam,
  ExamInput,
  RemarkInput,
  ScoreInput,
  Student,
  StudentResult,
  Subject,
  SubjectInput,
  Suggestion,
  SuggestionInput,
  VariantChoice,
} from "./bindings";

type Call = { cmd: string; args: Record<string, unknown> };

class Rejection {
  constructor(readonly error: ApiError) {}
}

function cls(id: string, input: ClassInput, studentCount = 0): Class {
  return {
    id,
    ...input,
    student_count: studentCount,
    archived: false,
    created_at: "2026-09-15T06:39:51Z",
  };
}

function student(id: string, classId: string, last: string, first: string): Student {
  return { id, class_id: classId, last_name: last, first_name: first };
}

let classes: Class[];
let students: Student[];
let exams: Exam[];
let results: StudentResult[];
/** Was die Attrappe auf `exam_suggest` antwortet (die Auswahl trifft Rust). */
let suggestions: string[];
/** Fächer und zentrale Vorschlagsliste der Attrappe. */
let subjectRows: Subject[];
let suggestionRows: Suggestion[];
/** Was der Speichern-Dialog liefert; `null` = abgebrochen. */
let savePath: string | null;
/** Was der Öffnen-Dialog liefert; `null` = abgebrochen. */
let openPath: string | null;
let dbMissing: boolean;
let calls: Call[];
let config: Config;
let nextError: ApiError | null;
/** Die Antwort des nächsten `exam_export_pdf`, wenn es scheitern soll. */
let pdfError: ApiError | null;

function backend(cmd: string, args: Record<string, unknown> = {}): unknown {
  calls.push({ cmd, args });
  if (nextError) {
    const error = nextError;
    nextError = null;
    throw new Rejection(error);
  }
  // Am gewählten Ort liegt keine Datenbank: alles außer der Wahl eines neuen
  // Ortes wird abgelehnt, wie von Rust.
  if (dbMissing && !cmd.startsWith("db_") && !cmd.startsWith("plugin:")) {
    throw new Rejection({ code: "database_missing", message: "Keine Datenbank unter /stick/x" });
  }
  switch (cmd) {
    case "config_get":
      return config;
    case "config_set":
      config = args.config as Config;
      return config;
    case "app_info":
      return {
        version: "0.1.0",
        data_dir: "/tmp/d",
        config_file: "/tmp/c",
        db_file: "/tmp/db",
        log_file: "/tmp/l",
      };
    case "class_list":
      return classes.map((c) => ({
        ...c,
        student_count: students.filter((s) => s.class_id === c.id).length,
      }));
    case "class_create": {
      const created = cls(`id-${classes.length + 1}`, args.input as ClassInput);
      classes = [created, ...classes];
      return created;
    }
    case "class_update": {
      const updated = cls(args.id as string, args.input as ClassInput);
      classes = classes.map((c) => (c.id === updated.id ? updated : c));
      return updated;
    }
    case "class_archive": {
      classes = classes.map((c) =>
        c.id === args.id ? { ...c, archived: args.archived as boolean } : c,
      );
      return classes.find((c) => c.id === args.id);
    }
    case "exam_archive": {
      exams = exams.map((e) =>
        e.id === args.id ? { ...e, archived: args.archived as boolean } : e,
      );
      return exams.find((e) => e.id === args.id);
    }
    case "class_delete":
      classes = classes.filter((c) => c.id !== args.id);
      return null;
    case "subject_list":
      return subjectRows;
    case "subject_create": {
      const created: Subject = {
        id: `f-${subjectRows.length + 1}`,
        name: (args.input as SubjectInput).name.trim(),
        suggestion_count: 0,
        exam_count: 0,
        created_at: "2026-09-15T06:39:51Z",
      };
      subjectRows = [...subjectRows, created];
      return created;
    }
    case "subject_update": {
      subjectRows = subjectRows.map((x) =>
        x.id === args.id ? { ...x, name: (args.input as SubjectInput).name.trim() } : x,
      );
      return subjectRows.find((x) => x.id === args.id);
    }
    case "subject_delete":
      subjectRows = subjectRows.filter((x) => x.id !== args.id);
      suggestionRows = suggestionRows.map((x) =>
        x.subject_id === args.id ? { ...x, subject_id: null } : x,
      );
      return null;
    case "suggestion_list":
      return suggestionRows;
    case "suggestion_create": {
      const input = args.input as SuggestionInput;
      const created: Suggestion = {
        id: `v-${suggestionRows.length + 1}`,
        ...input,
        text: input.text.trim(),
        uses: 0,
        created_at: "2026-09-15T06:39:51Z",
      };
      suggestionRows = [...suggestionRows, created];
      return created;
    }
    case "suggestion_update": {
      const input = args.input as SuggestionInput;
      suggestionRows = suggestionRows.map((x) =>
        x.id === args.id ? { ...x, ...input, text: input.text.trim() } : x,
      );
      return suggestionRows.find((x) => x.id === args.id);
    }
    case "suggestion_delete":
      suggestionRows = suggestionRows.filter((x) => x.id !== args.id);
      return null;
    case "student_list":
      return students.filter((s) => s.class_id === args.id);
    case "student_add": {
      const added = (args.text as string)
        .split("\n")
        .filter((line) => line.trim() !== "")
        .map((line, i) => {
          const [last = "", first = ""] = line.split(",").map((p) => p.trim());
          return student(`s-${students.length + i + 1}`, args.id as string, last, first);
        });
      students = [...students, ...added];
      return added;
    }
    case "student_delete":
      students = students.filter((s) => s.id !== args.id);
      return null;
    case "exam_list":
      return exams;
    case "exam_create":
    case "exam_update": {
      // Die Attrappe rechnet nichts nach: „bis“ und die Summen hat Rust
      // errechnet — hier stehen feste Werte, damit die Anzeige geprüft wird.
      const input = args.input as ExamInput;
      const exam: Exam = {
        id: cmd === "exam_create" ? `e-${exams.length + 1}` : (args.id as string),
        name: input.name,
        class_ids: input.class_ids,
        groups: input.groups.map((g) => ({
          name: g.name,
          items: g.items.map((i) => ({ ...i, description: i.description ?? "" })),
          max_points: g.items.reduce((sum, i) => sum + i.max_points, 0),
        })),
        grades: [{ name: "6", from_points: 0, to_points: 9.5 }],
        max_points: 20,
        with_notes: input.with_notes ?? false,
        subject_id: input.subject_id ?? null,
        // Bezeichnung und Summen hätte Rust berechnet; hier feste Werte.
        variants: (input.variants ?? []).map((v) => ({
          omitted: v.omitted,
          label: "ohne Rechtschreibung",
          max_points: 18,
          grades: v.grades.map((g) => ({ ...g, to_points: 18 })),
        })),
        archived: false,
        created_at: "2026-09-15T06:39:51Z",
      };
      exams =
        cmd === "exam_create" ? [exam, ...exams] : exams.map((e) => (e.id === exam.id ? exam : e));
      return exam;
    }
    case "exam_preview":
      // Feste Werte, damit die Anzeige geprüft wird; gerechnet hat Rust.
      return {
        group_max_points: [7.5],
        max_points: 7.5,
        grade_to_points: [7.5, 3.5, null, null, null, null],
        variants: ((args.input as ExamInput).variants ?? []).map(() => ({
          label: "ohne Rechtschreibung",
          max_points: 18,
          grade_to_points: [],
        })),
      };
    case "exam_duplicate": {
      const source = exams.find((e) => e.id === args.id) as Exam;
      const copy: Exam = { ...source, id: `e-${exams.length + 1}`, name: `${source.name} (Kopie)` };
      exams = [copy, ...exams];
      return copy;
    }
    case "exam_variant": {
      // Keine Regeln: welche Variante gilt, hat Rust geprüft und gerechnet.
      const input = args.input as VariantChoice;
      const updated: StudentResult = {
        ...(results.find((r) => r.student.id === input.student_id) as StudentResult),
        variant: input.omitted.length > 0 ? 0 : null,
        max_points: input.omitted.length > 0 ? 18 : 20,
      };
      results = results.map((r) => (r.student.id === updated.student.id ? updated : r));
      return updated;
    }
    case "exam_delete":
      exams = exams.filter((e) => e.id !== args.id);
      return null;
    case "template_list":
      return {
        dir: "/tmp/d/Templates",
        templates: [
          {
            file: "print_test_student_standard.md",
            kind: "student",
            name: "standard",
            standard: true,
          },
          {
            file: "print_test_student_schulkopf.md",
            kind: "student",
            name: "schulkopf",
            standard: false,
          },
          { file: "print_test_class_standard.md", kind: "class", name: "standard", standard: true },
        ],
      };
    case "exam_export_pdf":
      if (pdfError) {
        const error = pdfError;
        pdfError = null;
        throw new Rejection(error);
      }
      return null;
    case "exam_results":
      return results;
    case "exam_grade_key":
      // Feste Werte, damit die Anzeige geprüft wird; gerechnet hat Rust.
      return {
        counts: [
          { grade: "4", count: 3 },
          { grade: "2", count: 0 },
          { grade: "1", count: 1 },
        ],
        graded: 4,
        average: 2.6,
      };
    case "exam_draft_keys":
      // Feste Werte, damit die Anzeige geprüft wird; gezählt hat Rust.
      return [
        {
          class_id: "a",
          key: {
            counts: [
              { grade: "4", count: 3 },
              { grade: "2", count: 0 },
              { grade: "1", count: 1 },
            ],
            graded: 4,
            average: 2.6,
          },
        },
      ];
    case "exam_score": {
      // Keine Regeln, keine Rechnung: Rust hat Summe und Note errechnet — hier
      // stehen feste Werte, damit die Anzeige geprüft wird.
      const input = args.input as ScoreInput;
      const updated: StudentResult = {
        ...(results.find((r) => r.student.id === input.student_id) as StudentResult),
        total: input.points ?? 0,
        grade: input.points === null ? null : "1",
      };
      results = results.map((r) => (r.student.id === updated.student.id ? updated : r));
      return updated;
    }
    case "exam_remark": {
      const input = args.input as RemarkInput;
      const updated: StudentResult = {
        ...(results.find((r) => r.student.id === input.student_id) as StudentResult),
        remark: input.text,
      };
      results = results.map((r) => (r.student.id === updated.student.id ? updated : r));
      return updated;
    }
    case "exam_suggest":
      return suggestions;
    case "plugin:dialog|save":
      return savePath;
    case "plugin:dialog|open":
      return openPath;
    case "db_use":
    case "db_create":
    case "db_reset":
      dbMissing = false;
      return null;
    default:
      // Fenster-API und Plugins: annehmen, nichts tun.
      return null;
  }
}

beforeEach(() => {
  classes = [];
  students = [];
  exams = [];
  results = [];
  suggestions = [];
  subjectRows = [];
  suggestionRows = [];
  savePath = "/tmp/Klassenarbeit.xlsx";
  openPath = "/stick/klassen.sqlite3";
  dbMissing = false;
  calls = [];
  nextError = null;
  pdfError = null;
  config = { app_name: "Teacher Class", theme: "light", accent: "#3b6ea5", db_file: null };
  mockWindows("main");
  mockIPC((cmd, args) => {
    try {
      return backend(cmd, args as Record<string, unknown>);
    } catch (e) {
      // Ein abgelehntes Promise mit der Fehlerhülle — wie aus Rust.
      if (e instanceof Rejection) return Promise.reject(e.error);
      throw e;
    }
  });
});

function commands(name: string): Call[] {
  return calls.filter((c) => c.cmd === name);
}

describe("Oberfläche", () => {
  it("klappt die Seitenleiste per Knopf und Tastenkürzel ein und aus und merkt es sich", async () => {
    const user = userEvent.setup();
    window.localStorage.clear();
    const { unmount } = render(<App />);
    await user.click(await screen.findByRole("button", { name: "Seitenleiste einklappen" }));
    expect(screen.queryByRole("button", { name: "Klassen" })).toBeNull();

    // Beim nächsten Start bleibt sie eingeklappt.
    unmount();
    render(<App />);
    await user.click(await screen.findByRole("button", { name: "Seitenleiste ausklappen" }));
    expect(screen.getByRole("button", { name: "Klassen" })).toBeTruthy();

    await user.keyboard("{Meta>}b{/Meta}");
    expect(screen.getByRole("button", { name: "Seitenleiste ausklappen" })).toBeTruthy();
    window.localStorage.clear();
  });

  it("lädt beim Start Einstellungen und Klassen", async () => {
    classes = [cls("a", { name: "7a", year: 2025 })];
    render(<App />);

    expect(await screen.findByRole("button", { name: /7a \(2025\)/ })).toBeTruthy();
    // waitFor, nicht expect: Das Aussehen setzt ein useEffect, nachdem die
    // Einstellungen angekommen sind. Dass die Klassen schon dastehen, heißt
    // nicht, dass React diesen Effekt bereits ausgeführt hat — auf einem
    // langsamen Rechner liegt dazwischen ein Zeichendurchgang. Genau daran
    // ist dieser Test in der CI auf Windows hängen geblieben.
    await waitFor(() => expect(document.documentElement.dataset.theme).toBe("light"));
  });

  it("legt eine Klasse an und schickt den Entwurf als `input`", async () => {
    const user = userEvent.setup();
    render(<App />);

    await user.click(
      (await screen.findAllByRole("button", { name: "Neue Klasse" }))[0] as HTMLElement,
    );
    await user.type(screen.getByRole("textbox", { name: "Klassenname" }), "7a");
    const year = screen.getByRole("textbox", { name: "Jahr" });
    await user.clear(year);
    await user.type(year, "2025");
    await user.click(screen.getByRole("button", { name: "Speichern" }));

    await waitFor(() => expect(commands("class_create")).toHaveLength(1));
    expect(commands("class_create")[0]?.args).toEqual({ input: { name: "7a", year: 2025 } });
    expect(await screen.findByRole("button", { name: /7a \(2025\)/ })).toBeTruthy();
  });

  it("zeigt einen Eingabefehler am Feld, nicht oben", async () => {
    const user = userEvent.setup();
    render(<App />);

    await user.click(
      (await screen.findAllByRole("button", { name: "Neue Klasse" }))[0] as HTMLElement,
    );
    nextError = {
      code: "validation_failed",
      message: "name: darf nicht leer sein",
      fields: [{ field: "name", message: "darf nicht leer sein" }],
    };
    await user.click(screen.getByRole("button", { name: "Speichern" }));

    const name = screen.getByRole("textbox", { name: "Klassenname" });
    await waitFor(() => expect(name.getAttribute("aria-invalid")).toBe("true"));
    expect(screen.getByText("darf nicht leer sein")).toBeTruthy();
    expect(document.querySelector(".banner")).toBeNull();
  });

  it("zeigt einen Programmfehler oben", async () => {
    nextError = { code: "internal_error", message: "Datenbankfehler: disk full" };
    render(<App />);
    expect(await screen.findByText("Datenbankfehler: disk full")).toBeTruthy();
  });

  it("zeigt die Schüler einer Klasse", async () => {
    const user = userEvent.setup();
    classes = [cls("a", { name: "7a", year: 2025 })];
    students = [student("s1", "a", "Muster", "Max")];
    render(<App />);

    await user.click(await screen.findByRole("button", { name: /7a \(2025\)/ }));

    expect(await screen.findByText("Muster, Max")).toBeTruthy();
    expect(commands("student_list")[0]?.args).toEqual({ id: "a" });
  });

  it("schickt mehrere Schüler als ein Text mit `id` und `text`", async () => {
    const user = userEvent.setup();
    classes = [cls("a", { name: "7a", year: 2025 })];
    render(<App />);

    await user.click(await screen.findByRole("button", { name: /7a \(2025\)/ }));
    await user.type(
      await screen.findByRole("textbox", { name: "Schüler hinzufügen" }),
      "Muster, Max{Enter}Beispiel, Eva",
    );
    await user.click(screen.getByRole("button", { name: "Hinzufügen" }));

    await waitFor(() => expect(commands("student_add")).toHaveLength(1));
    expect(commands("student_add")[0]?.args).toEqual({
      id: "a",
      text: "Muster, Max\nBeispiel, Eva",
    });
    expect(await screen.findByText("Beispiel, Eva")).toBeTruthy();
  });

  it("zeigt den Fehler zu den Schülerzeilen am Eingabefeld", async () => {
    const user = userEvent.setup();
    classes = [cls("a", { name: "7a", year: 2025 })];
    render(<App />);

    await user.click(await screen.findByRole("button", { name: /7a \(2025\)/ }));
    await user.type(
      await screen.findByRole("textbox", { name: "Schüler hinzufügen" }),
      "ohne Komma",
    );
    nextError = {
      code: "validation_failed",
      message: "students: Zeile 1",
      fields: [{ field: "students", message: "Zeile 1: erwartet „Nachname, Vorname“" }],
    };
    await user.click(screen.getByRole("button", { name: "Hinzufügen" }));

    expect(await screen.findByText(/Zeile 1: erwartet/)).toBeTruthy();
    expect(document.querySelector(".banner")).toBeNull();
  });

  it("löscht eine Klasse erst nach der Rückfrage", async () => {
    const user = userEvent.setup();
    classes = [cls("a", { name: "7a", year: 2025 })];
    render(<App />);

    await user.click(await screen.findByRole("button", { name: /7a \(2025\)/ }));
    await user.click(screen.getByRole("button", { name: "Klasse löschen" }));
    expect(commands("class_delete")).toHaveLength(0);

    await user.click(screen.getByRole("button", { name: "Endgültig löschen" }));
    await waitFor(() => expect(commands("class_delete")[0]?.args).toEqual({ id: "a" }));
  });

  it("archiviert eine Klasse und zeigt sie im Archiv-Bereich", async () => {
    const user = userEvent.setup();
    classes = [cls("a", { name: "7a", year: 2025 })];
    render(<App />);

    await user.click(await screen.findByRole("button", { name: /7a \(2025\)/ }));
    await user.click(screen.getByRole("button", { name: "Archivieren" }));
    await waitFor(() =>
      expect(commands("class_archive")[0]?.args).toEqual({ id: "a", archived: true }),
    );

    expect(await screen.findByText("Archiv (1)")).toBeTruthy();
    await user.click(screen.getByRole("button", { name: "Aus dem Archiv holen" }));
    await waitFor(() =>
      expect(commands("class_archive")[1]?.args).toEqual({ id: "a", archived: false }),
    );
    await waitFor(() => expect(screen.queryByText(/^Archiv \(/)).toBeNull());
  });

  it("entfernt einen Schüler erst nach der Rückfrage", async () => {
    const user = userEvent.setup();
    classes = [cls("a", { name: "7a", year: 2025 })];
    students = [student("s1", "a", "Muster", "Max")];
    render(<App />);

    await user.click(await screen.findByRole("button", { name: /7a \(2025\)/ }));
    await user.click(await screen.findByRole("button", { name: "Muster, Max entfernen" }));
    expect(commands("student_delete")).toHaveLength(0);

    await user.click(screen.getByRole("button", { name: "Endgültig entfernen" }));
    await waitFor(() => expect(commands("student_delete")[0]?.args).toEqual({ id: "s1" }));
  });

  it("speichert Einstellungen und wendet die Akzentfarbe an", async () => {
    const user = userEvent.setup();
    render(<App />);

    await user.click(await screen.findByRole("button", { name: "Einstellungen" }));
    const accent = screen.getByRole("textbox", { name: "Akzentfarbe" });
    await user.clear(accent);
    await user.type(accent, "#ffdd00");
    await user.click(screen.getByRole("button", { name: "Übernehmen" }));

    await waitFor(() => expect(commands("config_set")).toHaveLength(1));
    // Auch hier: Der Befehl ist durch, der Effekt noch nicht zwingend.
    await waitFor(() => {
      expect(document.documentElement.style.getPropertyValue("--accent")).toBe("#ffdd00");
      expect(document.documentElement.dataset.accentLight).toBe("true");
    });
  });

  describe("Speicherort der Datenbank", () => {
    it("fragt statt zu arbeiten, wenn am gewählten Ort keine Datenbank liegt", async () => {
      dbMissing = true;
      const user = userEvent.setup();
      render(<App />);

      expect(await screen.findByText("Keine Datenbank unter /stick/x")).toBeTruthy();
      expect(screen.queryByText("Willkommen")).toBeNull();

      await user.click(screen.getByRole("button", { name: "Vorhandene Datenbank wählen …" }));

      await waitFor(() => expect(commands("db_use")[0]?.args).toEqual({ path: openPath }));
      // Danach geht die Arbeitsfläche auf.
      expect(await screen.findByText("Willkommen")).toBeTruthy();
    });

    it("legt eine neue Datenbank am gewählten Ort an", async () => {
      dbMissing = true;
      savePath = "/stick/neu.sqlite3";
      const user = userEvent.setup();
      render(<App />);

      await user.click(await screen.findByRole("button", { name: "Neue Datenbank anlegen …" }));

      await waitFor(() =>
        expect(commands("db_create")[0]?.args).toEqual({ path: "/stick/neu.sqlite3" }),
      );
    });

    it("bleibt stehen, wenn der Dialog abgebrochen wird", async () => {
      dbMissing = true;
      openPath = null;
      const user = userEvent.setup();
      render(<App />);

      await user.click(
        await screen.findByRole("button", { name: "Vorhandene Datenbank wählen …" }),
      );

      await waitFor(() => expect(screen.getByText("Keine Datenbank unter /stick/x")).toBeTruthy());
      expect(commands("db_use")).toHaveLength(0);
    });

    it("zeigt die Ablehnung aus Rust am Feld", async () => {
      dbMissing = true;
      const user = userEvent.setup();
      render(<App />);
      await screen.findByText("Keine Datenbank unter /stick/x");
      nextError = {
        code: "validation_failed",
        message: "db_file: Hier liegt keine Datei",
        fields: [{ field: "db_file", message: "Hier liegt keine Datei" }],
      };

      await user.click(screen.getByRole("button", { name: "Standardort verwenden" }));

      expect(await screen.findByText("Hier liegt keine Datei")).toBeTruthy();
    });

    it("wechselt in den Einstellungen zurück zum Standardort", async () => {
      config = { ...config, db_file: "/stick/klassen.sqlite3" };
      const user = userEvent.setup();
      render(<App />);

      await user.click(await screen.findByRole("button", { name: "Einstellungen" }));
      await user.click(screen.getByRole("button", { name: "Standardort" }));

      await waitFor(() => expect(commands("db_reset")).toHaveLength(1));
    });

    it("zeigt den Ordner der Datenbank im Dateimanager, den Pfad kennt Rust", async () => {
      const user = userEvent.setup();
      render(<App />);

      await user.click(await screen.findByRole("button", { name: "Einstellungen" }));
      await user.click(screen.getByRole("button", { name: "Im Ordner zeigen" }));

      await waitFor(() => expect(commands("db_reveal")).toHaveLength(1));
      expect(commands("db_reveal")[0]?.args).toEqual({});
    });
  });

  describe("Prüfungen", () => {
    async function openExams(user: ReturnType<typeof userEvent.setup>) {
      await user.click(await screen.findByRole("button", { name: "Prüfungen" }));
    }

    function savedExam(): Exam {
      return {
        id: "e1",
        name: "Klassenarbeit",
        class_ids: ["a"],
        groups: [
          {
            name: "Aufgabe 1",
            items: [
              { name: "a", description: "Rechenweg angeben", max_points: 2.5, optional: false },
            ],
            max_points: 2.5,
          },
        ],
        grades: [
          { name: "6", from_points: 0, to_points: 1.5 },
          { name: "1", from_points: 2, to_points: 2.5 },
        ],
        max_points: 2.5,
        with_notes: false,
        variants: [],
        subject_id: null,
        archived: false,
        created_at: "2026-09-15T06:39:51Z",
      };
    }

    function maxResult(): StudentResult {
      return {
        student: student("s1", "a", "Muster", "Max"),
        groups: [
          { scores: [{ points: null, note: "", omitted: false }], points: 0, max_points: 2.5 },
        ],
        total: 0,
        grade: null,
        remark: "",
        variant: null,
        max_points: 2.5,
      };
    }

    it("legt eine Prüfung an und schickt Punkte als Zahlen", async () => {
      const user = userEvent.setup();
      classes = [cls("a", { name: "7a", year: 2025 })];
      render(<App />);

      await openExams(user);
      await user.click(
        (await screen.findAllByRole("button", { name: "Neue Prüfung" }))[0] as HTMLElement,
      );
      await user.type(screen.getByRole("textbox", { name: "Name der Prüfung" }), "Klassenarbeit");
      await user.click(screen.getByRole("checkbox", { name: "7a (2025)" }));
      await user.type(screen.getByRole("textbox", { name: "Gruppe 1 Name" }), "Aufgabe 1");
      await user.type(screen.getByRole("textbox", { name: "Gruppe 1 Punkt 1 Name" }), "a");
      // Deutsches Komma, wie man Halbpunkte tippt.
      await user.type(
        screen.getByRole("textbox", { name: "Gruppe 1 Punkt 1 Höchstpunkte" }),
        "2,5",
      );
      await user.type(
        screen.getByRole("textbox", { name: "Gruppe 1 Punkt 1 Beschreibung" }),
        "Rechenweg angeben",
      );
      await user.click(
        screen.getByRole("checkbox", { name: "Zu jedem Prüfkriterium eine Begründung pflegen" }),
      );
      await user.type(screen.getByRole("textbox", { name: "Note 1 ab" }), "2");
      await user.click(screen.getByRole("button", { name: "Speichern" }));

      await waitFor(() => expect(commands("exam_create")).toHaveLength(1));
      const input = commands("exam_create")[0]?.args.input as ExamInput;
      expect(input.class_ids).toEqual(["a"]);
      expect(input.with_notes).toBe(true);
      expect(input.groups).toEqual([
        {
          name: "Aufgabe 1",
          items: [
            { name: "a", description: "Rechenweg angeben", max_points: 2.5, optional: false },
          ],
        },
      ]);
      // Sechs vorbelegte Noten; nur die 6 beginnt bei 0, die 1 bei dem, was getippt wurde.
      expect(input.grades).toHaveLength(6);
      expect(input.grades[0]).toEqual({ name: "1", from_points: 2 });
      expect(input.grades[5]).toEqual({ name: "6", from_points: 0 });
    });

    it("bricht eine neue Prüfung ab, ohne zu speichern", async () => {
      const user = userEvent.setup();
      classes = [cls("a", { name: "7a", year: 2025 })];
      render(<App />);

      await openExams(user);
      await user.click(
        (await screen.findAllByRole("button", { name: "Neue Prüfung" }))[0] as HTMLElement,
      );
      await user.type(screen.getByRole("textbox", { name: "Name der Prüfung" }), "Entwurf");
      await user.click(screen.getByRole("button", { name: "Abbrechen" }));

      expect(screen.queryByRole("textbox", { name: "Name der Prüfung" })).toBeNull();
      expect(commands("exam_create")).toHaveLength(0);
    });

    it("zeigt Summen und „bis“ schon vor dem Speichern, von Rust gerechnet", async () => {
      const user = userEvent.setup();
      classes = [cls("a", { name: "7a", year: 2025 })];
      render(<App />);

      await openExams(user);
      await user.click(
        (await screen.findAllByRole("button", { name: "Neue Prüfung" }))[0] as HTMLElement,
      );
      await user.type(
        await screen.findByRole("textbox", { name: "Gruppe 1 Punkt 1 Höchstpunkte" }),
        "7,5",
      );

      expect(await screen.findByText("Gesamtpunkte: 7,5")).toBeTruthy();
      expect(screen.getByText("max. 7,5")).toBeTruthy();
      expect(commands("exam_preview").length).toBeGreaterThan(0);
      expect(commands("exam_create")).toHaveLength(0);
    });

    it("zeigt Fehler zu Schema und Matrix, wie Rust sie meldet", async () => {
      const user = userEvent.setup();
      classes = [cls("a", { name: "7a", year: 2025 })];
      render(<App />);

      await openExams(user);
      await user.click(
        (await screen.findAllByRole("button", { name: "Neue Prüfung" }))[0] as HTMLElement,
      );
      nextError = {
        code: "validation_failed",
        message: "x",
        fields: [
          { field: "groups", message: "Gruppe 1: Name darf nicht leer sein" },
          { field: "grades", message: "die niedrigste Note muss bei 0 Punkten beginnen" },
        ],
      };
      await user.click(screen.getByRole("button", { name: "Speichern" }));

      expect(await screen.findByText("Gruppe 1: Name darf nicht leer sein")).toBeTruthy();
      expect(screen.getByText("die niedrigste Note muss bei 0 Punkten beginnen")).toBeTruthy();
    });

    it("exportiert nach dem Speichern an den gewählten Ort", async () => {
      const user = userEvent.setup();
      classes = [cls("a", { name: "7a", year: 2025 })];
      exams = [savedExam()];
      render(<App />);

      await openExams(user);
      await user.click(await screen.findByRole("button", { name: /Klassenarbeit/ }));
      await user.click(screen.getByRole("button", { name: "Als Excel exportieren" }));

      await waitFor(() => expect(commands("exam_export")).toHaveLength(1));
      expect(commands("exam_export")[0]?.args).toEqual({
        id: "e1",
        path: "/tmp/Klassenarbeit.xlsx",
      });
      expect(await screen.findByText("Gespeichert: /tmp/Klassenarbeit.xlsx")).toBeTruthy();
      // Ohne Änderungen wird vor dem Export nicht gespeichert.
      expect(commands("exam_update")).toHaveLength(0);
    });

    it("exportiert nichts, wenn der Dialog abgebrochen wird", async () => {
      const user = userEvent.setup();
      classes = [cls("a", { name: "7a", year: 2025 })];
      exams = [savedExam()];
      savePath = null;
      render(<App />);

      await openExams(user);
      await user.click(await screen.findByRole("button", { name: /Klassenarbeit/ }));
      await user.click(screen.getByRole("button", { name: "Als Excel exportieren" }));

      await waitFor(() => expect(commands("plugin:dialog|save")).toHaveLength(1));
      expect(commands("exam_export")).toHaveLength(0);
    });

    it("druckt die gewählte Klasse als PDF an den gewählten Ort", async () => {
      const user = userEvent.setup();
      classes = [cls("a", { name: "7a", year: 2025 })];
      exams = [savedExam()];
      results = [maxResult()];
      savePath = "/tmp/Klassenarbeit 7a.pdf";
      render(<App />);

      await openExams(user);
      await user.click(await screen.findByRole("button", { name: /Klassenarbeit/ }));
      await user.click(screen.getByRole("button", { name: "Bewerten" }));
      await user.click(await screen.findByRole("button", { name: /Als PDF drucken/ }));
      await user.click(screen.getByRole("button", { name: "PDF speichern …" }));

      await waitFor(() => expect(commands("exam_export_pdf")).toHaveLength(1));
      expect(screen.queryByRole("dialog", { name: "Als PDF drucken" })).toBeNull();
      expect(commands("exam_export_pdf")[0]?.args).toEqual({
        id: "e1",
        class: "a",
        template: "print_test_student_standard.md",
        path: "/tmp/Klassenarbeit 7a.pdf",
      });
      expect(await screen.findByText("Gespeichert: /tmp/Klassenarbeit 7a.pdf")).toBeTruthy();
    });

    it("druckt mit der gewählten Vorlage und zeigt den Ordner der Vorlagen", async () => {
      const user = userEvent.setup();
      classes = [cls("a", { name: "7a", year: 2025 })];
      exams = [savedExam()];
      results = [maxResult()];
      savePath = "/tmp/Übersicht.pdf";
      render(<App />);

      await openExams(user);
      await user.click(await screen.findByRole("button", { name: /Klassenarbeit/ }));
      await user.click(screen.getByRole("button", { name: "Bewerten" }));

      await user.click(await screen.findByRole("button", { name: /Als PDF drucken/ }));
      expect(screen.getByText(/liegen in \/tmp\/d\/Templates/)).toBeTruthy();
      // Beide Sorten stehen zur Wahl, getrennt nach Gruppen.
      const perStudent = screen.getByRole("group", { name: /eine Seite je Schüler/ });
      const perClass = screen.getByRole("group", { name: /eine Übersicht je Klasse/ });
      const standard = within(perStudent).getByRole("radio", { name: "Standard" });
      expect((standard as HTMLInputElement).checked).toBe(true);

      // Die Wahl bleibt sichtbar stehen, gedruckt wird erst auf den Knopf.
      const overview = within(perClass).getByRole("radio", { name: "Standard" });
      await user.click(overview);
      expect((overview as HTMLInputElement).checked).toBe(true);
      expect((standard as HTMLInputElement).checked).toBe(false);
      expect(commands("exam_export_pdf")).toHaveLength(0);
      await user.click(screen.getByRole("button", { name: "PDF speichern …" }));

      await waitFor(() => expect(commands("exam_export_pdf")).toHaveLength(1));
      expect(commands("exam_export_pdf")[0]?.args).toMatchObject({
        template: "print_test_class_standard.md",
      });
    });

    it("druckt eine andere Klasse als die offene, wenn man sie im Dialog wählt", async () => {
      const user = userEvent.setup();
      classes = [cls("a", { name: "7a", year: 2025 }), cls("b", { name: "7b", year: 2025 })];
      exams = [{ ...savedExam(), class_ids: ["a", "b"] }];
      results = [maxResult()];
      savePath = "/tmp/x.pdf";
      render(<App />);

      await openExams(user);
      await user.click(await screen.findByRole("button", { name: /Klassenarbeit/ }));
      await user.click(screen.getByRole("button", { name: "Bewerten" }));
      await user.click(await screen.findByRole("button", { name: /Als PDF drucken/ }));
      const group = screen.getByRole("group", { name: "Klasse" });
      const open = within(group).getByRole("radio", { name: "7a (2025)" });
      expect((open as HTMLInputElement).checked).toBe(true);
      await user.click(within(group).getByRole("radio", { name: "7b (2025)" }));
      await user.click(screen.getByRole("button", { name: "PDF speichern …" }));

      await waitFor(() => expect(commands("exam_export_pdf")).toHaveLength(1));
      expect(commands("exam_export_pdf")[0]?.args).toMatchObject({ class: "b" });
    });

    it("druckt nichts, wenn der Druckdialog abgebrochen wird", async () => {
      const user = userEvent.setup();
      classes = [cls("a", { name: "7a", year: 2025 })];
      exams = [savedExam()];
      results = [maxResult()];
      render(<App />);

      await openExams(user);
      await user.click(await screen.findByRole("button", { name: /Klassenarbeit/ }));
      await user.click(screen.getByRole("button", { name: "Bewerten" }));
      await user.click(await screen.findByRole("button", { name: /Als PDF drucken/ }));
      const dialog = screen.getByRole("dialog", { name: "Als PDF drucken" });
      await user.click(within(dialog).getByRole("button", { name: "Abbrechen" }));

      expect(screen.queryByRole("dialog", { name: "Als PDF drucken" })).toBeNull();
      expect(commands("plugin:dialog|save")).toHaveLength(0);
      expect(commands("exam_export_pdf")).toHaveLength(0);
    });

    it("zeigt einen Fehler in der Vorlage oben und meldet nichts als gespeichert", async () => {
      const user = userEvent.setup();
      classes = [cls("a", { name: "7a", year: 2025 })];
      exams = [savedExam()];
      results = [maxResult()];
      savePath = "/tmp/x.pdf";
      pdfError = {
        code: "validation_failed",
        message:
          "template: print_test_student_schulkopf.md, Zeile 4: unbekannter Platzhalter {{foo}}",
        fields: [
          {
            field: "template",
            message: "print_test_student_schulkopf.md, Zeile 4: unbekannter Platzhalter {{foo}}",
          },
        ],
      };
      render(<App />);

      await openExams(user);
      await user.click(await screen.findByRole("button", { name: /Klassenarbeit/ }));
      await user.click(screen.getByRole("button", { name: "Bewerten" }));
      await user.click(await screen.findByRole("button", { name: /Als PDF drucken/ }));
      await user.click(screen.getByRole("button", { name: "PDF speichern …" }));

      expect(await screen.findByText(/Zeile 4: unbekannter Platzhalter \{\{foo\}\}/)).toBeTruthy();
      expect(screen.queryByText(/Gespeichert:/)).toBeNull();
    });

    it("rechnet bei jeder Änderung des Entwurfs neu, ohne zu speichern", async () => {
      const user = userEvent.setup();
      classes = [cls("a", { name: "7a", year: 2025 })];
      exams = [savedExam()];
      render(<App />);

      await openExams(user);
      await user.click(await screen.findByRole("button", { name: /Klassenarbeit/ }));
      await screen.findByText("max. 7,5");
      const before = commands("exam_preview").length;

      await user.type(screen.getByRole("textbox", { name: "Gruppe 1 Punkt 1 Höchstpunkte" }), "0");
      await waitFor(() => expect(commands("exam_preview").length).toBeGreaterThan(before));
      const last = commands("exam_preview").at(-1)?.args.input as ExamInput;
      expect(last.groups[0]?.items[0]?.max_points).toBe(2.5);
      expect(commands("exam_update")).toHaveLength(0);
    });

    it("zeigt unter der Bewertungsmatrix die Notenverteilung der Klasse aus Rust", async () => {
      const user = userEvent.setup();
      classes = [cls("a", { name: "7a", year: 2025 })];
      exams = [savedExam()];
      render(<App />);

      await openExams(user);
      await user.click(await screen.findByRole("button", { name: /Klassenarbeit/ }));

      const spread = await screen.findByLabelText("Notenverteilung der Klassen");
      expect(spread.textContent).toBe("7a (2025): 4 × 3 · 1 × 1 · Schnitt 2,60");
      expect(commands("exam_draft_keys")[0]?.args).toMatchObject({ id: "e1" });
      expect(commands("exam_update")).toHaveLength(0);
    });

    it("trägt Punkte beim Verlassen des Feldes ein und zeigt, was Rust berechnet", async () => {
      const user = userEvent.setup();
      classes = [cls("a", { name: "7a", year: 2025 })];
      exams = [savedExam()];
      results = [maxResult()];
      render(<App />);

      await openExams(user);
      await user.click(await screen.findByRole("button", { name: /Klassenarbeit/ }));
      await user.click(screen.getByRole("button", { name: "Bewerten" }));
      // Ohne Änderungen am Entwurf wird vorher nicht gespeichert.
      expect(commands("exam_update")).toHaveLength(0);

      await user.click(await screen.findByRole("button", { name: /Muster, Max/ }));
      expect(screen.getByText("Rechenweg angeben")).toBeTruthy();
      // Ohne Begründungen gibt es kein Begründungsfeld.
      expect(screen.queryByRole("textbox", { name: /Begründung/ })).toBeNull();

      await user.type(screen.getByRole("textbox", { name: "Gruppe 1 Punkt 1 Punkte" }), "2,5");
      expect(commands("exam_score")).toHaveLength(0);
      await user.tab();

      await waitFor(() => expect(commands("exam_score")).toHaveLength(1));
      expect(commands("exam_score")[0]?.args).toEqual({
        id: "e1",
        input: { student_id: "s1", group: 0, item: 0, points: 2.5, note: "" },
      });
      expect(await screen.findByText("Gesamt: 2,5 / 2,5")).toBeTruthy();
      expect(screen.getByText("Note: 1")).toBeTruthy();
    });

    it("zeigt den Notenschlüssel der Klasse aus Rust, eingeklappt", async () => {
      const user = userEvent.setup();
      classes = [cls("a", { name: "7a", year: 2025 })];
      exams = [savedExam()];
      results = [maxResult()];
      render(<App />);

      await openExams(user);
      await user.click(await screen.findByRole("button", { name: /Klassenarbeit/ }));
      await user.click(screen.getByRole("button", { name: "Bewerten" }));

      await user.click(await screen.findByText("Notenschlüssel"));
      expect(commands("exam_grade_key")[0]?.args).toEqual({ id: "e1", class: "a" });
      const table = screen.getByRole("table", { name: "Noten" });
      const rows = within(table).getAllByRole("row").slice(1);
      expect(rows.map((r) => r.textContent)).toEqual(["43", "11"]);
      // Noten ohne Schüler stehen nicht in der Tabelle.
      expect(within(table).queryByRole("rowheader", { name: "2" })).toBeNull();
      expect(screen.getByText("Schnitt 2,60")).toBeTruthy();
    });

    it("schickt Begründungen mit, wenn die Prüfung sie vorsieht", async () => {
      const user = userEvent.setup();
      classes = [cls("a", { name: "7a", year: 2025 })];
      exams = [{ ...savedExam(), with_notes: true }];
      results = [maxResult()];
      render(<App />);

      await openExams(user);
      await user.click(await screen.findByRole("button", { name: /Klassenarbeit/ }));
      await user.click(screen.getByRole("button", { name: "Bewerten" }));
      await user.click(await screen.findByRole("button", { name: /Muster, Max/ }));

      await user.type(screen.getByRole("textbox", { name: "Gruppe 1 Punkt 1 Punkte" }), "2");
      await user.type(
        screen.getByRole("textbox", { name: "Gruppe 1 Punkt 1 Begründung" }),
        "Vorzeichenfehler",
      );
      await user.tab();

      // Der Wechsel von den Punkten zur Begründung speichert die Punkte, das
      // Verlassen der Begründung speichert beides.
      await waitFor(() => expect(commands("exam_score")).toHaveLength(2));
      expect(commands("exam_score")[0]?.args.input).toMatchObject({ points: 2, note: "" });
      expect(commands("exam_score")[1]?.args.input).toEqual({
        student_id: "s1",
        group: 0,
        item: 0,
        points: 2,
        note: "Vorzeichenfehler",
      });
    });

    it("speichert den Abschluss-Satz beim Verlassen des Feldes", async () => {
      const user = userEvent.setup();
      classes = [cls("a", { name: "7a", year: 2025 })];
      exams = [savedExam()];
      results = [maxResult()];
      render(<App />);

      await openExams(user);
      await user.click(await screen.findByRole("button", { name: /Klassenarbeit/ }));
      await user.click(screen.getByRole("button", { name: "Bewerten" }));
      await user.click(await screen.findByRole("button", { name: /Muster, Max/ }));

      await user.type(screen.getByRole("textbox", { name: "Abschluss-Satz" }), "Weiter so!");
      expect(commands("exam_remark")).toHaveLength(0);
      await user.tab();

      await waitFor(() => expect(commands("exam_remark")).toHaveLength(1));
      expect(commands("exam_remark")[0]?.args).toEqual({
        id: "e1",
        input: { student_id: "s1", text: "Weiter so!" },
      });
    });

    it("bietet Vorschläge aus Rust an und übernimmt den gewählten Text", async () => {
      const user = userEvent.setup();
      classes = [cls("a", { name: "7a", year: 2025 })];
      exams = [{ ...savedExam(), with_notes: true }];
      results = [maxResult()];
      suggestions = ["Rechenweg fehlt", "Einheit fehlt"];
      render(<App />);

      await openExams(user);
      await user.click(await screen.findByRole("button", { name: /Klassenarbeit/ }));
      await user.click(screen.getByRole("button", { name: "Bewerten" }));
      await user.click(await screen.findByRole("button", { name: /Muster, Max/ }));

      await user.type(
        screen.getByRole("textbox", { name: "Gruppe 1 Punkt 1 Begründung" }),
        "fehlt",
      );
      expect(commands("exam_suggest").at(-1)?.args).toEqual({
        id: "e1",
        input: { kind: "note", query: "fehlt" },
      });

      await user.click(await screen.findByRole("button", { name: "Einheit fehlt" }));
      const field = screen.getByRole("textbox", {
        name: "Gruppe 1 Punkt 1 Begründung",
      }) as HTMLTextAreaElement;
      expect(field.value).toBe("Einheit fehlt");
      await waitFor(() => expect(commands("exam_score")).toHaveLength(1));
      expect(commands("exam_score")[0]?.args.input).toMatchObject({ note: "Einheit fehlt" });
      // Nach der Wahl verschwindet die Liste.
      expect(screen.queryByRole("button", { name: "Rechenweg fehlt" })).toBeNull();
    });

    it("hält beim Klick auf einen Vorschlag den Fokus im Textfeld (WebKit)", async () => {
      const user = userEvent.setup();
      classes = [cls("a", { name: "7a", year: 2025 })];
      exams = [{ ...savedExam(), with_notes: true }];
      results = [maxResult()];
      suggestions = ["Einheit fehlt"];
      render(<App />);

      await openExams(user);
      await user.click(await screen.findByRole("button", { name: /Klassenarbeit/ }));
      await user.click(screen.getByRole("button", { name: "Bewerten" }));
      await user.click(await screen.findByRole("button", { name: /Muster, Max/ }));
      await user.click(screen.getByRole("textbox", { name: "Gruppe 1 Punkt 1 Begründung" }));

      // WebKit setzt den Fokus bei Mausklick nicht auf den Knopf. Würde das
      // mousedown nicht verhindert, verlöre das Feld den Fokus, die Liste
      // verschwände, und der Klick käme nie an.
      const button = await screen.findByRole("button", { name: "Einheit fehlt" });
      expect(fireEvent.mouseDown(button)).toBe(false);
    });

    it("zeigt eine abgelehnte Eingabe mit Rusts Meldung", async () => {
      const user = userEvent.setup();
      classes = [cls("a", { name: "7a", year: 2025 })];
      exams = [savedExam()];
      results = [maxResult()];
      render(<App />);

      await openExams(user);
      await user.click(await screen.findByRole("button", { name: /Klassenarbeit/ }));
      await user.click(screen.getByRole("button", { name: "Bewerten" }));
      await user.click(await screen.findByRole("button", { name: /Muster, Max/ }));

      const points = screen.getByRole("textbox", { name: "Gruppe 1 Punkt 1 Punkte" });
      await user.type(points, "9");
      nextError = {
        code: "validation_failed",
        message: "x",
        fields: [{ field: "points", message: "Punkte müssen zwischen 0 und 2.5 liegen" }],
      };
      fireEvent.blur(points);

      expect(await screen.findByText("Punkte müssen zwischen 0 und 2.5 liegen")).toBeTruthy();
    });

    it("löscht eine Prüfung erst nach der Rückfrage", async () => {
      const user = userEvent.setup();
      classes = [cls("a", { name: "7a", year: 2025 })];
      exams = [savedExam()];
      render(<App />);

      await openExams(user);
      await user.click(await screen.findByRole("button", { name: /Klassenarbeit/ }));
      await user.click(screen.getByRole("button", { name: "Prüfung löschen" }));
      expect(commands("exam_delete")).toHaveLength(0);

      await user.click(screen.getByRole("button", { name: "Endgültig löschen" }));
      await waitFor(() => expect(commands("exam_delete")[0]?.args).toEqual({ id: "e1" }));
    });

    it("dupliziert eine Prüfung und öffnet die Kopie", async () => {
      const user = userEvent.setup();
      classes = [cls("a", { name: "7a", year: 2025 })];
      exams = [savedExam()];
      render(<App />);

      await openExams(user);
      await user.click(await screen.findByRole("button", { name: /Klassenarbeit/ }));
      await user.click(screen.getByRole("button", { name: "Duplizieren" }));

      await waitFor(() => expect(commands("exam_duplicate")[0]?.args).toEqual({ id: "e1" }));
      expect(
        await screen.findByDisplayValue("Klassenarbeit (Kopie)", undefined, { timeout: 2000 }),
      ).toBeTruthy();
      expect(screen.getByRole("status").textContent).toContain("Kopiert: Klassenarbeit (Kopie)");
    });

    it("legt eine Variante für einen optionalen Punkt an", async () => {
      const user = userEvent.setup();
      classes = [cls("a", { name: "7a", year: 2025 })];
      exams = [savedExam()];
      render(<App />);

      await openExams(user);
      await user.click(await screen.findByRole("button", { name: /Klassenarbeit/ }));
      // Ohne optionalen Punkt gibt es keine Varianten.
      expect(screen.queryByRole("button", { name: "Variante hinzufügen" })).toBeNull();

      await user.click(screen.getByRole("checkbox", { name: "Gruppe 1 Punkt 1 optional" }));
      await user.click(screen.getByRole("button", { name: "Variante hinzufügen" }));
      await user.click(
        within(screen.getByRole("group", { name: "Variante 1 entfällt" })).getByRole("checkbox", {
          name: "a",
        }),
      );
      await user.type(screen.getByRole("textbox", { name: "Variante 1 Note 2 ab" }), "1");
      // Bezeichnung und Höchstpunkte kommen aus der Vorschau von Rust.
      expect(await screen.findByText("Variante 1: ohne Rechtschreibung")).toBeTruthy();
      await user.click(screen.getByRole("button", { name: "Speichern" }));

      await waitFor(() => expect(commands("exam_update")).toHaveLength(1));
      const input = commands("exam_update")[0]?.args.input as ExamInput;
      expect(input.groups[0]?.items[0]?.optional).toBe(true);
      expect(input.variants).toEqual([
        {
          omitted: [{ group: 0, item: 0 }],
          grades: [
            { name: "6", from_points: 0 },
            { name: "1", from_points: 1 },
          ],
        },
      ]);
    });

    it("wählt in der Bewertung die Variante eines Schülers", async () => {
      const user = userEvent.setup();
      classes = [cls("a", { name: "7a", year: 2025 })];
      exams = [
        {
          ...savedExam(),
          variants: [
            {
              omitted: [{ group: 0, item: 0 }],
              label: "ohne a",
              max_points: 0,
              grades: [{ name: "6", from_points: 0, to_points: 0 }],
            },
          ],
        },
      ];
      results = [maxResult()];
      render(<App />);

      await openExams(user);
      await user.click(await screen.findByRole("button", { name: /Klassenarbeit/ }));
      await user.click(screen.getByRole("button", { name: "Bewerten" }));
      await user.click(await screen.findByRole("button", { name: /Muster, Max/ }));
      await user.selectOptions(screen.getByRole("combobox", { name: "Notenschlüssel" }), "0");

      await waitFor(() =>
        expect(commands("exam_variant")[0]?.args).toEqual({
          id: "e1",
          input: { student_id: "s1", omitted: [{ group: 0, item: 0 }] },
        }),
      );
      expect(await screen.findByText("Gesamt: 0 / 18")).toBeTruthy();
    });
  });

  describe("Vorschläge", () => {
    async function openSuggestions(user: ReturnType<typeof userEvent.setup>) {
      await user.click(await screen.findByRole("button", { name: "Vorschläge" }));
    }

    function mathe(): Subject {
      return {
        id: "f-1",
        name: "Mathe",
        suggestion_count: 1,
        exam_count: 0,
        created_at: "2026-09-15T06:39:51Z",
      };
    }

    function row(id: string, text: string, subject: string | null): Suggestion {
      return {
        id,
        kind: "note",
        text,
        subject_id: subject,
        uses: 2,
        created_at: "2026-09-15T06:39:51Z",
      };
    }

    it("legt ein Fach an und zeigt es links", async () => {
      const user = userEvent.setup();
      render(<App />);
      await openSuggestions(user);

      await user.click(screen.getByRole("button", { name: "Neues Fach" }));
      await user.type(screen.getByRole("textbox", { name: "Name des Fachs" }), "Mathe");
      await user.click(screen.getByRole("button", { name: "Speichern" }));

      expect(commands("subject_create")[0]?.args).toEqual({ input: { name: "Mathe" } });
      const nav = screen.getByRole("navigation", { name: "Fächer" });
      expect(await within(nav).findByRole("button", { name: /Mathe/ })).toBeTruthy();
      expect(screen.getByRole("button", { name: "Fach löschen" })).toBeTruthy();
    });

    it("legt einen Vorschlag mit dem links gewählten Fach an", async () => {
      const user = userEvent.setup();
      subjectRows = [mathe()];
      render(<App />);
      await openSuggestions(user);
      await user.click(screen.getByRole("button", { name: /^Mathe/ }));

      await user.type(screen.getByRole("textbox", { name: "Neuer Vorschlag" }), "Rechenweg fehlt");
      await user.click(screen.getByRole("button", { name: "Hinzufügen" }));

      expect(commands("suggestion_create")[0]?.args).toEqual({
        input: { kind: "note", text: "Rechenweg fehlt", subject_id: "f-1" },
      });
      expect(
        await screen.findByRole("textbox", { name: "Vorschlag: Rechenweg fehlt" }),
      ).toBeTruthy();
      expect(
        (screen.getByRole("textbox", { name: "Neuer Vorschlag" }) as HTMLTextAreaElement).value,
      ).toBe("");
    });

    it("zeigt einen abgelehnten Vorschlag am Feld und behält den Text", async () => {
      const user = userEvent.setup();
      render(<App />);
      await openSuggestions(user);
      await user.type(screen.getByRole("textbox", { name: "Neuer Vorschlag" }), "Gut");
      nextError = {
        code: "validation_failed",
        message: "text: Diesen Vorschlag gibt es schon",
        fields: [{ field: "text", message: "Diesen Vorschlag gibt es schon" }],
      };
      await user.click(screen.getByRole("button", { name: "Hinzufügen" }));

      expect(await screen.findByText("Diesen Vorschlag gibt es schon")).toBeTruthy();
      expect(
        (screen.getByRole("textbox", { name: "Neuer Vorschlag" }) as HTMLTextAreaElement).value,
      ).toBe("Gut");
    });

    it("ändert Text und Fach eines Vorschlags und löscht ihn", async () => {
      const user = userEvent.setup();
      subjectRows = [mathe()];
      suggestionRows = [row("v1", "Einheit fehlt", null)];
      render(<App />);
      await openSuggestions(user);
      expect(screen.getByText("2× verwendet")).toBeTruthy();

      const field = screen.getByRole("textbox", { name: "Vorschlag: Einheit fehlt" });
      await user.clear(field);
      await user.type(field, "Die Einheit fehlt.");
      await user.tab();
      expect(commands("suggestion_update")[0]?.args).toEqual({
        id: "v1",
        input: { kind: "note", text: "Die Einheit fehlt.", subject_id: null },
      });

      await user.selectOptions(
        await screen.findByRole("combobox", { name: "Fach von „Die Einheit fehlt.“" }),
        "Mathe",
      );
      expect(commands("suggestion_update")[1]?.args).toEqual({
        id: "v1",
        input: { kind: "note", text: "Die Einheit fehlt.", subject_id: "f-1" },
      });

      await user.click(
        screen.getByRole("button", { name: "Vorschlag „Die Einheit fehlt.“ löschen" }),
      );
      expect(commands("suggestion_delete")[0]?.args).toEqual({ id: "v1" });
      expect(await screen.findAllByText("Keine.")).toHaveLength(2);
    });

    it("filtert links nach Fach und oben nach Wörtern", async () => {
      const user = userEvent.setup();
      subjectRows = [mathe()];
      suggestionRows = [
        row("v1", "Rechenweg fehlt", "f-1"),
        row("v2", "Sauber gearbeitet", null),
        row("v3", "Einheit fehlt", null),
      ];
      render(<App />);
      await openSuggestions(user);
      expect(screen.getAllByRole("textbox", { name: /^Vorschlag:/ })).toHaveLength(3);

      await user.click(screen.getByRole("button", { name: /^Ohne Fach/ }));
      expect(screen.getAllByRole("textbox", { name: /^Vorschlag:/ })).toHaveLength(2);

      await user.type(screen.getByRole("searchbox", { name: "Vorschläge durchsuchen" }), "fehlt");
      expect(
        screen
          .getAllByRole("textbox", { name: /^Vorschlag:/ })
          .map((e) => e.getAttribute("aria-label")),
      ).toEqual(["Vorschlag: Einheit fehlt"]);
    });

    it("löscht ein Fach erst nach Rückfrage", async () => {
      const user = userEvent.setup();
      subjectRows = [mathe()];
      render(<App />);
      await openSuggestions(user);
      await user.click(screen.getByRole("button", { name: /^Mathe/ }));
      await user.click(screen.getByRole("button", { name: "Fach löschen" }));
      expect(screen.getByText(/bleiben erhalten, dann ohne Fach/)).toBeTruthy();
      await user.click(screen.getByRole("button", { name: "Endgültig löschen" }));

      expect(commands("subject_delete")[0]?.args).toEqual({ id: "f-1" });
      expect(await screen.findByText("Noch keine Fächer.")).toBeTruthy();
    });

    it("ordnet einer Prüfung ein Fach zu", async () => {
      const user = userEvent.setup();
      subjectRows = [mathe()];
      classes = [cls("a", { name: "7a", year: 2025 })];
      exams = [
        {
          id: "e1",
          name: "Klassenarbeit",
          class_ids: ["a"],
          groups: [
            {
              name: "Aufgabe 1",
              items: [{ name: "a", description: "", max_points: 2, optional: false }],
              max_points: 2,
            },
          ],
          grades: [{ name: "6", from_points: 0, to_points: 2 }],
          max_points: 2,
          with_notes: false,
          variants: [],
          subject_id: null,
          archived: false,
          created_at: "2026-09-15T06:39:51Z",
        },
      ];
      render(<App />);
      await user.click(await screen.findByRole("button", { name: "Prüfungen" }));
      await user.click(await screen.findByRole("button", { name: /Klassenarbeit/ }));
      await user.selectOptions(screen.getByRole("combobox", { name: "Fach" }), "Mathe");
      await user.click(screen.getByRole("button", { name: "Speichern" }));

      const input = commands("exam_update")[0]?.args.input as ExamInput;
      expect(input.subject_id).toBe("f-1");
    });
  });
});
