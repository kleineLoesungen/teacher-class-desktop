use anyhow::Result;
use teacher_class_core::App;
use teacher_class_core::exam::{
    self, ExamInput, GradeInput, GroupInput, ItemInput, ItemRef, VariantInput,
};
use teacher_class_core::grading::{
    self, RemarkInput, ScoreInput, SuggestInput, SuggestKind, VariantChoice,
};
use teacher_class_core::{class, export, export_pdf, student, subject};

use super::confirm::confirm;
use crate::args::ExamCommand;
use crate::output::Out;

pub fn run(cmd: ExamCommand, app: &App, out: &Out) -> Result<()> {
    match cmd {
        ExamCommand::Add {
            name,
            class: class_ids,
            group,
            grade,
            notes,
            variant,
            subject: subject_name,
        } => {
            let subject_id = subject_name
                .map(|s| subject::resolve(app.conn(), &s))
                .transpose()?;
            let class_ids = class_ids
                .iter()
                .map(|c| class::resolve_id(app.conn(), c))
                .collect::<teacher_class_core::Result<Vec<_>>>()?;
            let created = exam::create(
                app.conn(),
                ExamInput {
                    name,
                    class_ids,
                    groups: group,
                    grades: grade,
                    with_notes: notes,
                    variants: variant,
                    subject_id,
                },
            )?;
            out.done(
                format!("Angelegt: {}  {}", Out::short_id(created.id), created.name),
                &created,
            );
            Ok(())
        }

        ExamCommand::Subject {
            id,
            subject: subject_name,
        } => {
            let id = exam::resolve_id(app.conn(), &id)?;
            let mut input = exam::get(app.conn(), id)?.to_input();
            input.subject_id = subject_name
                .map(|s| subject::resolve(app.conn(), &s))
                .transpose()?;
            let updated = exam::update(app.conn(), id, input)?;
            let label = match updated.subject_id {
                Some(s) => subject::get(app.conn(), s)?.name,
                None => "kein Fach".into(),
            };
            out.done(format!("Fach: {label}  {}", updated.name), &updated);
            Ok(())
        }

        ExamCommand::Duplicate { id } => {
            let id = exam::resolve_id(app.conn(), &id)?;
            let copy = exam::duplicate(app.conn(), id)?;
            out.done(
                format!("Kopiert: {}  {}", Out::short_id(copy.id), copy.name),
                &copy,
            );
            Ok(())
        }

        ExamCommand::Variant {
            id,
            student: student_id,
            omitted,
        } => {
            let exam_id = exam::resolve_id(app.conn(), &id)?;
            let student_id = student::resolve_id(app.conn(), &student_id)?;
            let result = grading::set_variant(
                app.conn(),
                exam_id,
                VariantChoice {
                    student_id,
                    omitted,
                },
            )?;
            let exam = exam::get(app.conn(), exam_id)?;
            let label = result
                .variant
                .and_then(|i| exam.variants.get(i as usize))
                .map_or("alle Punkte zählen", |v| v.label.as_str());
            out.done(
                format!(
                    "Notenschlüssel: {}  {}, Note {}",
                    result.student.label(),
                    label,
                    result.grade.as_deref().unwrap_or("–")
                ),
                &result,
            );
            Ok(())
        }

        ExamCommand::Score {
            id,
            student: student_id,
            group,
            item,
            points,
            note,
        } => {
            let exam_id = exam::resolve_id(app.conn(), &id)?;
            let student_id = student::resolve_id(app.conn(), &student_id)?;
            // Auf der Kommandozeile zählt man ab 1; core zählt ab 0. Eine 0
            // wird zu u32::MAX und von core als „gibt es nicht“ abgelehnt.
            let result = grading::set(
                app.conn(),
                exam_id,
                ScoreInput {
                    student_id,
                    group: group.wrapping_sub(1),
                    item: item.wrapping_sub(1),
                    points,
                    note,
                },
            )?;
            out.done(
                format!(
                    "Eingetragen: {}  {} Punkte, Note {}",
                    result.student.label(),
                    result.total,
                    result.grade.as_deref().unwrap_or("–")
                ),
                &result,
            );
            Ok(())
        }

        ExamCommand::Remark {
            id,
            student: student_id,
            text,
        } => {
            let exam_id = exam::resolve_id(app.conn(), &id)?;
            let student_id = student::resolve_id(app.conn(), &student_id)?;
            let result =
                grading::set_remark(app.conn(), exam_id, RemarkInput { student_id, text })?;
            let message = if result.remark.is_empty() {
                format!("Abschluss-Satz gelöscht: {}", result.student.label())
            } else {
                format!("Abschluss-Satz gesetzt: {}", result.student.label())
            };
            out.done(message, &result);
            Ok(())
        }

        ExamCommand::Suggest { id, query, remark } => {
            let exam_id = exam::resolve_id(app.conn(), &id)?;
            let kind = if remark {
                SuggestKind::Remark
            } else {
                SuggestKind::Note
            };
            let list = grading::suggest(app.conn(), exam_id, SuggestInput { kind, query })?;
            out.suggestions(&list);
            Ok(())
        }

        ExamCommand::Results {
            id,
            class: class_id,
        } => {
            let exam_id = exam::resolve_id(app.conn(), &id)?;
            let class_id = class::resolve_id(app.conn(), &class_id)?;
            let exam = exam::get(app.conn(), exam_id)?;
            let results = grading::results(app.conn(), exam_id, class_id)?;
            out.results(&exam, &results);
            Ok(())
        }

        ExamCommand::Key {
            id,
            class: class_id,
        } => {
            let exam_id = exam::resolve_id(app.conn(), &id)?;
            let class_id = class::resolve_id(app.conn(), &class_id)?;
            out.grade_key(&grading::grade_key(app.conn(), exam_id, class_id)?);
            Ok(())
        }

        ExamCommand::List => {
            out.exams(&exam::list(app.conn())?);
            Ok(())
        }

        ExamCommand::Show { id } => {
            let id = exam::resolve_id(app.conn(), &id)?;
            let exam = exam::get(app.conn(), id)?;
            let labels = exam
                .class_ids
                .iter()
                .map(|c| class::get(app.conn(), *c).map(|c| c.label()))
                .collect::<teacher_class_core::Result<Vec<_>>>()?;
            let subject = exam
                .subject_id
                .map(|s| subject::get(app.conn(), s).map(|s| s.name))
                .transpose()?;
            out.exam_detail(&exam, &labels, subject.as_deref());
            Ok(())
        }

        ExamCommand::Archive { id } => archive(app, out, &id, true),
        ExamCommand::Unarchive { id } => archive(app, out, &id, false),

        ExamCommand::Rm { id, yes } => {
            let id = exam::resolve_id(app.conn(), &id)?;
            let existing = exam::get(app.conn(), id)?;

            if !yes && !confirm(&format!("Prüfung „{}\u{201c} löschen?", existing.name))? {
                if !out.json {
                    println!("Abgebrochen.");
                }
                return Ok(());
            }

            exam::delete(app.conn(), id)?;
            out.done(format!("Gelöscht: {}", existing.name), &existing);
            Ok(())
        }

        ExamCommand::Export { id, out: path } => {
            let id = exam::resolve_id(app.conn(), &id)?;
            export::write_xlsx(app.conn(), id, &path)?;
            out.done(
                format!("Geschrieben: {}", path.display()),
                &serde_json::json!({ "path": path }),
            );
            Ok(())
        }

        ExamCommand::ExportPdf {
            id,
            class,
            out: path,
            template,
        } => {
            let id = exam::resolve_id(app.conn(), &id)?;
            let class_id = class::resolve_id(app.conn(), &class)?;
            let dir = app.paths().templates_dir();
            export_pdf::write_pdf(app.conn(), &dir, id, class_id, &template, &path)?;
            out.done(
                format!("Geschrieben: {}", path.display()),
                &serde_json::json!({ "path": path }),
            );
            Ok(())
        }

        ExamCommand::Templates => {
            let list = export_pdf::templates(&app.paths().templates_dir())?;
            out.templates(&list);
            Ok(())
        }
    }
}

