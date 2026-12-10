// Der Entwurf einer Prüfung in der Oberfläche.
//
// Punkte stehen im Entwurf als Text, damit „2,5“ und halbfertige Eingaben wie
// „2,“ tippbar bleiben. Beim Abschicken wird der Text zur Zahl. Ob die Zahl
// gültig ist (größer 0, ganze oder halbe Punkte, …), entscheidet Rust.

import type { Exam, ExamInput, ItemRef } from "../bindings";

export type ItemDraft = {
  name: string;
  description: string;
  max: string;
  /** Kann bei einzelnen Schülern entfallen (Notenschlüssel-Variante). */
  optional: boolean;
};
export type GroupDraft = { name: string; items: ItemDraft[] };
export type GradeDraft = { name: string; from: string };
/** Eine Notenschlüssel-Variante: entfallende optionale Punkte und ihre Matrix. */
export type VariantDraft = { omitted: ItemRef[]; grades: GradeDraft[] };

export type ExamDraft = {
  name: string;
  class_ids: string[];
  groups: GroupDraft[];
  grades: GradeDraft[];
  /** Ob zu jedem Prüfkriterium eine Begründung gepflegt wird. */
  with_notes: boolean;
  variants: VariantDraft[];
  /** Kennung des Fachs, "" = ohne Fach. */
  subject_id: string;
};

export function emptyItemDraft(): ItemDraft {
  return { name: "", description: "", max: "", optional: false };
}

/** Die üblichen Noten 1 bis 6. Nur die 6 beginnt von vornherein bei 0. */
const DEFAULT_GRADES = ["1", "2", "3", "4", "5", "6"];

export function emptyExamDraft(): ExamDraft {
  return {
    name: "",
    class_ids: [],
    groups: [{ name: "", items: [emptyItemDraft()] }],
    grades: DEFAULT_GRADES.map((name) => ({ name, from: name === "6" ? "0" : "" })),
    with_notes: false,
    variants: [],
    subject_id: "",
  };
}

/** Punkte für die Anzeige: `2.5` → `2,5`. */
export function formatPoints(points: number): string {
  return String(points).replace(".", ",");
}

/** Der Notendurchschnitt mit zwei Nachkommastellen und Komma („2,60“). Nur
 *  Darstellung — den Wert hat Rust gerundet. */
export function formatAverage(average: number): string {
  return average.toFixed(2).replace(".", ",");
}

export function draftFromExam(exam: Exam): ExamDraft {
  return {
    name: exam.name,
    class_ids: [...exam.class_ids],
    groups: exam.groups.map((g) => ({
      name: g.name,
      items: g.items.map((i) => ({
        name: i.name,
        description: i.description,
        max: formatPoints(i.max_points),
        optional: i.optional,
      })),
    })),
    // Rust liefert die Matrix aufsteigend nach „ab“; die Reihenfolge bleibt.
    grades: exam.grades.map((g) => ({ name: g.name, from: formatPoints(g.from_points) })),
    with_notes: exam.with_notes,
    subject_id: exam.subject_id ?? "",
    variants: exam.variants.map((v) => ({
      omitted: v.omitted.map((r) => ({ ...r })),
      grades: v.grades.map((g) => ({ name: g.name, from: formatPoints(g.from_points) })),
    })),
  };
}

/**
 * Text → Zahl. Was keine Zahl ist, wird -1: Rust lehnt das mit einer Meldung
 * am Feld ab. (`NaN` ginge als `null` über die Grenze und scheiterte dort an
 * der Deserialisierung, ohne dass jemand erführe, welches Feld gemeint ist.)
 */
export function parsePoints(text: string): number {
  const value = Number(text.trim().replace(",", "."));
  return text.trim() === "" || !Number.isFinite(value) ? -1 : value;
}

