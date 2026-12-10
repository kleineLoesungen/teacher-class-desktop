//! Prüfungen: Prüfungsschema und Bewertungsmatrix.
//!
//! * **Schema:** Gruppen mit Namen; darin Punkte (Aufgaben) mit Namen und
//!   größter Punktzahl. Die Höchstpunktzahl einer Gruppe und der Prüfung
//!   werden berechnet, nicht eingegeben.
//! * **Bewertungsmatrix:** Noten mit einem „ab“ (Punkte). Das „bis“ wird
//!   berechnet: eine halbe Punktstufe unter dem „ab“ der nächsthöheren Note,
//!   bei der höchsten Note die Gesamtpunktzahl. Dadurch gibt es weder Lücken
//!   noch Überschneidungen. Die niedrigste Note beginnt bei 0.
//!
//! Punkte sind ganze oder halbe Zahlen. Gespeichert werden Halbpunkte als
//! ganze Zahl (2,5 → 5), damit nichts rundet.
//!
//! Jeder Punkt (jedes Prüfkriterium) kann eine Beschreibung tragen. Ist
//! `with_notes` gesetzt, wird zu jedem Punkt auch eine Begründung gepflegt
//! (siehe [`crate::grading`]).
//!
//! * **Optionale Punkte und Varianten:** Ein Punkt kann `optional` sein, also
//!   bei einzelnen Schülern entfallen (z. B. Rechtschreibung). Eine
//!   **Variante** ist eine Kombination entfallender optionaler Punkte mit
//!   eigener Bewertungsmatrix, für dieselben Regeln wie die Hauptmatrix, nur
//!   mit der kleineren Gesamtpunktzahl. Dass alle Punkte zählen, ist die
//!   Hauptmatrix (`grades`). Eine Kombination ohne Variante gibt es nicht: Ein
//!   Schüler bekommt eine der angelegten Varianten ([`crate::grading::set_variant`]).
//!   Punkte sind wie in der Bewertung über ihre **Stelle** bezeichnet ([`ItemRef`]).
//!
//! Eine Prüfung wird immer als Ganzes angelegt oder ersetzt (`ExamInput`);
//! es gibt keine einzelnen Änderungen an Gruppen oder Noten. [`duplicate`]
//! legt eine Kopie ohne Bewertung an, die sich ihre Vorlage merkt.

use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use ts_rs::TS;
use uuid::Uuid;

use crate::error::{Error, Result, Validator};
use crate::{class, ids, timestamp};

pub const NAME_MAX: usize = 100;
/// Größte Punktzahl eines einzelnen Punktes.
pub const POINTS_MAX: f64 = 1000.0;
/// Längste Beschreibung eines Prüfkriteriums.
pub const DESCRIPTION_MAX: usize = 500;

/// Angehängt an den Namen einer Kopie; der Name bleibt in [`NAME_MAX`].
const COPY_SUFFIX: &str = " (Kopie)";

// --- Ausgabe ---------------------------------------------------------------

