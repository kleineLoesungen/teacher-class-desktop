// Eine Prüfung bearbeiten: Klassen, Prüfungsschema und Bewertungsmatrix.
//
// Zeichnet nur. Der Entwurf gehört App.tsx. Ob etwas gültig ist, entscheidet
// Rust — die Meldungen kommen von dort. Das gilt auch für die berechneten
// Werte: Höchstpunktzahlen und das „bis“ der Noten rechnet Rust. Sie kommen
// als Vorschau (`preview`) zum Entwurf und ziehen beim Tippen nach, ohne dass
// gespeichert werden muss. Fehlt ein Wert (noch nicht gerechnet), steht ein Strich.

import type { Class, ClassGradeKey, Preview, Subject } from "../bindings";
import {
  type ExamDraft,
  emptyItemDraft,
  emptyVariantDraft,
  formatAverage,
  formatPoints,
  optionalItems,
  removeGroup,
  removeItem,
  sameRef,
  setOptional,
  type VariantDraft,
} from "../lib/exam";
import { classLabel } from "../lib/format";
import { FieldMessage } from "./FieldMessage";

type Props = {
  draft: ExamDraft;
  /** Von Rust berechnete Werte des Entwurfs; `null`, solange keine da sind. */
  preview: Preview | null;
  /** Von Rust gezählte Notenverteilung je Klasse mit dem Entwurf der Matrix. */
  classKeys: ClassGradeKey[];
  classes: Class[];
  /** Zur Wahl stehende Fächer; angelegt werden sie unter „Vorschläge“. */
  subjects: Subject[];
  isNew: boolean;
  dirty: boolean;
  saving: boolean;
  fieldMessages: (field: string) => string[];
  onChange: (draft: ExamDraft) => void;
  onSave: () => void;
  /** Neue Prüfung abbrechen oder Änderungen an einer vorhandenen verwerfen. */
  onCancel: () => void;
  onDelete: () => void;
  /** Kopie ohne Bewertung anlegen und öffnen. */
  onDuplicate: () => void;
  /** Ob die Prüfung archiviert ist (bestimmt die Beschriftung des Knopfs). */
  archived: boolean;
  onArchive: () => void;
  onExport: () => void;
  onGrade: () => void;
};

function Messages({ id, messages }: { id: string; messages: string[] }) {
  if (messages.length === 0) return null;
  return (
    <div id={id} role="alert">
      {messages.map((m) => (
        <p key={m} className="field-message">
          {m}
        </p>
      ))}
    </div>
  );
}

