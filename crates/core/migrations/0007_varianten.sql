-- Optionale Anteile, Notenschlüssel-Varianten und Kopien von Prüfungen.

-- Ein Prüfkriterium kann optional sein: Es entfällt bei einzelnen Schülern
-- (z. B. Rechtschreibung bei einem Nachteilsausgleich). 0 = nein, 1 = ja.
ALTER TABLE exam_items ADD COLUMN optional INTEGER NOT NULL DEFAULT 0;

-- Aus welcher Prüfung diese kopiert wurde. Die Textvorschläge der Bewertung
-- kommen dann auch aus der Vorlage. Wird die Vorlage gelöscht, bleibt die Kopie.
ALTER TABLE exams ADD COLUMN source_id TEXT REFERENCES exams (id) ON DELETE SET NULL;

-- Notenschlüssel-Varianten: eine Kombination entfallender optionaler Punkte
-- mit eigener Bewertungsmatrix. Die Kombination steht als Text der Stellen
-- „Gruppe:Punkt“ (nullbasiert, aufsteigend, durch Komma getrennt), z. B.
-- „0:2,1:0“ — wie in exam_scores über Stellen, nicht über Kennungen. Dass alle
-- Punkte zählen, ist keine Variante, sondern die Matrix in exam_grades.
CREATE TABLE exam_variants (
    exam_id  TEXT NOT NULL REFERENCES exams (id) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    omitted  TEXT NOT NULL,
    PRIMARY KEY (exam_id, position),
    UNIQUE (exam_id, omitted)
) STRICT;

CREATE TABLE exam_variant_grades (
    exam_id   TEXT NOT NULL,
    position  INTEGER NOT NULL,
    name      TEXT NOT NULL,
    from_half INTEGER NOT NULL,
    PRIMARY KEY (exam_id, position, from_half),
    FOREIGN KEY (exam_id, position)
        REFERENCES exam_variants (exam_id, position) ON DELETE CASCADE
) STRICT;

-- Welche Variante für einen Schüler gilt, über ihre Kombination. Keine Zeile =
-- alle Punkte zählen.
CREATE TABLE exam_student_variants (
    exam_id    TEXT NOT NULL REFERENCES exams (id) ON DELETE CASCADE,
    student_id TEXT NOT NULL REFERENCES students (id) ON DELETE CASCADE,
    omitted    TEXT NOT NULL,
    PRIMARY KEY (exam_id, student_id)
) STRICT;