/// Die Stelle eines Punktes im Schema: Gruppe und Punkt, beide nullbasiert.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
pub struct ItemRef {
    pub group: u32,
    pub item: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct Item {
    pub name: String,
    /// Optional, leer = keine.
    pub description: String,
    pub max_points: f64,
    /// Kann bei einzelnen Schülern entfallen (siehe Moduldoku).
    pub optional: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct Group {
    pub name: String,
    pub items: Vec<Item>,
    /// Summe der Punkte der Gruppe. Berechnet.
    pub max_points: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct Grade {
    pub name: String,
    pub from_points: f64,
    /// Berechnet, siehe Moduldoku.
    pub to_points: f64,
}

/// Eine Notenschlüssel-Variante: welche optionalen Punkte entfallen, und die
/// Matrix dazu.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct Variant {
    /// Die entfallenden Punkte, aufsteigend. Nie leer.
    pub omitted: Vec<ItemRef>,
    /// Zum Anzeigen, z. B. „ohne Rechtschreibung“. Berechnet.
    pub label: String,
    /// Gesamtpunktzahl ohne die entfallenden Punkte. Berechnet.
    pub max_points: f64,
    /// Aufsteigend nach „ab“, „bis“ berechnet wie in der Hauptmatrix.
    pub grades: Vec<Grade>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct Exam {
    pub id: Uuid,
    pub name: String,
    pub class_ids: Vec<Uuid>,
    pub groups: Vec<Group>,
    /// Aufsteigend nach „ab“: die schlechteste Note zuerst.
    pub grades: Vec<Grade>,
    /// Gesamtpunktzahl. Berechnet.
    pub max_points: f64,
    /// Ob zu jedem Prüfkriterium eine Begründung gepflegt wird.
    pub with_notes: bool,
    /// Notenschlüssel-Varianten; leer, wenn immer alle Punkte zählen.
    pub variants: Vec<Variant>,
    /// Das Fach ([`crate::subject`]); bestimmt die Vorschläge beim Bewerten.
    pub subject_id: Option<Uuid>,
    /// Archivierte Prüfungen blendet die Oberfläche aus; gelöscht sind sie nicht.
    pub archived: bool,
    #[serde(with = "crate::timestamp::serde_rfc3339")]
    #[ts(type = "string")]
    pub created_at: OffsetDateTime,
}

// --- Eingabe ---------------------------------------------------------------

#[derive(Debug, Clone, Default, Deserialize, TS)]
pub struct ItemInput {
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub max_points: f64,
    #[serde(default)]
    pub optional: bool,
}

#[derive(Debug, Clone, Default, Deserialize, TS)]
pub struct GroupInput {
    pub name: String,
    pub items: Vec<ItemInput>,
}

#[derive(Debug, Clone, Default, Deserialize, TS)]
pub struct GradeInput {
    pub name: String,
    pub from_points: f64,
}

/// Eine Variante, ungeprüft. Die Stellen beziehen sich auf `groups` derselben
/// Eingabe.
#[derive(Debug, Clone, Default, Deserialize, TS)]
pub struct VariantInput {
    pub omitted: Vec<ItemRef>,
    pub grades: Vec<GradeInput>,
}

/// Was von außen hereinkommt — ungeprüft.
#[derive(Debug, Clone, Default, Deserialize, TS)]
pub struct ExamInput {
    pub name: String,
    pub class_ids: Vec<Uuid>,
    pub groups: Vec<GroupInput>,
    pub grades: Vec<GradeInput>,
    /// Ob zu jedem Prüfkriterium eine Begründung gepflegt wird.
    #[serde(default)]
    pub with_notes: bool,
    #[serde(default)]
    pub variants: Vec<VariantInput>,
    /// Das Fach; leer = ohne Fach.
    #[serde(default)]
    pub subject_id: Option<Uuid>,
}

impl Exam {
    /// Die gespeicherte Prüfung wieder als Eingabe, z. B. für eine Kopie.
    pub fn to_input(&self) -> ExamInput {
        let grades = |list: &[Grade]| {
            list.iter()
                .map(|g| GradeInput {
                    name: g.name.clone(),
                    from_points: g.from_points,
                })
                .collect()
        };
        ExamInput {
            name: self.name.clone(),
            class_ids: self.class_ids.clone(),
            groups: self
                .groups
                .iter()
                .map(|g| GroupInput {
                    name: g.name.clone(),
                    items: g
                        .items
                        .iter()
                        .map(|i| ItemInput {
                            name: i.name.clone(),
                            description: i.description.clone(),
                            max_points: i.max_points,
                            optional: i.optional,
                        })
                        .collect(),
                })
                .collect(),
            grades: grades(&self.grades),
            with_notes: self.with_notes,
            subject_id: self.subject_id,
            variants: self
                .variants
                .iter()
                .map(|v| VariantInput {
                    omitted: v.omitted.clone(),
                    grades: grades(&v.grades),
                })
                .collect(),
        }
    }

    /// Die Variante zu dieser Kombination entfallender Punkte (aufsteigend).
    pub fn variant_index(&self, omitted: &[ItemRef]) -> Option<usize> {
        self.variants.iter().position(|v| v.omitted == omitted)
    }

    /// Ob der Punkt an dieser Stelle optional ist.
    pub fn is_optional(&self, at: ItemRef) -> bool {
        self.groups
            .get(at.group as usize)
            .and_then(|g| g.items.get(at.item as usize))
            .is_some_and(|i| i.optional)
    }
}

/// Die Kombination als Text, wie sie in der Datenbank steht: „0:2,1:0“.
pub(crate) fn omitted_key(refs: &[ItemRef]) -> String {
    refs.iter()
        .map(|r| format!("{}:{}", r.group, r.item))
        .collect::<Vec<_>>()
        .join(",")
}

/// Umkehrung von [`omitted_key`]; Unlesbares wird übergangen.
pub(crate) fn parse_omitted(text: &str) -> Vec<ItemRef> {
    let mut refs: Vec<ItemRef> = text
        .split(',')
        .filter_map(|part| {
            let (g, i) = part.split_once(':')?;
            Some(ItemRef {
                group: g.trim().parse().ok()?,
                item: i.trim().parse().ok()?,
            })
        })
        .collect();
    refs.sort();
    refs.dedup();
    refs
}

/// „ohne Rechtschreibung, Zusatz“ aus (Gruppenname, Punktnamen) je Gruppe.
/// Tragen zwei Punkte der Prüfung denselben Namen, steht der Gruppenname davor.
fn variant_label(groups: &[(&str, Vec<&str>)], omitted: &[ItemRef]) -> String {
    let parts: Vec<String> = omitted
        .iter()
        .filter_map(|r| {
            let (group, items) = groups.get(r.group as usize)?;
            let item = *items.get(r.item as usize)?;
            let same = groups
                .iter()
                .flat_map(|(_, items)| items)
                .filter(|n| **n == item)
                .count();
            Some(if same > 1 {
                format!("{group} {item}")
            } else {
                item.to_string()
            })
        })
        .collect();
    format!("ohne {}", parts.join(", "))
}

/// Halbpunkte als ganze Zahl, falls `points` ein Vielfaches von 0,5 ist.
pub(crate) fn to_half(points: f64) -> Option<i64> {
    if !points.is_finite() {
        return None;
    }
    let doubled = points * 2.0;
    (doubled.fract() == 0.0 && doubled.abs() < 1e9).then_some(doubled as i64)
}

pub(crate) fn from_half(half: i64) -> f64 {
    half as f64 / 2.0
}

/// Eine Matrix: Notenname und „ab“ in Halbpunkten.
type CleanGrades = Vec<(String, i64)>;

/// Geprüft und in Halbpunkten.
struct Clean {
    name: String,
    class_ids: Vec<Uuid>,
    with_notes: bool,
    subject_id: Option<Uuid>,
    groups: Vec<(String, Vec<CleanItem>)>,
    /// Aufsteigend nach `from_half`.
    grades: Vec<(String, i64)>,
    /// Entfallende Punkte (aufsteigend) und Matrix je Variante.
    variants: Vec<(Vec<ItemRef>, CleanGrades)>,
}

struct CleanItem {
    name: String,
    description: String,
    half: i64,
    optional: bool,
}

/// Prüft eine Bewertungsmatrix gegen die Gesamtpunktzahl `total` (`None`, wenn
/// das Schema fehlerhaft ist). `prefix` steht vor jeder Meldung, z. B. der Name
/// der Variante. Aufsteigend nach „ab“.
fn clean_grades(
    v: &mut Validator,
    field: &'static str,
    prefix: &str,
    input: Vec<GradeInput>,
    total: Option<i64>,
) -> Vec<(String, i64)> {
    v.require(
        !input.is_empty(),
        field,
        format!("{prefix}mindestens eine Note nötig"),
    );
    let mut grades: Vec<(String, i64)> = Vec::new();
    for (n, grade) in input.into_iter().enumerate() {
        let gname = grade.name.trim().to_string();
        let pos = n + 1;
        v.require(
            !gname.is_empty(),
            field,
            format!("{prefix}Note {pos}: Name darf nicht leer sein"),
        );
        match to_half(grade.from_points) {
            Some(h) if h >= 0 => {
                if let Some(total) = total
                    && h > total
                {
                    v.add(
                        field,
                        format!(
                            "{prefix}Note „{gname}“: ab {} liegt über der Gesamtpunktzahl {}",
                            from_half(h),
                            from_half(total)
                        ),
                    );
                }
                grades.push((gname, h));
            }
            _ => v.add(
                field,
                format!(
                    "{prefix}Note „{gname}“: „ab“ muss 0 oder mehr sein, in ganzen oder halben \
                     Punkten"
                ),
            ),
        }
    }
    grades.sort_by_key(|g| g.1);
    for pair in grades.windows(2) {
        v.require(
            pair[0].1 != pair[1].1,
            field,
            format!(
                "{prefix}„{}“ und „{}“ beginnen beide bei {} Punkten",
                pair[0].0,
                pair[1].0,
                from_half(pair[0].1)
            ),
        );
    }
    v.require(
        grades.first().is_none_or(|g| g.1 == 0),
        field,
        format!("{prefix}die niedrigste Note muss bei 0 Punkten beginnen"),
    );
    grades
}

impl ExamInput {
    fn clean(self) -> Result<Clean> {
        let name = self.name.trim().to_string();
        let mut v = Validator::new();
        v.require(!name.is_empty(), "name", "darf nicht leer sein");
        v.require(
            name.chars().count() <= NAME_MAX,
            "name",
            format!("darf höchstens {NAME_MAX} Zeichen lang sein"),
        );

        let mut class_ids = self.class_ids;
        class_ids.dedup();
        let mut seen = std::collections::HashSet::new();
        class_ids.retain(|id| seen.insert(*id));
        v.require(
            !class_ids.is_empty(),
            "classes",
            "mindestens eine Klasse wählen",
        );

        v.require(
            !self.groups.is_empty(),
            "groups",
            "mindestens eine Gruppe nötig",
        );
        let mut groups = Vec::new();
        let mut total: i64 = 0;
        let errors_before = v.count();
        for (gi, group) in self.groups.into_iter().enumerate() {
            let gname = group.name.trim().to_string();
            let g = gi + 1;
            v.require(
                !gname.is_empty(),
                "groups",
                format!("Gruppe {g}: Name darf nicht leer sein"),
            );
            v.require(
                !group.items.is_empty(),
                "groups",
                format!("Gruppe {g}: mindestens ein Punkt nötig"),
            );
            let mut items = Vec::new();
            for (ii, item) in group.items.into_iter().enumerate() {
                let iname = item.name.trim().to_string();
                let i = ii + 1;
                v.require(
                    !iname.is_empty(),
                    "groups",
                    format!("Gruppe {g}, Punkt {i}: Name darf nicht leer sein"),
                );
                v.require(
                    iname.chars().count() <= NAME_MAX,
                    "groups",
                    format!(
                        "Gruppe {g}, Punkt {i}: Name darf höchstens {NAME_MAX} Zeichen lang sein"
                    ),
                );
                let description = item.description.trim().to_string();
                v.require(
                    description.chars().count() <= DESCRIPTION_MAX,
                    "groups",
                    format!(
                        "Gruppe {g}, Punkt {i}: Beschreibung darf höchstens {DESCRIPTION_MAX} \
                         Zeichen lang sein"
                    ),
                );
                match to_half(item.max_points) {
                    Some(h) if h > 0 && item.max_points <= POINTS_MAX => {
                        total += h;
                        items.push(CleanItem {
                            name: iname,
                            description,
                            half: h,
                            optional: item.optional,
                        });
                    }
                    _ => v.add(
                        "groups",
                        format!(
                            "Gruppe {g}, Punkt {i}: Höchstpunktzahl muss größer als 0 und \
                             höchstens {POINTS_MAX} sein, in ganzen oder halben Punkten"
                        ),
                    ),
                }
            }
            groups.push((gname, items));
        }

        // Ist das Schema fehlerhaft, stimmt die Gesamtpunktzahl nicht — dann
        // wäre „ab liegt darüber“ ein Folgefehler, den niemand versteht.
        let schema_ok = v.count() == errors_before;
        let grades = clean_grades(
            &mut v,
            "grades",
            "",
            self.grades,
            schema_ok.then_some(total),
        );

        let names: Vec<(&str, Vec<&str>)> = groups
            .iter()
            .map(|(g, items)| {
                (
                    g.as_str(),
                    items.iter().map(|i| i.name.as_str()).collect::<Vec<_>>(),
                )
            })
            .collect();
        let mut variants: Vec<(Vec<ItemRef>, CleanGrades)> = Vec::new();
        for (n, variant) in self.variants.into_iter().enumerate() {
            let mut omitted = variant.omitted;
            omitted.sort();
            omitted.dedup();
            let label = variant_label(&names, &omitted);
            let prefix = format!("Variante {} ({label}): ", n + 1);
            v.require(
                !omitted.is_empty(),
                "variants",
                format!(
                    "Variante {}: mindestens einen optionalen Punkt weglassen",
                    n + 1
                ),
            );
            let mut cut: i64 = 0;
            for r in &omitted {
                let item = groups
                    .get(r.group as usize)
                    .and_then(|(_, items)| items.get(r.item as usize));
                match item {
                    Some(item) if item.optional => cut += item.half,
                    _ => v.add(
                        "variants",
                        format!(
                            "{prefix}Gruppe {}, Punkt {} ist kein optionaler Punkt",
                            r.group as u64 + 1,
                            r.item as u64 + 1
                        ),
                    ),
                }
            }
            v.require(
                variants.iter().all(|(other, _)| *other != omitted),
                "variants",
                format!("{prefix}diese Kombination gibt es schon"),
            );
            let grades = clean_grades(
                &mut v,
                "variants",
                &prefix,
                variant.grades,
                schema_ok.then_some(total - cut),
            );
            variants.push((omitted, grades));
        }
        v.finish()?;

        Ok(Clean {
            name,
            class_ids,
            with_notes: self.with_notes,
            subject_id: self.subject_id,
            groups,
            grades,
            variants,
        })
    }
}

// --- Vorschau --------------------------------------------------------------

/// Die berechneten Werte eines noch nicht gespeicherten Entwurfs.
///
/// Anders als [`create`] lehnt die Vorschau nichts ab: Unlesbares oder
/// Ungültiges ergibt `None` an genau dieser Stelle, alles Übrige wird
/// trotzdem gerechnet. Geschrieben wird nichts.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct Preview {
    /// Je Gruppe (in der Reihenfolge der Eingabe): Summe der gültigen Punkte.
    pub group_max_points: Vec<f64>,
    /// Summe aller gültigen Punkte.
    pub max_points: f64,
    /// Je Note (in der Reihenfolge der Eingabe): das „bis“, oder `None`, wenn
    /// das „ab“ ungültig ist oder eine andere Note bei demselben „ab“ beginnt.
    pub grade_to_points: Vec<Option<f64>>,
    /// Je Variante (in der Reihenfolge der Eingabe).
    pub variants: Vec<VariantPreview>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct VariantPreview {
    /// „ohne Rechtschreibung“; leer, solange kein Punkt weggelassen ist.
    pub label: String,
    /// Gesamtpunktzahl ohne die weggelassenen Punkte.
    pub max_points: f64,
    /// Wie [`Preview::grade_to_points`], gegen `max_points`.
    pub grade_to_points: Vec<Option<f64>>,
}

/// Gültige Halbpunkte eines Punktes der Eingabe, sonst `None`.
fn input_half(item: &ItemInput) -> Option<i64> {
    to_half(item.max_points).filter(|h| *h > 0 && item.max_points <= POINTS_MAX)
}

/// Das „bis“ je Note, wie in [`Preview::grade_to_points`] beschrieben.
fn preview_to_points(grades: &[GradeInput], total: i64) -> Vec<Option<f64>> {
    let froms: Vec<Option<i64>> = grades
        .iter()
        .map(|g| to_half(g.from_points).filter(|h| *h >= 0))
        .collect();
    froms
        .iter()
        .map(|from| {
            let from = (*from)?;
            let same = froms.iter().flatten().filter(|o| **o == from).count();
            if same > 1 {
                return None;
            }
            let next = froms.iter().flatten().filter(|o| **o > from).min();
            Some(from_half(next.map_or(total, |n| n - 1)))
        })
        .collect()
}

/// Rechnet den Entwurf durch, ohne ihn zu prüfen oder zu speichern.
pub fn preview(input: &ExamInput) -> Preview {
    let mut total: i64 = 0;
    let group_max_points = input
        .groups
        .iter()
        .map(|g| {
            let sum: i64 = g.items.iter().filter_map(input_half).sum();
            total += sum;
            from_half(sum)
        })
        .collect();

    let names: Vec<(&str, Vec<&str>)> = input
        .groups
        .iter()
        .map(|g| {
            (
                g.name.trim(),
                g.items.iter().map(|i| i.name.trim()).collect::<Vec<_>>(),
            )
        })
        .collect();
    let variants = input
        .variants
        .iter()
        .map(|variant| {
            let mut omitted = variant.omitted.clone();
            omitted.sort();
            omitted.dedup();
            let cut: i64 = omitted
                .iter()
                .filter_map(|r| {
                    input
                        .groups
                        .get(r.group as usize)?
                        .items
                        .get(r.item as usize)
                })
                .filter_map(input_half)
                .sum();
            VariantPreview {
                label: if omitted.is_empty() {
                    String::new()
                } else {
                    variant_label(&names, &omitted)
                },
                max_points: from_half(total - cut),
                grade_to_points: preview_to_points(&variant.grades, total - cut),
            }
        })
        .collect();

    Preview {
        group_max_points,
        max_points: from_half(total),
        grade_to_points: preview_to_points(&input.grades, total),
        variants,
    }
}

// --- Lesen -----------------------------------------------------------------

/// Neueste Prüfung zuerst.
pub fn list(conn: &Connection) -> Result<Vec<Exam>> {
    let mut stmt = conn.prepare("SELECT id FROM exams ORDER BY created_at DESC, id DESC")?;
    let ids: Vec<String> = stmt
        .query_map([], |r| r.get(0))?
        .collect::<std::result::Result<_, _>>()?;
    ids.iter().map(|id| get(conn, ids::parse(id)?)).collect()
}

pub fn get(conn: &Connection, id: Uuid) -> Result<Exam> {
    type Head = (String, String, bool, bool, Option<String>);
    let (name, created_at, with_notes, archived, subject): Head = conn
        .query_row(
            "SELECT name, created_at, with_notes, archived, subject_id FROM exams WHERE id = ?1",
            [id.to_string()],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .optional()?
        .ok_or(Error::NotFound)?;

    let class_ids = {
        let mut stmt = conn.prepare(
            "SELECT c.id FROM exam_classes e JOIN classes c ON c.id = e.class_id \
             WHERE e.exam_id = ?1 ORDER BY c.year DESC, c.name COLLATE NOCASE",
        )?;
        let rows: Vec<String> = stmt
            .query_map([id.to_string()], |r| r.get(0))?
            .collect::<std::result::Result<_, _>>()?;
        rows.iter()
            .map(|s| ids::parse(s))
            .collect::<Result<Vec<_>>>()?
    };

    let mut groups = Vec::new();
    let mut total: i64 = 0;
    {
        let mut gstmt =
            conn.prepare("SELECT id, name FROM exam_groups WHERE exam_id = ?1 ORDER BY position")?;
        let group_rows: Vec<(i64, String)> = gstmt
            .query_map([id.to_string()], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<std::result::Result<_, _>>()?;
        let mut istmt = conn.prepare(
            "SELECT name, description, max_half, optional FROM exam_items WHERE group_id = ?1 \
             ORDER BY position",
        )?;
        for (gid, gname) in group_rows {
            let items: Vec<(String, String, i64, bool)> = istmt
                .query_map([gid], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
                .collect::<std::result::Result<_, _>>()?;
            let sum: i64 = items.iter().map(|i| i.2).sum();
            total += sum;
            groups.push(Group {
                name: gname,
                items: items
                    .into_iter()
                    .map(|(name, description, h, optional)| Item {
                        name,
                        description,
                        max_points: from_half(h),
                        optional,
                    })
                    .collect(),
                max_points: from_half(sum),
            });
        }
    }

    let grade_rows: Vec<(String, i64)> = {
        let mut stmt = conn.prepare(
            "SELECT name, from_half FROM exam_grades WHERE exam_id = ?1 ORDER BY from_half",
        )?;
        stmt.query_map([id.to_string()], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<std::result::Result<_, _>>()?
    };
    let grades = matrix(&grade_rows, total);

    let variants = {
        let mut vstmt = conn.prepare(
            "SELECT position, omitted FROM exam_variants WHERE exam_id = ?1 ORDER BY position",
        )?;
        let rows: Vec<(i64, String)> = vstmt
            .query_map([id.to_string()], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<std::result::Result<_, _>>()?;
        let mut gstmt = conn.prepare(
            "SELECT name, from_half FROM exam_variant_grades \
             WHERE exam_id = ?1 AND position = ?2 ORDER BY from_half",
        )?;
        let names: Vec<(&str, Vec<&str>)> = groups
            .iter()
            .map(|g| {
                (
                    g.name.as_str(),
                    g.items.iter().map(|i| i.name.as_str()).collect::<Vec<_>>(),
                )
            })
            .collect();
        let mut variants = Vec::new();
        for (position, key) in rows {
            let omitted = parse_omitted(&key);
            let cut: i64 = omitted
                .iter()
                .filter_map(|r| groups.get(r.group as usize)?.items.get(r.item as usize))
                .filter_map(|i| to_half(i.max_points))
                .sum();
            let rows: Vec<(String, i64)> = gstmt
                .query_map(rusqlite::params![id.to_string(), position], |r| {
                    Ok((r.get(0)?, r.get(1)?))
                })?
                .collect::<std::result::Result<_, _>>()?;
            variants.push(Variant {
                label: variant_label(&names, &omitted),
                omitted,
                max_points: from_half(total - cut),
                grades: matrix(&rows, total - cut),
            });
        }
        variants
    };

    Ok(Exam {
        id,
        name,
        class_ids,
        groups,
        grades,
        max_points: from_half(total),
        with_notes,
        variants,
        subject_id: subject.as_deref().map(ids::parse).transpose()?,
        archived,
        created_at: timestamp::from_text(&created_at)?,
    })
}

/// Die Matrix aus (Name, „ab“ in Halbpunkten), aufsteigend; „bis“ ist eine
/// halbe Punktstufe unter dem „ab“ der nächsten Note, oben `total`.
fn matrix(rows: &[(String, i64)], total: i64) -> Vec<Grade> {
    rows.iter()
        .enumerate()
        .map(|(i, (name, from))| Grade {
            name: name.clone(),
            from_points: from_half(*from),
            to_points: from_half(rows.get(i + 1).map_or(total, |next| next.1 - 1)),
        })
        .collect()
}

// --- Schreiben -------------------------------------------------------------

pub fn create(conn: &Connection, input: ExamInput) -> Result<Exam> {
    insert(conn, input, None)
}

/// Legt eine Kopie der Prüfung an: Schema, Matrizen, Varianten, Klassen und
/// Begründungs-Einstellung und Fach, nicht aber die Bewertung. Der Name bekommt
/// „ (Kopie)“. Die Kopie merkt sich ihre Vorlage (`source_id`). Die Texte der
/// Vorlage stehen in der zentralen Vorschlagsliste ([`crate::suggestion`]) und
/// erscheinen deshalb auch beim Bewerten der Kopie.
pub fn duplicate(conn: &Connection, id: Uuid) -> Result<Exam> {
    let source = get(conn, id)?;
    let mut input = source.to_input();
    let keep = NAME_MAX - COPY_SUFFIX.chars().count();
    input.name = format!(
        "{}{COPY_SUFFIX}",
        source
            .name
            .chars()
            .take(keep)
            .collect::<String>()
            .trim_end()
    );
    insert(conn, input, Some(id))
}

fn insert(conn: &Connection, input: ExamInput, source: Option<Uuid>) -> Result<Exam> {
    let clean = input.clean()?;
    check_classes(conn, &clean)?;
    let id = Uuid::now_v7();
    let tx = conn.unchecked_transaction()?;
    tx.execute(
        "INSERT INTO exams (id, name, with_notes, source_id, subject_id, created_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        rusqlite::params![
            id.to_string(),
            clean.name,
            clean.with_notes,
            source.map(|s| s.to_string()),
            clean.subject_id.map(|s| s.to_string()),
            timestamp::to_text(timestamp::now())
        ],
    )?;
    write_children(&tx, id, &clean)?;
    tx.commit()?;
    tracing::debug!(%id, "Prüfung angelegt");
    get(conn, id)
}

/// Ersetzt Name, Klassen, Schema und Matrix der Prüfung.
pub fn update(conn: &Connection, id: Uuid, input: ExamInput) -> Result<Exam> {
    let clean = input.clean()?;
    get(conn, id)?;
    check_classes(conn, &clean)?;
    let tx = conn.unchecked_transaction()?;
    tx.execute(
        "UPDATE exams SET name = ?2, with_notes = ?3, subject_id = ?4 WHERE id = ?1",
        rusqlite::params![
            id.to_string(),
            clean.name,
            clean.with_notes,
            clean.subject_id.map(|s| s.to_string())
        ],
    )?;
    // Gruppen löschen die Punkte mit (ON DELETE CASCADE).
    // Varianten löschen ihre Matrizen mit.
    for table in [
        "exam_classes",
        "exam_groups",
        "exam_grades",
        "exam_variants",
    ] {
        tx.execute(
            &format!("DELETE FROM {table} WHERE exam_id = ?1"),
            [id.to_string()],
        )?;
    }
    write_children(&tx, id, &clean)?;
    // Bereits eingetragene Bewertungen bleiben, soweit sie noch passen.
    crate::grading::prune(&tx, id)?;
    tx.commit()?;
    get(conn, id)
}

/// Archiviert die Prüfung (`true`) oder holt sie zurück (`false`).
pub fn set_archived(conn: &Connection, id: Uuid, archived: bool) -> Result<Exam> {
    let changed = conn.execute(
        "UPDATE exams SET archived = ?2 WHERE id = ?1",
        rusqlite::params![id.to_string(), archived],
    )?;
    if changed == 0 {
        return Err(Error::NotFound);
    }
    get(conn, id)
}

pub fn delete(conn: &Connection, id: Uuid) -> Result<()> {
    let changed = conn.execute("DELETE FROM exams WHERE id = ?1", [id.to_string()])?;
    if changed == 0 {
        return Err(Error::NotFound);
    }
    tracing::debug!(%id, "Prüfung gelöscht");
    Ok(())
}

pub fn resolve_id(conn: &Connection, needle: &str) -> Result<Uuid> {
    ids::resolve(conn, ids::Table::Exams, needle)
}

fn check_classes(conn: &Connection, clean: &Clean) -> Result<()> {
    let mut v = Validator::new();
    for id in &clean.class_ids {
        v.require(
            class::get(conn, *id).is_ok(),
            "classes",
            "eine gewählte Klasse gibt es nicht mehr",
        );
    }
    if let Some(id) = clean.subject_id {
        v.require(
            crate::subject::exists(conn, id)?,
            "subject_id",
            "dieses Fach gibt es nicht mehr",
        );
    }
    v.finish()
}

fn write_children(conn: &Connection, id: Uuid, clean: &Clean) -> Result<()> {
    for class_id in &clean.class_ids {
        conn.execute(
            "INSERT INTO exam_classes (exam_id, class_id) VALUES (?1, ?2)",
            [id.to_string(), class_id.to_string()],
        )?;
    }
    for (gpos, (gname, items)) in clean.groups.iter().enumerate() {
        conn.execute(
            "INSERT INTO exam_groups (exam_id, position, name) VALUES (?1, ?2, ?3)",
            rusqlite::params![id.to_string(), gpos as i64, gname],
        )?;
        let gid = conn.last_insert_rowid();
        for (ipos, item) in items.iter().enumerate() {
            conn.execute(
                "INSERT INTO exam_items \
                 (group_id, position, name, description, max_half, optional) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                rusqlite::params![
                    gid,
                    ipos as i64,
                    item.name,
                    item.description,
                    item.half,
                    item.optional
                ],
            )?;
        }
    }
    for (name, half) in &clean.grades {
        conn.execute(
            "INSERT INTO exam_grades (exam_id, name, from_half) VALUES (?1, ?2, ?3)",
            rusqlite::params![id.to_string(), name, half],
        )?;
    }
    for (position, (omitted, grades)) in clean.variants.iter().enumerate() {
        conn.execute(
            "INSERT INTO exam_variants (exam_id, position, omitted) VALUES (?1, ?2, ?3)",
            rusqlite::params![id.to_string(), position as i64, omitted_key(omitted)],
        )?;
        for (name, half) in grades {
            conn.execute(
                "INSERT INTO exam_variant_grades (exam_id, position, name, from_half) \
                 VALUES (?1, ?2, ?3, ?4)",
                rusqlite::params![id.to_string(), position as i64, name, half],
            )?;
        }
    }
    Ok(())
}
