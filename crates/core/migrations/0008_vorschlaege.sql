-- Fächer und zentrale Textvorschläge.
--
-- Bisher kamen die Vorschläge der Bewertung aus den Texten der Prüfung selbst.
-- Jetzt stehen sie in einer eigenen Liste, die sich bearbeiten lässt. Ein
-- Vorschlag kann einem Fach gehören; ohne Fach gilt er für jede Prüfung.

CREATE TABLE subjects (
    id         TEXT NOT NULL PRIMARY KEY,
    name       TEXT NOT NULL,
    created_at TEXT NOT NULL
) STRICT;

-- Das Fach einer Prüfung (optional). Wird das Fach gelöscht, bleibt die
-- Prüfung ohne Fach.
ALTER TABLE exams ADD COLUMN subject_id TEXT REFERENCES subjects (id) ON DELETE SET NULL;

-- kind: 'note' = Begründung zu einem Prüfkriterium, 'remark' = Abschluss-Satz.
CREATE TABLE suggestions (
    id         TEXT NOT NULL PRIMARY KEY,
    kind       TEXT NOT NULL CHECK (kind IN ('note', 'remark')),
    text       TEXT NOT NULL,
    subject_id TEXT REFERENCES subjects (id) ON DELETE SET NULL,
    created_at TEXT NOT NULL
) STRICT;

-- Derselbe Text je Art und Fach nur einmal (ohne Fach zählt als eigenes „Fach“).
CREATE UNIQUE INDEX suggestions_unique ON suggestions (kind, coalesce(subject_id, ''), text);

-- Was schon in Bewertungen steht, wird einmal übernommen — ohne Fach, jeder
-- Text einmal. Die Bewertungen selbst bleiben, wie sie sind. Die Kennung ist
-- eine zufällige UUID (Version 4), SQLite kennt keine UUIDv7.
INSERT INTO suggestions (id, kind, text, subject_id, created_at)
SELECT lower(hex(randomblob(4))) || '-' || lower(hex(randomblob(2))) || '-4'
       || substr(lower(hex(randomblob(2))), 2) || '-'
       || substr('89ab', 1 + abs(random()) % 4, 1) || substr(lower(hex(randomblob(2))), 2)
       || '-' || lower(hex(randomblob(6))),
       kind, text, NULL, strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
FROM (
    SELECT DISTINCT 'note' AS kind, trim(note) AS text FROM exam_scores WHERE trim(note) <> ''
    UNION
    SELECT DISTINCT 'remark', trim(text) FROM exam_remarks WHERE trim(text) <> ''
);
