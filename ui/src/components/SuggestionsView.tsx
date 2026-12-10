// Der Bereich „Vorschläge“: Fächer benennen und die zentrale Vorschlagsliste
// pflegen.
//
// Zeichnet nur. Die Liste kommt aus Rust, jede Änderung geht über Rückrufe an
// App.tsx. Ob ein Text doppelt oder zu lang ist, entscheidet Rust — die
// Meldung steht dann an der Zeile, die sie ausgelöst hat (`errorFor`).
// Gefiltert wird hier nur die Anzeige (Fach links, Suchfeld oben).

import { useEffect, useState } from "react";
import type { Subject, Suggestion, SuggestionInput, SuggestKind } from "../bindings";
import { FieldMessage } from "./FieldMessage";
import type { SubjectFilter } from "./SubjectList";

/** Wo eine Fehlermeldung hingehört: Fachname, neuer Vorschlag oder eine Zeile. */
export type SuggestionTarget = "subject" | "new" | { id: string };

type Props = {
  filter: SubjectFilter;
  subjects: Subject[];
  suggestions: Suggestion[];
  /** Name des gewählten oder neuen Fachs, wie er im Feld steht. */
  subjectName: string;
  subjectDirty: boolean;
  saving: boolean;
  errorFor: SuggestionTarget | null;
  fieldMessage: (field: string) => string | undefined;
  onSubjectNameChange: (name: string) => void;
  onSaveSubject: () => void;
  onCancelNew: () => void;
  onDeleteSubject: () => void;
  /** Liefert `true`, wenn Rust den Vorschlag angenommen hat. */
  onCreate: (input: SuggestionInput) => Promise<boolean>;
  onUpdate: (id: string, input: SuggestionInput) => void;
  onDelete: (suggestion: Suggestion) => void;
};

const KINDS: [SuggestKind, string, string][] = [
  ["note", "Begründungen", "Begründung"],
  ["remark", "Abschluss-Sätze", "Abschluss-Satz"],
];

function usesLabel(n: number): string {
  if (n === 0) return "noch nicht verwendet";
  return n === 1 ? "1× verwendet" : `${n}× verwendet`;
}

function SubjectSelect({
  label,
  value,
  subjects,
  onChange,
}: {
  label: string;
  value: string | null;
  subjects: Subject[];
  onChange: (id: string | null) => void;
}) {
  return (
    <select
      aria-label={label}
      value={value ?? ""}
      onChange={(e) => onChange(e.target.value === "" ? null : e.target.value)}
    >
      <option value="">Ohne Fach</option>
      {subjects.map((s) => (
        <option key={s.id} value={s.id}>
          {s.name}
        </option>
      ))}
    </select>
  );
}

function SuggestionRow({
  suggestion,
  subjects,
  error,
  onUpdate,
  onDelete,
}: {
  suggestion: Suggestion;
  subjects: Subject[];
  error: (field: string) => string | undefined;
  onUpdate: (input: SuggestionInput) => void;
  onDelete: () => void;
}) {
  const [text, setText] = useState(suggestion.text);
  // Rust hat aufgeräumt (Leerzeichen am Rand) oder jemand anderes geändert.
  useEffect(() => setText(suggestion.text), [suggestion.text]);
  const textError = error("text");
  const subjectError = error("subject_id");
  const errorId = `suggestion-${suggestion.id}-error`;
  const input = (patch: Partial<SuggestionInput>): SuggestionInput => ({
    kind: suggestion.kind,
    text,
    subject_id: suggestion.subject_id,
    ...patch,
  });

  return (
    <li className="suggestion-row">
      <textarea
        rows={2}
        aria-label={`Vorschlag: ${suggestion.text}`}
        value={text}
        aria-invalid={textError ? true : undefined}
        aria-describedby={textError ? errorId : undefined}
        onChange={(e) => setText(e.target.value)}
        onBlur={() => {
          if (text !== suggestion.text) onUpdate(input({}));
        }}
      />
      <div className="suggestion-meta">
        <SubjectSelect
          label={`Fach von „${suggestion.text}“`}
          value={suggestion.subject_id}
          subjects={subjects}
          onChange={(subject_id) => onUpdate(input({ subject_id }))}
        />
        <span className="muted">{usesLabel(suggestion.uses)}</span>
        <button
          type="button"
          className="ghost"
          aria-label={`Vorschlag „${suggestion.text}“ löschen`}
          onClick={onDelete}
        >
          Löschen
        </button>
      </div>
      <FieldMessage id={errorId} message={textError ?? subjectError} />
    </li>
  );
}

