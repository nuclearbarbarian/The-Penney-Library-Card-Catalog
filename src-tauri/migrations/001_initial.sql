-- The Penney Library Card Catalog — Initial Schema
-- A digital card catalog for a personal book collection,
-- modeled on Library of Congress conventions (1942-1970 era).

-- Books (the core record — one per physical volume)
CREATE TABLE IF NOT EXISTS books (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    title TEXT NOT NULL,
    subtitle TEXT,
    author TEXT NOT NULL,
    additional_authors TEXT,
    publisher TEXT,
    pub_place TEXT,
    pub_year TEXT,
    edition TEXT,
    pages INTEGER,
    height_cm REAL,
    isbn TEXT,
    lcc_call_number TEXT,
    lcc_class TEXT,
    lcc_subclass TEXT,
    notes TEXT,
    date_acquired TEXT,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    modified_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE INDEX IF NOT EXISTS idx_books_author ON books(author);
CREATE INDEX IF NOT EXISTS idx_books_title ON books(title);
CREATE INDEX IF NOT EXISTS idx_books_lcc ON books(lcc_call_number);

-- Subjects (Library of Congress Subject Headings)
CREATE TABLE IF NOT EXISTS subjects (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    heading TEXT NOT NULL,
    subdivision TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    UNIQUE(heading, subdivision)
);

CREATE TABLE IF NOT EXISTS book_subjects (
    book_id INTEGER NOT NULL,
    subject_id INTEGER NOT NULL,
    position INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (book_id, subject_id),
    FOREIGN KEY (book_id) REFERENCES books(id) ON DELETE CASCADE,
    FOREIGN KEY (subject_id) REFERENCES subjects(id) ON DELETE CASCADE
);
CREATE INDEX IF NOT EXISTS idx_book_subjects_subject ON book_subjects(subject_id);

-- Catalog cards (virtual cards for filing under different headings)
-- Each book generates multiple cards: main (author), title, one per subject
CREATE TABLE IF NOT EXISTS catalog_cards (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    book_id INTEGER NOT NULL,
    card_type TEXT NOT NULL CHECK (card_type IN ('main', 'title', 'subject', 'added_entry')),
    heading_text TEXT NOT NULL,
    filing_key TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    FOREIGN KEY (book_id) REFERENCES books(id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_catalog_cards_filing ON catalog_cards(card_type, filing_key);
CREATE INDEX IF NOT EXISTS idx_catalog_cards_book ON catalog_cards(book_id);

-- Collections (shelves, rooms, categories)
CREATE TABLE IF NOT EXISTS collections (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL UNIQUE,
    description TEXT,
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE IF NOT EXISTS book_collections (
    book_id INTEGER NOT NULL,
    collection_id INTEGER NOT NULL,
    PRIMARY KEY (book_id, collection_id),
    FOREIGN KEY (book_id) REFERENCES books(id) ON DELETE CASCADE,
    FOREIGN KEY (collection_id) REFERENCES collections(id) ON DELETE CASCADE
);
CREATE INDEX IF NOT EXISTS idx_book_collections_collection ON book_collections(collection_id);

-- Full-text search on books (title, author, subjects, notes)
CREATE VIRTUAL TABLE IF NOT EXISTS books_fts USING fts5(
    title,
    author,
    subjects,
    notes
);

-- FTS triggers
CREATE TRIGGER IF NOT EXISTS books_fts_insert AFTER INSERT ON books BEGIN
    INSERT INTO books_fts(rowid, title, author, subjects, notes)
    VALUES (
        new.id,
        new.title || COALESCE(' ' || new.subtitle, ''),
        new.author || COALESCE(' ' || new.additional_authors, ''),
        COALESCE((SELECT GROUP_CONCAT(s.heading || COALESCE(' -- ' || s.subdivision, ''), ' | ')
                  FROM book_subjects bs JOIN subjects s ON bs.subject_id = s.id
                  WHERE bs.book_id = new.id), ''),
        COALESCE(new.notes, '')
    );
END;

CREATE TRIGGER IF NOT EXISTS books_fts_delete AFTER DELETE ON books BEGIN
    DELETE FROM books_fts WHERE rowid = old.id;
END;

CREATE TRIGGER IF NOT EXISTS books_fts_update AFTER UPDATE OF title, subtitle, author, additional_authors, notes ON books BEGIN
    DELETE FROM books_fts WHERE rowid = new.id;
    INSERT INTO books_fts(rowid, title, author, subjects, notes)
    VALUES (
        new.id,
        new.title || COALESCE(' ' || new.subtitle, ''),
        new.author || COALESCE(' ' || new.additional_authors, ''),
        COALESCE((SELECT GROUP_CONCAT(s.heading || COALESCE(' -- ' || s.subdivision, ''), ' | ')
                  FROM book_subjects bs JOIN subjects s ON bs.subject_id = s.id
                  WHERE bs.book_id = new.id), ''),
        COALESCE(new.notes, '')
    );
END;

-- Refresh FTS when subjects are added or removed
CREATE TRIGGER IF NOT EXISTS books_fts_subject_insert AFTER INSERT ON book_subjects BEGIN
    DELETE FROM books_fts WHERE rowid = new.book_id;
    INSERT INTO books_fts(rowid, title, author, subjects, notes)
    SELECT
        b.id,
        b.title || COALESCE(' ' || b.subtitle, ''),
        b.author || COALESCE(' ' || b.additional_authors, ''),
        COALESCE((SELECT GROUP_CONCAT(s.heading || COALESCE(' -- ' || s.subdivision, ''), ' | ')
                  FROM book_subjects bs JOIN subjects s ON bs.subject_id = s.id
                  WHERE bs.book_id = new.book_id), ''),
        COALESCE(b.notes, '')
    FROM books b WHERE b.id = new.book_id;
END;

CREATE TRIGGER IF NOT EXISTS books_fts_subject_delete AFTER DELETE ON book_subjects
WHEN (SELECT id FROM books WHERE id = old.book_id) IS NOT NULL BEGIN
    DELETE FROM books_fts WHERE rowid = old.book_id;
    INSERT INTO books_fts(rowid, title, author, subjects, notes)
    SELECT
        b.id,
        b.title || COALESCE(' ' || b.subtitle, ''),
        b.author || COALESCE(' ' || b.additional_authors, ''),
        COALESCE((SELECT GROUP_CONCAT(s.heading || COALESCE(' -- ' || s.subdivision, ''), ' | ')
                  FROM book_subjects bs JOIN subjects s ON bs.subject_id = s.id
                  WHERE bs.book_id = old.book_id), ''),
        COALESCE(b.notes, '')
    FROM books b WHERE b.id = old.book_id;
END;

-- modified_at trigger
CREATE TRIGGER IF NOT EXISTS books_modified AFTER UPDATE OF
    title, subtitle, author, additional_authors, publisher, pub_place,
    pub_year, edition, pages, height_cm, isbn, lcc_call_number,
    lcc_class, lcc_subclass, notes, date_acquired
ON books BEGIN
    UPDATE books SET modified_at = datetime('now') WHERE id = new.id;
END;