fn archive(app: &App, out: &Out, id: &str, archived: bool) -> Result<()> {
    let id = exam::resolve_id(app.conn(), id)?;
    let updated = exam::set_archived(app.conn(), id, archived)?;
    let verb = if archived {
        "Archiviert"
    } else {
        "Zurückgeholt"
    };
    out.done(format!("{verb}: {}", updated.name), &updated);
    Ok(())
}

pub fn parse_points(text: &str) -> Result<f64, String> {
    // Komma wie Punkt als Dezimaltrenner, wie man es in Deutschland schreibt.
    text.trim()
        .replace(',', ".")
        .parse::<f64>()
        .map_err(|_| format!("„{}\u{201c} ist keine Zahl", text.trim()))
}

/// `Aufgabe 1: a=4|Rechenweg angeben; b=2.5` → Gruppe mit zwei Punkten, der
/// erste mit Beschreibung (nach `|`).
pub fn parse_group(text: &str) -> Result<GroupInput, String> {
    let (name, items) = text
        .split_once(':')
        .ok_or("erwartet „Name: Punkt=Höchstpunkte; …“")?;
    let items = items
        .split(';')
        .filter(|s| !s.trim().is_empty())
        .map(|s| {
            let (head, description) = s.split_once('|').unwrap_or((s, ""));
            let (name, max) = head
                .rsplit_once('=')
                .ok_or_else(|| format!("„{}\u{201c}: erwartet Punkt=Höchstpunkte", head.trim()))?;
            // `2*`: optional.
            let max = max.trim();
            let (max, optional) = match max.strip_suffix('*') {
                Some(rest) => (rest, true),
                None => (max, false),
            };
            Ok(ItemInput {
                name: name.trim().to_string(),
                description: description.trim().to_string(),
                max_points: parse_points(max)?,
                optional,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok(GroupInput {
        name: name.trim().to_string(),
        items,
    })
}

/// `1=17` → Note „1“ ab 17 Punkten.
pub fn parse_grade(text: &str) -> Result<GradeInput, String> {
    let (name, from) = text
        .rsplit_once('=')
        .ok_or("erwartet Note=ab-Punkte, z. B. 1=17")?;
    Ok(GradeInput {
        name: name.trim().to_string(),
        from_points: parse_points(from)?,
    })
}

/// `2.1` → zweite Gruppe, erster Punkt (auf der Kommandozeile ab 1, in core ab 0).
pub fn parse_item_ref(text: &str) -> Result<ItemRef, String> {
    let wrong = || format!("„{}\u{201c}: erwartet Gruppe.Punkt, z. B. 2.1", text.trim());
    let (group, item) = text.trim().split_once('.').ok_or_else(wrong)?;
    let number = |s: &str| s.trim().parse::<u32>().ok().filter(|n| *n >= 1);
    Ok(ItemRef {
        group: number(group).ok_or_else(wrong)? - 1,
        item: number(item).ok_or_else(wrong)? - 1,
    })
}

/// `2.1,2.2: 6=0 3=8 1=14` → Variante ohne die Punkte 2.1 und 2.2 mit drei Noten.
pub fn parse_variant(text: &str) -> Result<VariantInput, String> {
    let (refs, grades) = text
        .split_once(':')
        .ok_or("erwartet „Gruppe.Punkt,…: Note=ab Note=ab“, z. B. „2.1: 6=0 1=15“")?;
    Ok(VariantInput {
        omitted: refs
            .split(',')
            .filter(|s| !s.trim().is_empty())
            .map(parse_item_ref)
            .collect::<Result<_, _>>()?,
        grades: grades
            .split_whitespace()
            .map(parse_grade)
            .collect::<Result<_, _>>()?,
    })
}
