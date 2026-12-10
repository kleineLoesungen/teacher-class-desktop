import { describe, expect, it } from "vitest";
import type { Exam } from "../bindings";
import {
  draftFromExam,
  emptyExamDraft,
  formatAverage,
  formatPoints,
  parsePoints,
  removeGroup,
  removeItem,
  sameDraft,
  setOptional,
  toExamInput,
} from "./exam";

describe("Prüfungsentwurf", () => {
  it("beginnt mit den Noten 1 bis 6 und der 6 bei 0 Punkten", () => {
    const draft = emptyExamDraft();
    expect(draft.grades.map((g) => g.name)).toEqual(["1", "2", "3", "4", "5", "6"]);
    expect(draft.grades.filter((g) => g.from === "0").map((g) => g.name)).toEqual(["6"]);
  });

  it("liest Komma und Punkt als Dezimaltrenner", () => {
    expect(parsePoints("2,5")).toBe(2.5);
    expect(parsePoints(" 2.5 ")).toBe(2.5);
    expect(parsePoints("13")).toBe(13);
  });

  it("macht aus Unlesbarem -1, damit Rust es am Feld ablehnt", () => {
    for (const text of ["", "  ", "abc", "2,5,1"]) {
      expect(parsePoints(text)).toBe(-1);
    }
  });

  it("zeigt Punkte mit Komma", () => {
    expect(formatPoints(2.5)).toBe("2,5");
    expect(formatPoints(4)).toBe("4");
  });

  it("zeigt den Schnitt mit zwei Nachkommastellen und Komma", () => {
    expect(formatAverage(2.6)).toBe("2,60");
    expect(formatAverage(1)).toBe("1,00");
  });

  it("macht aus dem Gespeicherten und zurück denselben Entwurf", () => {
    const exam: Exam = {
      id: "e",
      name: "Test",
      class_ids: ["a"],
      groups: [
        {
          name: "G",
          items: [{ name: "a", description: "Rechenweg", max_points: 2.5, optional: true }],
          max_points: 2.5,
        },
      ],
      grades: [{ name: "1", from_points: 0, to_points: 2.5 }],
      max_points: 2.5,
      with_notes: true,
      variants: [
        {
          omitted: [{ group: 0, item: 0 }],
          label: "ohne a",
          max_points: 0,
          grades: [{ name: "1", from_points: 0, to_points: 0 }],
        },
      ],
      subject_id: "f1",
      archived: false,
      created_at: "2026-09-15T06:39:51Z",
    };
    const draft = draftFromExam(exam);
    expect(draft.groups[0]?.items[0]?.max).toBe("2,5");
    expect(draft.groups[0]?.items[0]?.description).toBe("Rechenweg");
    expect(toExamInput(draft)).toEqual({
      name: "Test",
      class_ids: ["a"],
      groups: [
        {
          name: "G",
          items: [{ name: "a", description: "Rechenweg", max_points: 2.5, optional: true }],
        },
      ],
      grades: [{ name: "1", from_points: 0 }],
      with_notes: true,
      variants: [{ omitted: [{ group: 0, item: 0 }], grades: [{ name: "1", from_points: 0 }] }],
      subject_id: "f1",
    });
    expect(toExamInput({ ...draft, subject_id: "" }).subject_id).toBeNull();
    expect(sameDraft(draft, draftFromExam(exam))).toBe(true);
    expect(sameDraft(draft, { ...draft, name: "anders" })).toBe(false);
  });

  describe("Varianten beim Ändern des Schemas", () => {
    function draftWithVariant() {
      const item = (name: string, optional: boolean) => ({
        name,
        description: "",
        max: "2",
        optional,
      });
      return {
        ...emptyExamDraft(),
        groups: [
          { name: "A", items: [item("a", false)] },
          { name: "B", items: [item("x", false), item("y", true), item("z", true)] },
        ],
        variants: [
          {
            omitted: [
              { group: 1, item: 1 },
              { group: 1, item: 2 },
            ],
            grades: [],
          },
        ],
      };
    }

    it("rücken nach, wenn ein Punkt davor entfernt wird", () => {
      const next = removeItem(draftWithVariant(), 1, 0);
      expect(next.variants[0]?.omitted).toEqual([
        { group: 1, item: 0 },
        { group: 1, item: 1 },
      ]);
    });

    it("verlieren einen entfernten Punkt, behalten aber ihre Matrix", () => {
      const next = removeItem(draftWithVariant(), 1, 1);
      expect(next.variants).toHaveLength(1);
      expect(next.variants[0]?.omitted).toEqual([{ group: 1, item: 1 }]);
    });

    it("rücken nach, wenn eine Gruppe davor entfernt wird", () => {
      const next = removeGroup(draftWithVariant(), 0);
      expect(next.variants[0]?.omitted).toEqual([
        { group: 0, item: 1 },
        { group: 0, item: 2 },
      ]);
    });

    it("verlieren einen Punkt, der nicht mehr optional ist", () => {
      const next = setOptional(draftWithVariant(), 1, 2, false);
      expect(next.groups[1]?.items[2]?.optional).toBe(false);
      expect(next.variants[0]?.omitted).toEqual([{ group: 1, item: 1 }]);
    });
  });
});
