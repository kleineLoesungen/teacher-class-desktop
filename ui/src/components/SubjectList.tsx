// Die Liste links im Bereich „Vorschläge“: alle, ohne Fach, je Fach.
// Zeichnet nur, meldet Auswahl und Wünsche nach oben.

import type { Subject } from "../bindings";

/** Welche Vorschläge rechts stehen. */
export type SubjectFilter =
  | { kind: "all" }
  | { kind: "general" }
  | { kind: "subject"; id: string }
  | { kind: "new" };

type Props = {
  subjects: Subject[];
  /** Anzahl aller Vorschläge und der ohne Fach, für die beiden festen Einträge. */
  total: number;
  general: number;
  selected: SubjectFilter;
  onSelect: (filter: SubjectFilter) => void;
  onCreate: () => void;
};

function countLabel(n: number): string {
  return n === 1 ? "1 Vorschlag" : `${n} Vorschläge`;
}

export function SubjectList({ subjects, total, general, selected, onSelect, onCreate }: Props) {
  const entry = (key: string, title: string, count: number, filter: SubjectFilter) => {
    const current =
      filter.kind === selected.kind &&
      (filter.kind !== "subject" || (selected.kind === "subject" && selected.id === filter.id));
    return (
      <li key={key}>
        <button
          type="button"
          className="class-item"
          aria-current={current ? "true" : undefined}
          onClick={() => onSelect(filter)}
        >
          <span className="class-title">{title}</span>
          <span className="class-excerpt">{countLabel(count)}</span>
        </button>
      </li>
    );
  };

  return (
    <nav className="class-nav" aria-label="Fächer">
      <div className="sidebar-head">
        <button type="button" className="primary grow" onClick={onCreate}>
          Neues Fach
        </button>
      </div>
      <div className="class-scroll">
        <ul className="class-list">
          {entry("all", "Alle Vorschläge", total, { kind: "all" })}
          {entry("general", "Ohne Fach", general, { kind: "general" })}
        </ul>
        {subjects.length === 0 ? (
          <p className="muted sidebar-empty">Noch keine Fächer.</p>
        ) : (
          <ul className="class-list" aria-label="Fächer">
            {subjects.map((s) =>
              entry(s.id, s.name, s.suggestion_count, { kind: "subject", id: s.id }),
            )}
          </ul>
        )}
      </div>
    </nav>
  );
}