export function toExamInput(draft: ExamDraft): ExamInput {
  return {
    name: draft.name,
    class_ids: draft.class_ids,
    groups: draft.groups.map((g) => ({
      name: g.name,
      items: g.items.map((i) => ({
        name: i.name,
        description: i.description,
        max_points: parsePoints(i.max),
        optional: i.optional,
      })),
    })),
    grades: draft.grades.map((g) => ({ name: g.name, from_points: parsePoints(g.from) })),
    with_notes: draft.with_notes,
    subject_id: draft.subject_id === "" ? null : draft.subject_id,
    variants: draft.variants.map((v) => ({
      omitted: v.omitted,
      grades: v.grades.map((g) => ({ name: g.name, from_points: parsePoints(g.from) })),
    })),
  };
}

/** Eine neue Variante: die Notennamen der Hauptmatrix, „ab“ noch leer
 *  (bis auf die niedrigste Note, die bei 0 beginnt). */
export function emptyVariantDraft(draft: ExamDraft): VariantDraft {
  const lowest = draft.grades.findIndex((g) => parsePoints(g.from) === 0);
  return {
    omitted: [],
    grades: draft.grades.map((g, i) => ({ name: g.name, from: i === lowest ? "0" : "" })),
  };
}

/** Die optionalen Punkte des Entwurfs mit ihrer Stelle. */
export function optionalItems(draft: ExamDraft): { at: ItemRef; name: string }[] {
  return draft.groups.flatMap((g, group) =>
    g.items.flatMap((item, i) =>
      item.optional ? [{ at: { group, item: i }, name: item.name || `Punkt ${i + 1}` }] : [],
    ),
  );
}

export function sameRef(a: ItemRef, b: ItemRef): boolean {
  return a.group === b.group && a.item === b.item;
}

/**
 * Die Varianten nach einer Änderung am Schema nachziehen: Punkte werden über
 * ihre Stelle bezeichnet. `map` gibt die neue Stelle oder `null`, wenn der
 * Punkt nicht mehr da (oder nicht mehr optional) ist. Eine Variante, die dabei
 * leer wird, bleibt stehen — Rust meldet sie, und die Matrix geht nicht verloren.
 */
export function remapVariants(
  variants: VariantDraft[],
  map: (at: ItemRef) => ItemRef | null,
): VariantDraft[] {
  return variants.map((v) => ({
    ...v,
    omitted: v.omitted.flatMap((at) => {
      const next = map(at);
      return next ? [next] : [];
    }),
  }));
}

/** Entfernt einen Punkt aus dem Entwurf; die Varianten rücken nach. */
export function removeItem(draft: ExamDraft, gi: number, ii: number): ExamDraft {
  return {
    ...draft,
    groups: draft.groups.map((g, i) =>
      i === gi ? { ...g, items: g.items.filter((_, j) => j !== ii) } : g,
    ),
    variants: remapVariants(draft.variants, (at) => {
      if (at.group !== gi || at.item < ii) return at;
      return at.item === ii ? null : { group: gi, item: at.item - 1 };
    }),
  };
}

/** Entfernt eine Gruppe aus dem Entwurf; die Varianten rücken nach. */
export function removeGroup(draft: ExamDraft, gi: number): ExamDraft {
  return {
    ...draft,
    groups: draft.groups.filter((_, i) => i !== gi),
    variants: remapVariants(draft.variants, (at) => {
      if (at.group < gi) return at;
      return at.group === gi ? null : { group: at.group - 1, item: at.item };
    }),
  };
}

/** Markiert einen Punkt als optional oder nicht. Ein Punkt, der nicht mehr
 *  optional ist, verschwindet aus den Varianten. */
export function setOptional(
  draft: ExamDraft,
  gi: number,
  ii: number,
  optional: boolean,
): ExamDraft {
  return {
    ...draft,
    groups: draft.groups.map((g, i) =>
      i === gi
        ? { ...g, items: g.items.map((item, j) => (j === ii ? { ...item, optional } : item)) }
        : g,
    ),
    variants: optional
      ? draft.variants
      : remapVariants(draft.variants, (at) => (at.group === gi && at.item === ii ? null : at)),
  };
}

/** Wurde der Entwurf gegenüber dem gespeicherten Stand geändert? */
export function sameDraft(a: ExamDraft, b: ExamDraft): boolean {
  return JSON.stringify(a) === JSON.stringify(b);
}