export function SuggestionsView(props: Props) {
  const { filter, subjects, suggestions, errorFor, fieldMessage } = props;
  const subjectId = filter.kind === "subject" ? filter.id : null;
  const [search, setSearch] = useState("");
  const [kind, setKind] = useState<SuggestKind>("note");
  const [text, setText] = useState("");
  const [newSubject, setNewSubject] = useState<string | null>(subjectId);
  // Ein neuer Vorschlag bekommt das links gewählte Fach.
  useEffect(() => setNewSubject(subjectId), [subjectId]);

  const errorAt = (target: SuggestionTarget) => (field: string) => {
    if (errorFor === null) return undefined;
    const same =
      typeof target === "string"
        ? errorFor === target
        : typeof errorFor !== "string" && errorFor.id === target.id;
    return same ? fieldMessage(field) : undefined;
  };

  const nameError = errorAt("subject")("name");
  const newError = errorAt("new");

  const header =
    filter.kind === "new" || filter.kind === "subject" ? (
      <header className="editor-head">
        <div className="field grow short">
          <input
            className="title-input"
            aria-label="Name des Fachs"
            placeholder="Fach, z. B. Mathe"
            value={props.subjectName}
            aria-invalid={nameError ? true : undefined}
            aria-describedby={nameError ? "subject-name-error" : undefined}
            onChange={(e) => props.onSubjectNameChange(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter") props.onSaveSubject();
            }}
          />
          <FieldMessage id="subject-name-error" message={nameError} />
        </div>
        <div className="head-actions">
          {filter.kind === "new" ? (
            <button type="button" className="ghost" onClick={props.onCancelNew}>
              Abbrechen
            </button>
          ) : (
            <button type="button" className="ghost" onClick={props.onDeleteSubject}>
              Fach löschen
            </button>
          )}
          <button
            type="button"
            className="primary"
            disabled={props.saving || (filter.kind === "subject" && !props.subjectDirty)}
            onClick={props.onSaveSubject}
          >
            {props.saving ? "Speichert …" : "Speichern"}
          </button>
        </div>
      </header>
    ) : (
      <header className="editor-head">
        <h1 className="grow">{filter.kind === "all" ? "Alle Vorschläge" : "Ohne Fach"}</h1>
      </header>
    );

  if (filter.kind === "new") {
    return (
      <section className="editor" aria-label="Neues Fach">
        {header}
        <p className="muted class-body">
          Nach dem Speichern kannst du dem Fach Vorschläge und Prüfungen zuordnen.
        </p>
      </section>
    );
  }

  const words = search.trim().toLowerCase().split(/\s+/).filter(Boolean);
  const shown = suggestions.filter(
    (s) =>
      (filter.kind === "all" ||
        (filter.kind === "general" ? s.subject_id === null : s.subject_id === subjectId)) &&
      words.every((w) => s.text.toLowerCase().includes(w)),
  );

  async function add() {
    if (await props.onCreate({ kind, text, subject_id: newSubject })) setText("");
  }

  return (
    <section className="editor" aria-label="Vorschläge">
      {header}
      <div className="class-body">
        <p className="muted hint">
          Beim Bewerten erscheinen die Vorschläge des Prüfungsfachs und die ohne Fach. Neue Texte
          aus der Bewertung kommen von selbst hierher, mit dem Fach der Prüfung. Ändern oder Löschen
          eines Vorschlags ändert keine Bewertung.
        </p>

        <h2>Neuer Vorschlag</h2>
        <div className="field suggestion-new">
          <textarea
            rows={2}
            aria-label="Neuer Vorschlag"
            placeholder="Text, z. B. Rechenweg fehlt"
            value={text}
            aria-invalid={newError("text") ? true : undefined}
            aria-describedby={newError("text") ? "new-suggestion-error" : undefined}
            onChange={(e) => setText(e.target.value)}
          />
          <FieldMessage
            id="new-suggestion-error"
            message={newError("text") ?? newError("subject_id")}
          />
        </div>
        <div className="row">
          <select
            aria-label="Art des neuen Vorschlags"
            value={kind}
            onChange={(e) => setKind(e.target.value as SuggestKind)}
          >
            {KINDS.map(([value, , label]) => (
              <option key={value} value={value}>
                {label}
              </option>
            ))}
          </select>
          <SubjectSelect
            label="Fach des neuen Vorschlags"
            value={newSubject}
            subjects={subjects}
            onChange={setNewSubject}
          />
          <button
            type="button"
            className="primary"
            disabled={text.trim() === ""}
            onClick={() => void add()}
          >
            Hinzufügen
          </button>
        </div>

        <input
          className="suggestion-search"
          type="search"
          aria-label="Vorschläge durchsuchen"
          placeholder="Durchsuchen …"
          value={search}
          onChange={(e) => setSearch(e.target.value)}
        />

        {KINDS.map(([value, title]) => {
          const list = shown.filter((s) => s.kind === value);
          return (
            <div key={value}>
              <h2>
                {title} ({list.length})
              </h2>
              {list.length === 0 ? (
                <p className="muted">Keine.</p>
              ) : (
                <ul className="suggestion-list" aria-label={title}>
                  {list.map((s) => (
                    <SuggestionRow
                      key={s.id}
                      suggestion={s}
                      subjects={subjects}
                      error={errorAt({ id: s.id })}
                      onUpdate={(input) => props.onUpdate(s.id, input)}
                      onDelete={() => props.onDelete(s)}
                    />
                  ))}
                </ul>
              )}
            </div>
          );
        })}
      </div>
    </section>
  );
}