export function ExamEditor(props: Props) {
  // Archivierte Klassen stehen nur zur Wahl, wenn die Prüfung sie schon hat.
  const classes = props.classes.filter((c) => !c.archived || props.draft.class_ids.includes(c.id));
  const { draft, preview, isNew, dirty, saving, fieldMessages, onChange } = props;
  const dash = "–";

  // Nur Klassen, in denen schon jemand eine Note hätte. Gezählt hat Rust.
  const distribution = props.classKeys.flatMap((key) => {
    const cls = props.classes.find((c) => c.id === key.class_id);
    return cls && key.key.graded > 0 ? [{ cls, key: key.key }] : [];
  });

  const nameError = fieldMessages("name")[0];
  const setGroup = (gi: number, group: ExamDraft["groups"][number]) =>
    onChange({ ...draft, groups: draft.groups.map((g, i) => (i === gi ? group : g)) });
  const setGrade = (ni: number, grade: ExamDraft["grades"][number]) =>
    onChange({ ...draft, grades: draft.grades.map((g, i) => (i === ni ? grade : g)) });
  const setVariant = (vi: number, variant: VariantDraft) =>
    onChange({ ...draft, variants: draft.variants.map((v, i) => (i === vi ? variant : v)) });
  const optional = optionalItems(draft);
  const toggleClass = (id: string, on: boolean) =>
    onChange({
      ...draft,
      class_ids: on ? [...draft.class_ids, id] : draft.class_ids.filter((c) => c !== id),
    });

  return (
    <section className="editor" aria-label="Prüfung">
      <header className="editor-head">
        <div className="field grow">
          <input
            className="title-input"
            aria-label="Name der Prüfung"
            placeholder="Name der Prüfung, z. B. Klassenarbeit 1"
            value={draft.name}
            aria-invalid={nameError ? true : undefined}
            aria-describedby={nameError ? "exam-name-error" : undefined}
            onChange={(e) => onChange({ ...draft, name: e.target.value })}
          />
          <FieldMessage id="exam-name-error" message={nameError} />
        </div>
        <div className="head-actions">
          {!isNew && (
            <>
              <button type="button" className="ghost" onClick={props.onArchive}>
                {props.archived ? "Aus dem Archiv holen" : "Archivieren"}
              </button>
              <button type="button" className="ghost" onClick={props.onDelete}>
                Prüfung löschen
              </button>
              <button type="button" className="ghost" onClick={props.onDuplicate}>
                Duplizieren
              </button>
              <button type="button" onClick={props.onGrade}>
                Bewerten
              </button>
              <button type="button" onClick={props.onExport}>
                Als Excel exportieren
              </button>
            </>
          )}
          {(isNew || dirty) && (
            <button type="button" className="ghost" disabled={saving} onClick={props.onCancel}>
              {isNew ? "Abbrechen" : "Änderungen verwerfen"}
            </button>
          )}
          <button
            type="button"
            className="primary"
            disabled={saving || (!dirty && !isNew)}
            onClick={props.onSave}
          >
            {saving ? "Speichert …" : "Speichern"}
          </button>
        </div>
      </header>

      <div className="class-body exam-body">
        <h2>Klassen</h2>
        {classes.length === 0 ? (
          <p className="muted">Lege zuerst Klassen an.</p>
        ) : (
          <fieldset className="check-list" aria-label="Klassen der Prüfung">
            {classes.map((c) => (
              <label key={c.id} className="check">
                <input
                  type="checkbox"
                  checked={draft.class_ids.includes(c.id)}
                  onChange={(e) => toggleClass(c.id, e.target.checked)}
                />
                {classLabel(c)}
              </label>
            ))}
          </fieldset>
        )}
        <Messages id="classes-error" messages={fieldMessages("classes")} />

        <h2>Fach</h2>
        <select
          className="subject-select"
          aria-label="Fach"
          value={draft.subject_id}
          onChange={(e) => onChange({ ...draft, subject_id: e.target.value })}
        >
          <option value="">Ohne Fach</option>
          {props.subjects.map((s) => (
            <option key={s.id} value={s.id}>
              {s.name}
            </option>
          ))}
        </select>
        <p className="muted hint">
          Beim Bewerten erscheinen die Vorschläge dieses Fachs und die ohne Fach. Neue Texte aus der
          Bewertung kommen mit diesem Fach in die Vorschläge. Fächer legst du unter „Vorschläge“ an.
        </p>
        <Messages id="subject-error" messages={fieldMessages("subject_id")} />

        <h2>Prüfungsschema</h2>
        <p className="muted hint">
          Gruppen mit Punkten. Ganze oder halbe Punkte, z. B. 2,5. Die Höchstpunktzahlen von Gruppe
          und Prüfung werden berechnet. Ein optionaler Punkt (z. B. Rechtschreibung) kann bei
          einzelnen Schülern entfallen; dafür gibt es unten eigene Bewertungsmatrizen.
        </p>
        {draft.groups.map((group, gi) => {
          const g = gi + 1;
          const sum = preview?.group_max_points[gi];
          return (
            // biome-ignore lint/suspicious/noArrayIndexKey: Gruppen haben keine Kennung, nur eine Stelle
            <div key={gi} className="group-card">
              <div className="row">
                <input
                  className="grow"
                  aria-label={`Gruppe ${g} Name`}
                  placeholder="Name der Gruppe, z. B. Aufgabe 1"
                  value={group.name}
                  onChange={(e) => setGroup(gi, { ...group, name: e.target.value })}
                />
                <span className="muted points-sum">
                  max. {sum !== undefined ? formatPoints(sum) : dash}
                </span>
                <button
                  type="button"
                  className="ghost"
                  aria-label={`Gruppe ${g} entfernen`}
                  onClick={() => onChange(removeGroup(draft, gi))}
                >
                  Entfernen
                </button>
              </div>
              {group.items.map((item, ii) => {
                const n = ii + 1;
                return (
                  // biome-ignore lint/suspicious/noArrayIndexKey: Punkte haben keine Kennung, nur eine Stelle
                  <div key={ii} className="row item-row">
                    <input
                      className="item-name"
                      aria-label={`Gruppe ${g} Punkt ${n} Name`}
                      placeholder="Punkt, z. B. 1a"
                      value={item.name}
                      onChange={(e) =>
                        setGroup(gi, {
                          ...group,
                          items: group.items.map((x, i) =>
                            i === ii ? { ...x, name: e.target.value } : x,
                          ),
                        })
                      }
                    />
                    <input
                      className="grow"
                      aria-label={`Gruppe ${g} Punkt ${n} Beschreibung`}
                      placeholder="Beschreibung (optional)"
                      value={item.description}
                      onChange={(e) =>
                        setGroup(gi, {
                          ...group,
                          items: group.items.map((x, i) =>
                            i === ii ? { ...x, description: e.target.value } : x,
                          ),
                        })
                      }
                    />
                    <input
                      className="points-input"
                      inputMode="decimal"
                      aria-label={`Gruppe ${g} Punkt ${n} Höchstpunkte`}
                      placeholder="Punkte"
                      value={item.max}
                      onChange={(e) =>
                        setGroup(gi, {
                          ...group,
                          items: group.items.map((x, i) =>
                            i === ii ? { ...x, max: e.target.value } : x,
                          ),
                        })
                      }
                    />
                    <label className="check" title="Kann bei einzelnen Schülern entfallen">
                      <input
                        type="checkbox"
                        aria-label={`Gruppe ${g} Punkt ${n} optional`}
                        checked={item.optional}
                        onChange={(e) => onChange(setOptional(draft, gi, ii, e.target.checked))}
                      />
                      optional
                    </label>
                    <button
                      type="button"
                      className="ghost"
                      aria-label={`Gruppe ${g} Punkt ${n} entfernen`}
                      onClick={() => onChange(removeItem(draft, gi, ii))}
                    >
                      Entfernen
                    </button>
                  </div>
                );
              })}
              <button
                type="button"
                className="ghost"
                aria-label={`Punkt zu Gruppe ${g} hinzufügen`}
                onClick={() =>
                  setGroup(gi, { ...group, items: [...group.items, emptyItemDraft()] })
                }
              >
                + Punkt
              </button>
            </div>
          );
        })}
        <div className="row">
          <button
            type="button"
            onClick={() =>
              onChange({
                ...draft,
                groups: [...draft.groups, { name: "", items: [emptyItemDraft()] }],
              })
            }
          >
            Gruppe hinzufügen
          </button>
          <span className="muted">
            Gesamtpunkte: {preview ? formatPoints(preview.max_points) : dash}
          </span>
        </div>
        <Messages id="groups-error" messages={fieldMessages("groups")} />

        <h2>Begründungen</h2>
        <label className="check">
          <input
            type="checkbox"
            checked={draft.with_notes}
            onChange={(e) => onChange({ ...draft, with_notes: e.target.checked })}
          />
          Zu jedem Prüfkriterium eine Begründung pflegen
        </label>
        <p className="muted hint">
          Begründungen stehen im PDF-Ausdruck einer Klasse (in der Bewertung), eine Seite pro
          Schüler. Die Excel-Datei enthält nur die Punkte.
        </p>

        <h2>Bewertungsmatrix</h2>
        <p className="muted hint">
          Je Note nur „ab“ (Punkte). „Bis“ wird berechnet; die niedrigste Note beginnt bei 0.
        </p>
        <table className="grade-table">
          <thead>
            <tr>
              <th scope="col">Note</th>
              <th scope="col">ab</th>
              <th scope="col">bis</th>
              <th scope="col">
                <span className="visually-hidden">Aktion</span>
              </th>
            </tr>
          </thead>
          <tbody>
            {draft.grades.map((grade, ni) => {
              const n = ni + 1;
              const to = preview?.grade_to_points[ni];
              return (
                // biome-ignore lint/suspicious/noArrayIndexKey: Noten haben keine Kennung, nur eine Stelle
                <tr key={ni}>
                  <td>
                    <input
                      aria-label={`Note ${n} Name`}
                      value={grade.name}
                      onChange={(e) => setGrade(ni, { ...grade, name: e.target.value })}
                    />
                  </td>
                  <td>
                    <input
                      className="points-input"
                      inputMode="decimal"
                      aria-label={`Note ${n} ab`}
                      value={grade.from}
                      onChange={(e) => setGrade(ni, { ...grade, from: e.target.value })}
                    />
                  </td>
                  <td className="muted">{to != null ? formatPoints(to) : dash}</td>
                  <td>
                    <button
                      type="button"
                      className="ghost"
                      aria-label={`Note ${n} entfernen`}
                      onClick={() =>
                        onChange({ ...draft, grades: draft.grades.filter((_, i) => i !== ni) })
                      }
                    >
                      Entfernen
                    </button>
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
        <div className="row">
          <button
            type="button"
            onClick={() =>
              onChange({ ...draft, grades: [...draft.grades, { name: "", from: "" }] })
            }
          >
            Note hinzufügen
          </button>
        </div>
        <Messages id="grades-error" messages={fieldMessages("grades")} />
        {distribution.length > 0 && (
          <section className="grade-spread muted" aria-label="Notenverteilung der Klassen">
            {distribution.map(({ cls, key }) => (
              <p key={cls.id}>
                {classLabel(cls)}:{" "}
                {key.counts
                  .filter((c) => c.count > 0)
                  .map((c) => `${c.grade} × ${c.count}`)
                  .join(" · ")}
                {key.average !== null && ` · Schnitt ${formatAverage(key.average)}`}
              </p>
            ))}
          </section>
        )}

        {(optional.length > 0 || draft.variants.length > 0) && (
          <>
            <h2>Bewertungsmatrizen ohne optionale Punkte</h2>
            <p className="muted hint">
              Je Kombination entfallender Punkte, die vorkommt, eine eigene Matrix. Welche gilt,
              wird in der Bewertung je Schüler gewählt; ohne Wahl zählen alle Punkte und die Matrix
              oben.
            </p>
            {draft.variants.map((variant, vi) => {
              const v = vi + 1;
              const pv = preview?.variants[vi];
              return (
                // biome-ignore lint/suspicious/noArrayIndexKey: Varianten haben keine Kennung, nur eine Stelle
                <section key={vi} className="group-card" aria-label={`Variante ${v}`}>
                  <div className="row">
                    <strong className="grow">
                      {pv?.label ? `Variante ${v}: ${pv.label}` : `Variante ${v}`}
                    </strong>
                    <span className="muted points-sum">
                      max. {pv ? formatPoints(pv.max_points) : dash}
                    </span>
                    <button
                      type="button"
                      className="ghost"
                      aria-label={`Variante ${v} entfernen`}
                      onClick={() =>
                        onChange({
                          ...draft,
                          variants: draft.variants.filter((_, i) => i !== vi),
                        })
                      }
                    >
                      Entfernen
                    </button>
                  </div>
                  <fieldset className="check-list" aria-label={`Variante ${v} entfällt`}>
                    <span className="muted">Entfällt:</span>
                    {optional.map(({ at, name }) => (
                      <label key={`${at.group}:${at.item}`} className="check">
                        <input
                          type="checkbox"
                          checked={variant.omitted.some((r) => sameRef(r, at))}
                          onChange={(e) =>
                            setVariant(vi, {
                              ...variant,
                              omitted: e.target.checked
                                ? [...variant.omitted, at]
                                : variant.omitted.filter((r) => !sameRef(r, at)),
                            })
                          }
                        />
                        {name}
                      </label>
                    ))}
                  </fieldset>
                  <table className="grade-table">
                    <thead>
                      <tr>
                        <th scope="col">Note</th>
                        <th scope="col">ab</th>
                        <th scope="col">bis</th>
                        <th scope="col">
                          <span className="visually-hidden">Aktion</span>
                        </th>
                      </tr>
                    </thead>
                    <tbody>
                      {variant.grades.map((grade, ni) => {
                        const n = ni + 1;
                        const to = pv?.grade_to_points[ni];
                        const setRow = (next: typeof grade) =>
                          setVariant(vi, {
                            ...variant,
                            grades: variant.grades.map((x, i) => (i === ni ? next : x)),
                          });
                        return (
                          // biome-ignore lint/suspicious/noArrayIndexKey: Noten haben keine Kennung, nur eine Stelle
                          <tr key={ni}>
                            <td>
                              <input
                                aria-label={`Variante ${v} Note ${n} Name`}
                                value={grade.name}
                                onChange={(e) => setRow({ ...grade, name: e.target.value })}
                              />
                            </td>
                            <td>
                              <input
                                className="points-input"
                                inputMode="decimal"
                                aria-label={`Variante ${v} Note ${n} ab`}
                                value={grade.from}
                                onChange={(e) => setRow({ ...grade, from: e.target.value })}
                              />
                            </td>
                            <td className="muted">{to != null ? formatPoints(to) : dash}</td>
                            <td>
                              <button
                                type="button"
                                className="ghost"
                                aria-label={`Variante ${v} Note ${n} entfernen`}
                                onClick={() =>
                                  setVariant(vi, {
                                    ...variant,
                                    grades: variant.grades.filter((_, i) => i !== ni),
                                  })
                                }
                              >
                                Entfernen
                              </button>
                            </td>
                          </tr>
                        );
                      })}
                    </tbody>
                  </table>
                  <button
                    type="button"
                    className="ghost"
                    aria-label={`Note zu Variante ${v} hinzufügen`}
                    onClick={() =>
                      setVariant(vi, {
                        ...variant,
                        grades: [...variant.grades, { name: "", from: "" }],
                      })
                    }
                  >
                    + Note
                  </button>
                </section>
              );
            })}
            <div className="row">
              <button
                type="button"
                disabled={optional.length === 0}
                onClick={() =>
                  onChange({ ...draft, variants: [...draft.variants, emptyVariantDraft(draft)] })
                }
              >
                Variante hinzufügen
              </button>
            </div>
            <Messages id="variants-error" messages={fieldMessages("variants")} />
          </>
        )}

        {!isNew && (
          <p className="muted hint">
            Der Excel-Export enthält das Blatt „Bewertung“ und ein Blatt je Klasse, jeweils mit den
            in der App eingetragenen Punkten{draft.with_notes ? " und Begründungen" : ""}.
          </p>
        )}
      </div>
    </section>
  );
}
