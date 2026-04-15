use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use tauri::State;

pub struct DbState(pub Mutex<Connection>);
pub struct DbPath(pub String);

// --- Data Structures ---

#[derive(Debug, Serialize, Deserialize)]
pub struct Book {
    pub id: i64,
    pub title: String,
    pub subtitle: Option<String>,
    pub author: String,
    pub additional_authors: Option<String>,
    pub publisher: Option<String>,
    pub pub_place: Option<String>,
    pub pub_year: Option<String>,
    pub edition: Option<String>,
    pub pages: Option<i64>,
    pub height_cm: Option<f64>,
    pub isbn: Option<String>,
    pub lcc_call_number: Option<String>,
    pub lcc_class: Option<String>,
    pub lcc_subclass: Option<String>,
    pub notes: Option<String>,
    pub date_acquired: Option<String>,
    pub date_read: Option<String>,
    pub subjects: Vec<SubjectInfo>,
    pub collections: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubjectInfo {
    pub id: i64,
    pub heading: String,
    pub subdivision: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct CatalogCard {
    pub id: i64,
    pub book_id: i64,
    pub card_type: String,
    pub heading_text: String,
    pub filing_key: String,
    // Denormalized book fields for rendering
    pub title: String,
    pub subtitle: Option<String>,
    pub author: String,
    pub additional_authors: Option<String>,
    pub publisher: Option<String>,
    pub pub_place: Option<String>,
    pub pub_year: Option<String>,
    pub edition: Option<String>,
    pub pages: Option<i64>,
    pub height_cm: Option<f64>,
    pub isbn: Option<String>,
    pub lcc_call_number: Option<String>,
    pub date_read: Option<String>,
    pub subjects: Vec<SubjectInfo>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct DrawerDivider {
    pub label: String,
    pub count: i64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Subject {
    pub id: i64,
    pub heading: String,
    pub subdivision: Option<String>,
    pub book_count: i64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Collection {
    pub id: i64,
    pub name: String,
    pub description: Option<String>,
    pub book_count: i64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Stats {
    pub total_books: i64,
    pub total_subjects: i64,
    pub total_collections: i64,
    pub books_read: i64,
    pub books_unread: i64,
    pub books_by_lcc_class: Vec<ClassCount>,
    pub books_by_decade: Vec<DecadeCount>,
    pub top_authors: Vec<AuthorCount>,
    pub acquisitions_by_month: Vec<MonthCount>,
    pub reading_by_month: Vec<MonthCount>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ClassCount {
    pub class: String,
    pub class_name: String,
    pub count: i64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct DecadeCount {
    pub decade: String,
    pub count: i64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct AuthorCount {
    pub author: String,
    pub count: i64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct MonthCount {
    pub month: String,
    pub count: i64,
}

#[derive(Debug, Deserialize)]
pub struct BookInput {
    pub title: String,
    pub subtitle: Option<String>,
    pub author: String,
    pub additional_authors: Option<String>,
    pub publisher: Option<String>,
    pub pub_place: Option<String>,
    pub pub_year: Option<String>,
    pub edition: Option<String>,
    pub pages: Option<i64>,
    pub height_cm: Option<f64>,
    pub isbn: Option<String>,
    pub lcc_call_number: Option<String>,
    pub lcc_class: Option<String>,
    pub lcc_subclass: Option<String>,
    pub notes: Option<String>,
    pub date_acquired: Option<String>,
    pub date_read: Option<String>,
    pub subjects: Vec<SubjectInput>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubjectInput {
    pub heading: String,
    pub subdivision: Option<String>,
}

// --- API Lookup Types ---

/// Unified result from Open Library + Library of Congress lookups
#[derive(Debug, Serialize, Deserialize)]
pub struct LookupResult {
    pub title: Option<String>,
    pub subtitle: Option<String>,
    pub author: Option<String>,
    pub additional_authors: Option<String>,
    pub publisher: Option<String>,
    pub pub_place: Option<String>,
    pub pub_year: Option<String>,
    pub pages: Option<i64>,
    pub isbn: Option<String>,
    pub lcc_call_number: Option<String>,
    pub lcc_class: Option<String>,
    pub subjects: Vec<SubjectInput>,
    pub warnings: Vec<String>,
}

// Open Library ISBN endpoint response
#[derive(Debug, Deserialize)]
struct OLEdition {
    title: Option<String>,
    subtitle: Option<String>,
    publishers: Option<Vec<String>>,
    publish_date: Option<String>,
    publish_places: Option<Vec<String>>,
    number_of_pages: Option<i64>,
    isbn_13: Option<Vec<String>>,
    isbn_10: Option<Vec<String>>,
    authors: Option<Vec<OLAuthorRef>>,
    works: Option<Vec<OLWorkRef>>,
}

#[derive(Debug, Deserialize)]
struct OLAuthorRef {
    key: Option<String>,
}

#[derive(Debug, Deserialize)]
struct OLWorkRef {
    key: Option<String>,
}

#[derive(Debug, Deserialize)]
struct OLAuthor {
    name: Option<String>,
}

// Open Library works endpoint (for subjects)
#[derive(Debug, Deserialize)]
struct OLWork {
    subjects: Option<Vec<String>>,
}

// Library of Congress search response
#[allow(dead_code)]
#[derive(Debug, Deserialize)]
struct LOCSearchResponse {
    results: Option<Vec<LOCResult>>,
}

#[allow(dead_code)]
#[derive(Debug, Deserialize)]
struct LOCResult {
    title: Option<String>,
    contributor: Option<Vec<String>>,
    subject: Option<Vec<String>>,
    call_number: Option<Vec<String>>,
    date: Option<String>,
}

// --- 1942 ALA Filing Rules Engine ---

/// Generate a filing key per 1942 ALA word-by-word rules.
///
/// Rules implemented:
/// 1. Word-by-word alphabetization ("nothing before something")
/// 2. Mc, M', Mac all filed as "Mac"
/// 3. Abbreviations (St., Dr., Mr., Mrs.) filed as if spelled out
/// 4. Initial articles ignored at start of titles (all languages per 1942 ALA rules)
/// 5. Numerals filed as if spelled out in English
/// 6. Punctuation ignored
/// 7. Case-insensitive
/// 8. Diacritics normalized to base characters
pub fn generate_filing_key(text: &str, is_title: bool) -> String {
    let mut s = text.to_lowercase();

    // Normalize diacritics to base ASCII characters
    s = normalize_diacritics(&s);

    // Strip initial articles for titles (all languages per 1942 ALA rules)
    if is_title {
        // English, French, Spanish, German, Italian, Portuguese
        // Excludes single-letter articles ("i", "o") that collide with English words
        let articles = &[
            "the ", "a ", "an ",
            "le ", "la ", "les ", "l'", "l'",
            "el ", "los ", "las ",
            "der ", "die ", "das ", "ein ", "eine ",
            "il ", "lo ", "gli ",
            "os ", "as ", "um ", "uma ",
        ];
        for article in articles {
            if s.starts_with(article) {
                s = s[article.len()..].to_string();
                break;
            }
        }
    }

    // Normalize Mc/M' to Mac
    s = normalize_mac(&s);

    // Expand abbreviations
    s = expand_abbreviations(&s);

    // Expand numerals to words
    s = expand_numerals(&s);

    // Remove punctuation except spaces and hyphens
    s = s.chars()
        .map(|c| if c.is_alphanumeric() || c == ' ' || c == '-' { c } else { ' ' })
        .collect::<String>();

    // Word-by-word: pad each word to a fixed width so that
    // "book" sorts before "bookbinding" (nothing before something)
    let words: Vec<&str> = s.split_whitespace().collect();
    let padded: Vec<String> = words.iter()
        .map(|w| format!("{:width$}", w, width = 40))
        .collect();

    padded.join(" ").trim_end().to_string()
}

/// Normalize accented/diacritic characters to their ASCII base equivalents.
/// Per 1942 ALA rules, diacritics are treated as their base characters for filing.
fn normalize_diacritics(s: &str) -> String {
    s.chars().map(|c| match c {
        '\u{00e0}'..='\u{00e5}' | '\u{00e6}' => 'a',  // à á â ã ä å æ
        '\u{00e7}' => 'c',  // ç
        '\u{00e8}'..='\u{00eb}' => 'e',  // è é ê ë
        '\u{00ec}'..='\u{00ef}' => 'i',  // ì í î ï
        '\u{00f0}' => 'd',  // ð
        '\u{00f1}' => 'n',  // ñ
        '\u{00f2}'..='\u{00f6}' | '\u{00f8}' => 'o',  // ò ó ô õ ö ø
        '\u{00f9}'..='\u{00fc}' => 'u',  // ù ú û ü
        '\u{00fd}' | '\u{00ff}' => 'y',  // ý ÿ
        '\u{00fe}' => 't',  // þ
        '\u{00df}' => 's',  // ß (filed as s, not ss, per ALA convention)
        '\u{0101}' | '\u{0103}' | '\u{0105}' => 'a',  // ā ă ą
        '\u{0107}' | '\u{0109}' | '\u{010b}' | '\u{010d}' => 'c',  // ć ĉ ċ č
        '\u{010f}' | '\u{0111}' => 'd',  // ď đ
        '\u{0113}' | '\u{0115}' | '\u{0117}' | '\u{0119}' | '\u{011b}' => 'e',  // ē ĕ ė ę ě
        '\u{011f}' | '\u{0121}' | '\u{0123}' => 'g',  // ğ ġ ģ
        '\u{0144}' | '\u{0146}' | '\u{0148}' => 'n',  // ń ņ ň
        '\u{014d}' | '\u{014f}' | '\u{0151}' | '\u{0153}' => 'o',  // ō ŏ ő œ
        '\u{0155}' | '\u{0159}' => 'r',  // ŕ ř
        '\u{015b}' | '\u{015d}' | '\u{015f}' | '\u{0161}' => 's',  // ś ŝ ş š
        '\u{0163}' | '\u{0165}' => 't',  // ţ ť
        '\u{016b}' | '\u{016d}' | '\u{016f}' | '\u{0171}' | '\u{0173}' => 'u',  // ū ŭ ů ű ų
        '\u{017a}' | '\u{017c}' | '\u{017e}' => 'z',  // ź ż ž
        _ => c,
    }).collect()
}

fn normalize_mac(s: &str) -> String {
    let mut result = String::with_capacity(s.len());
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if i + 1 < chars.len() && chars[i] == 'm' && chars[i + 1] == 'c' {
            // Check if this is start of word (i==0 or preceded by space)
            if i == 0 || chars[i - 1] == ' ' {
                result.push_str("mac");
                i += 2;
                continue;
            }
        }
        if i + 1 < chars.len() && chars[i] == 'm' && chars[i + 1] == '\'' {
            if i == 0 || chars[i - 1] == ' ' {
                result.push_str("mac");
                i += 2;
                continue;
            }
        }
        result.push(chars[i]);
        i += 1;
    }
    result
}

fn expand_abbreviations(s: &str) -> String {
    // Tokenize into words, expand abbreviations at word boundaries only.
    // A word is a contiguous run of alphanumeric chars plus optional trailing period.
    let abbreviations: &[(&str, &str)] = &[
        ("st.", "saint"),
        ("dr.", "doctor"),
        ("mr.", "mister"),
        ("mrs.", "missus"),
        ("mt.", "mount"),
        ("ft.", "fort"),
        ("govt.", "government"),
        ("dept.", "department"),
        ("vol.", "volume"),
        ("no.", "number"),
        ("gen.", "general"),
        ("sgt.", "sergeant"),
        ("capt.", "captain"),
        ("col.", "colonel"),
        ("lt.", "lieutenant"),
    ];

    s.split_whitespace()
        .map(|word| {
            for &(abbr, full) in abbreviations {
                if word == abbr {
                    return full.to_string();
                }
            }
            word.to_string()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn expand_numerals(s: &str) -> String {
    let mut result = String::new();
    let mut chars = s.chars().peekable();
    let mut in_number = false;
    let mut num_buf = String::new();

    while let Some(&c) = chars.peek() {
        if c.is_ascii_digit() {
            in_number = true;
            num_buf.push(c);
            chars.next();
        } else {
            if in_number {
                if let Ok(n) = num_buf.parse::<u64>() {
                    result.push_str(&number_to_words(n));
                } else {
                    result.push_str(&num_buf);
                }
                num_buf.clear();
                in_number = false;
            }
            result.push(c);
            chars.next();
        }
    }
    if in_number {
        if let Ok(n) = num_buf.parse::<u64>() {
            result.push_str(&number_to_words(n));
        } else {
            result.push_str(&num_buf);
        }
    }
    result
}

fn number_to_words(n: u64) -> String {
    if n == 0 { return "zero".to_string(); }

    let ones = ["", "one", "two", "three", "four", "five", "six", "seven",
                "eight", "nine", "ten", "eleven", "twelve", "thirteen",
                "fourteen", "fifteen", "sixteen", "seventeen", "eighteen", "nineteen"];
    let tens = ["", "", "twenty", "thirty", "forty", "fifty",
                "sixty", "seventy", "eighty", "ninety"];

    if n < 20 {
        return ones[n as usize].to_string();
    }
    if n < 100 {
        let t = tens[(n / 10) as usize].to_string();
        let o = n % 10;
        if o > 0 { return format!("{} {}", t, ones[o as usize]); }
        return t;
    }
    if n < 1000 {
        let h = format!("{} hundred", ones[(n / 100) as usize]);
        let rem = n % 100;
        if rem > 0 { return format!("{} {}", h, number_to_words(rem)); }
        return h;
    }
    if n < 1_000_000 {
        let th = format!("{} thousand", number_to_words(n / 1000));
        let rem = n % 1000;
        if rem > 0 { return format!("{} {}", th, number_to_words(rem)); }
        return th;
    }
    // For very large numbers, just return the digits
    n.to_string()
}

/// LCC class letter to human-readable name
fn lcc_class_name(class: &str) -> &'static str {
    match class {
        "A" => "General Works",
        "B" => "Philosophy, Psychology, Religion",
        "C" => "Auxiliary Sciences of History",
        "D" => "World History",
        "E" | "F" => "History of the Americas",
        "G" => "Geography, Anthropology",
        "H" => "Social Sciences",
        "J" => "Political Science",
        "K" => "Law",
        "L" => "Education",
        "M" => "Music",
        "N" => "Fine Arts",
        "P" => "Language and Literature",
        "Q" => "Science",
        "R" => "Medicine",
        "S" => "Agriculture",
        "T" => "Technology",
        "U" => "Military Science",
        "V" => "Naval Science",
        "Z" => "Bibliography, Library Science",
        _ => "Unclassified",
    }
}

// --- Database Initialization ---

fn init_db(conn: &Connection) -> Result<(), String> {
    conn.execute_batch("PRAGMA journal_mode=WAL;")
        .map_err(|e| format!("Failed to set WAL mode: {}", e))?;
    conn.execute_batch("PRAGMA foreign_keys=ON;")
        .map_err(|e| format!("Failed to enable foreign keys: {}", e))?;

    // Migration versioning
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_version (
            version INTEGER PRIMARY KEY,
            applied_at TEXT NOT NULL DEFAULT (datetime('now'))
        );"
    ).map_err(|e| format!("Failed to create schema_version table: {}", e))?;

    let current_version: i64 = conn.query_row(
        "SELECT COALESCE(MAX(version), 0) FROM schema_version", [], |r| r.get(0)
    ).map_err(|e| format!("Failed to read schema version: {}", e))?;

    // Migration 1: initial schema
    if current_version < 1 {
        let schema = include_str!("../migrations/001_initial.sql");
        conn.execute_batch(schema)
            .map_err(|e| format!("Failed to apply migration 001: {}", e))?;
        conn.execute("INSERT INTO schema_version (version) VALUES (1)", [])
            .map_err(|e| format!("Failed to record migration 001: {}", e))?;
    }

    // Migration 2: normalize NULL subdivisions to empty strings
    if current_version < 2 {
        conn.execute_batch(
            "UPDATE subjects SET subdivision = '' WHERE subdivision IS NULL;"
        ).map_err(|e| format!("Failed to apply migration 002: {}", e))?;
        conn.execute("INSERT INTO schema_version (version) VALUES (2)", [])
            .map_err(|e| format!("Failed to record migration 002: {}", e))?;
    }

    // Migration 3: add date_read column for read status tracking
    if current_version < 3 {
        conn.execute_batch(
            "ALTER TABLE books ADD COLUMN date_read TEXT;"
        ).map_err(|e| format!("Failed to apply migration 003: {}", e))?;
        conn.execute("INSERT INTO schema_version (version) VALUES (3)", [])
            .map_err(|e| format!("Failed to record migration 003: {}", e))?;
    }

    // Future migrations go here: if current_version < 4 { ... }

    Ok(())
}

// --- Helper: generate all catalog cards for a book ---

fn generate_catalog_cards(conn: &Connection, book_id: i64) -> Result<(), String> {
    // Delete existing cards for this book
    conn.execute("DELETE FROM catalog_cards WHERE book_id = ?1", params![book_id])
        .map_err(|e| e.to_string())?;

    // Get book data
    let (author, title, additional_authors): (String, String, Option<String>) = conn.query_row(
        "SELECT author, title, additional_authors FROM books WHERE id = ?1",
        params![book_id],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
    ).map_err(|e| e.to_string())?;

    // Main entry card (author)
    let author_key = generate_filing_key(&author, false);
    conn.execute(
        "INSERT INTO catalog_cards (book_id, card_type, heading_text, filing_key) VALUES (?1, 'main', ?2, ?3)",
        params![book_id, author, author_key],
    ).map_err(|e| e.to_string())?;

    // Title card
    let title_key = generate_filing_key(&title, true);
    conn.execute(
        "INSERT INTO catalog_cards (book_id, card_type, heading_text, filing_key) VALUES (?1, 'title', ?2, ?3)",
        params![book_id, title, title_key],
    ).map_err(|e| e.to_string())?;

    // Subject cards
    let mut stmt = conn.prepare(
        "SELECT s.heading, s.subdivision FROM book_subjects bs
         JOIN subjects s ON bs.subject_id = s.id
         WHERE bs.book_id = ?1 ORDER BY bs.position"
    ).map_err(|e| e.to_string())?;

    let subject_rows: Vec<(String, Option<String>)> = stmt.query_map(params![book_id], |row| {
        Ok((row.get(0)?, row.get(1)?))
    }).map_err(|e| e.to_string())?
      .collect::<Result<Vec<_>, _>>()
      .map_err(|e| e.to_string())?;

    for (heading, subdivision) in subject_rows {
        let full_heading = match &subdivision {
            Some(sub) => format!("{} -- {}", heading, sub),
            None => heading.clone(),
        };
        let subject_key = generate_filing_key(&full_heading, false);
        conn.execute(
            "INSERT INTO catalog_cards (book_id, card_type, heading_text, filing_key) VALUES (?1, 'subject', ?2, ?3)",
            params![book_id, full_heading, subject_key],
        ).map_err(|e| e.to_string())?;
    }

    // Added entry cards for additional authors
    if let Some(ref addl) = additional_authors {
        for name in addl.split(';') {
            let name = name.trim();
            if !name.is_empty() {
                let key = generate_filing_key(name, false);
                conn.execute(
                    "INSERT INTO catalog_cards (book_id, card_type, heading_text, filing_key) VALUES (?1, 'added_entry', ?2, ?3)",
                    params![book_id, name, key],
                ).map_err(|e| e.to_string())?;
            }
        }
    }

    Ok(())
}

// --- Helper: load subjects for books ---

fn load_subjects_for_book(conn: &Connection, book_id: i64) -> Result<Vec<SubjectInfo>, String> {
    let mut stmt = conn.prepare(
        "SELECT s.id, s.heading, s.subdivision
         FROM book_subjects bs JOIN subjects s ON bs.subject_id = s.id
         WHERE bs.book_id = ?1 ORDER BY bs.position"
    ).map_err(|e| e.to_string())?;

    let results: Vec<SubjectInfo> = stmt.query_map(params![book_id], |row| {
        Ok(SubjectInfo {
            id: row.get(0)?,
            heading: row.get(1)?,
            subdivision: row.get(2)?,
        })
    }).map_err(|e| e.to_string())?
      .collect::<Result<Vec<_>, _>>()
      .map_err(|e| e.to_string())?;

    Ok(results)
}

/// Batch-load subjects for a set of book IDs in a single query.
/// Returns a HashMap of book_id -> Vec<SubjectInfo>.
fn load_subjects_for_books(conn: &Connection, book_ids: &[i64]) -> Result<std::collections::HashMap<i64, Vec<SubjectInfo>>, String> {
    use std::collections::HashMap;
    let mut map: HashMap<i64, Vec<SubjectInfo>> = HashMap::new();
    if book_ids.is_empty() {
        return Ok(map);
    }

    // Process in chunks of 500 to stay within SQLite variable limits
    for chunk in book_ids.chunks(500) {
        let placeholders: Vec<String> = chunk.iter().enumerate().map(|(i, _)| format!("?{}", i + 1)).collect();
        let sql = format!(
            "SELECT bs.book_id, s.id, s.heading, s.subdivision
             FROM book_subjects bs JOIN subjects s ON bs.subject_id = s.id
             WHERE bs.book_id IN ({}) ORDER BY bs.book_id, bs.position",
            placeholders.join(",")
        );
        let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
        let params: Vec<&dyn rusqlite::types::ToSql> = chunk.iter().map(|id| id as &dyn rusqlite::types::ToSql).collect();
        let rows = stmt.query_map(params.as_slice(), |row| {
            Ok((
                row.get::<_, i64>(0)?,
                SubjectInfo {
                    id: row.get(1)?,
                    heading: row.get(2)?,
                    subdivision: row.get(3)?,
                },
            ))
        }).map_err(|e| e.to_string())?;

        for row in rows {
            let (book_id, subject) = row.map_err(|e| e.to_string())?;
            map.entry(book_id).or_default().push(subject);
        }
    }
    Ok(map)
}

fn load_collections_for_book(conn: &Connection, book_id: i64) -> Result<Vec<String>, String> {
    let mut stmt = conn.prepare(
        "SELECT c.name FROM book_collections bc JOIN collections c ON bc.collection_id = c.id
         WHERE bc.book_id = ?1 ORDER BY c.name"
    ).map_err(|e| e.to_string())?;

    let results: Vec<String> = stmt.query_map(params![book_id], |row| row.get(0))
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<String>, _>>()
        .map_err(|e| e.to_string())?;

    Ok(results)
}

// --- Row Mapping Helpers ---

fn catalog_card_from_row(row: &rusqlite::Row) -> rusqlite::Result<CatalogCard> {
    Ok(CatalogCard {
        id: row.get(0)?,
        book_id: row.get(1)?,
        card_type: row.get(2)?,
        heading_text: row.get(3)?,
        filing_key: row.get(4)?,
        title: row.get(5)?,
        subtitle: row.get(6)?,
        author: row.get(7)?,
        additional_authors: row.get(8)?,
        publisher: row.get(9)?,
        pub_place: row.get(10)?,
        pub_year: row.get(11)?,
        edition: row.get(12)?,
        pages: row.get(13)?,
        height_cm: row.get(14)?,
        isbn: row.get(15)?,
        lcc_call_number: row.get(16)?,
        date_read: row.get(17)?,
        subjects: vec![],
    })
}

fn book_from_row(row: &rusqlite::Row) -> rusqlite::Result<Book> {
    Ok(Book {
        id: row.get(0)?,
        title: row.get(1)?,
        subtitle: row.get(2)?,
        author: row.get(3)?,
        additional_authors: row.get(4)?,
        publisher: row.get(5)?,
        pub_place: row.get(6)?,
        pub_year: row.get(7)?,
        edition: row.get(8)?,
        pages: row.get(9)?,
        height_cm: row.get(10)?,
        isbn: row.get(11)?,
        lcc_call_number: row.get(12)?,
        lcc_class: row.get(13)?,
        lcc_subclass: row.get(14)?,
        notes: row.get(15)?,
        date_acquired: row.get(16)?,
        date_read: row.get(17)?,
        subjects: vec![],
        collections: vec![],
    })
}

/// Explicitly rebuild the FTS index for a single book.
/// Called after subjects are in place, avoiding the trigger chain's redundant rewrites.
fn rebuild_fts_for_book(conn: &Connection, book_id: i64) -> Result<(), String> {
    // Delete existing FTS entry (may not exist yet for new books)
    conn.execute("DELETE FROM books_fts WHERE rowid = ?1", params![book_id])
        .map_err(|e| e.to_string())?;

    conn.execute(
        "INSERT INTO books_fts(rowid, title, author, subjects, notes)
         SELECT b.id,
                b.title || COALESCE(' ' || b.subtitle, ''),
                b.author || COALESCE(' ' || b.additional_authors, ''),
                COALESCE((SELECT GROUP_CONCAT(s.heading || COALESCE(' -- ' || s.subdivision, ''), ' | ')
                          FROM book_subjects bs JOIN subjects s ON bs.subject_id = s.id
                          WHERE bs.book_id = b.id), ''),
                COALESCE(b.notes, '')
         FROM books b WHERE b.id = ?1",
        params![book_id],
    ).map_err(|e| e.to_string())?;
    Ok(())
}

fn cleanup_orphaned_subjects(conn: &Connection) -> Result<(), String> {
    conn.execute(
        "DELETE FROM subjects WHERE id NOT IN (SELECT DISTINCT subject_id FROM book_subjects)",
        [],
    ).map_err(|e| e.to_string())?;
    Ok(())
}

// --- Tauri Commands ---

/// Validate that required book fields are non-empty after trimming.
fn validate_book_input(book: &BookInput) -> Result<(), String> {
    if book.title.trim().is_empty() {
        return Err("Title is required".to_string());
    }
    if book.author.trim().is_empty() {
        return Err("Author is required".to_string());
    }
    Ok(())
}

#[tauri::command]
fn add_book(db: State<DbState>, book: BookInput) -> Result<i64, String> {
    validate_book_input(&book)?;
    let conn = db.0.lock().map_err(|e| e.to_string())?;

    // Check for duplicate ISBN
    if let Some(ref isbn) = book.isbn {
        let isbn_trimmed = isbn.trim();
        if !isbn_trimmed.is_empty() {
            let existing: Option<String> = conn.query_row(
                "SELECT title FROM books WHERE isbn = ?1",
                params![isbn_trimmed],
                |row| row.get(0),
            ).ok();
            if let Some(title) = existing {
                return Err(format!("A book with this ISBN is already in the catalog: \"{}\"", title));
            }
        }
    }

    conn.execute_batch("BEGIN").map_err(|e| e.to_string())?;

    let result = (|| -> Result<i64, String> {
        conn.execute(
            "INSERT INTO books (title, subtitle, author, additional_authors, publisher, pub_place,
             pub_year, edition, pages, height_cm, isbn, lcc_call_number, lcc_class, lcc_subclass,
             notes, date_acquired, date_read)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)",
            params![
                book.title, book.subtitle, book.author, book.additional_authors,
                book.publisher, book.pub_place, book.pub_year, book.edition,
                book.pages, book.height_cm, book.isbn, book.lcc_call_number,
                book.lcc_class, book.lcc_subclass, book.notes, book.date_acquired,
                book.date_read,
            ],
        ).map_err(|e| e.to_string())?;

        let book_id = conn.last_insert_rowid();
        insert_subjects(&conn, book_id, &book.subjects)?;
        generate_catalog_cards(&conn, book_id)?;
        // Rebuild FTS after subjects are in place (single write, not N+2 trigger rewrites)
        rebuild_fts_for_book(&conn, book_id)?;

        Ok(book_id)
    })();

    match result {
        Ok(id) => {
            conn.execute_batch("COMMIT").map_err(|e| e.to_string())?;
            Ok(id)
        }
        Err(e) => {
            let _ = conn.execute_batch("ROLLBACK");
            Err(e)
        }
    }
}

#[tauri::command]
fn update_book(db: State<DbState>, id: i64, book: BookInput) -> Result<(), String> {
    validate_book_input(&book)?;
    let conn = db.0.lock().map_err(|e| e.to_string())?;

    conn.execute_batch("BEGIN").map_err(|e| e.to_string())?;

    let result = (|| -> Result<(), String> {
        conn.execute(
            "UPDATE books SET title=?1, subtitle=?2, author=?3, additional_authors=?4,
             publisher=?5, pub_place=?6, pub_year=?7, edition=?8, pages=?9, height_cm=?10,
             isbn=?11, lcc_call_number=?12, lcc_class=?13, lcc_subclass=?14, notes=?15,
             date_acquired=?16, date_read=?17 WHERE id=?18",
            params![
                book.title, book.subtitle, book.author, book.additional_authors,
                book.publisher, book.pub_place, book.pub_year, book.edition,
                book.pages, book.height_cm, book.isbn, book.lcc_call_number,
                book.lcc_class, book.lcc_subclass, book.notes, book.date_acquired,
                book.date_read, id,
            ],
        ).map_err(|e| e.to_string())?;

        // Replace subjects atomically within transaction
        conn.execute("DELETE FROM book_subjects WHERE book_id = ?1", params![id])
            .map_err(|e| e.to_string())?;

        insert_subjects(&conn, id, &book.subjects)?;
        generate_catalog_cards(&conn, id)?;
        // Rebuild FTS after subjects are in place (single write, not N+2 trigger rewrites)
        rebuild_fts_for_book(&conn, id)?;

        cleanup_orphaned_subjects(&conn)?;

        Ok(())
    })();

    match result {
        Ok(()) => {
            conn.execute_batch("COMMIT").map_err(|e| e.to_string())?;
            Ok(())
        }
        Err(e) => {
            let _ = conn.execute_batch("ROLLBACK");
            Err(e)
        }
    }
}

/// Shared helper: insert subjects for a book (used by add_book and update_book)
/// Normalizes NULL subdivisions to empty strings for consistent UNIQUE matching.
fn insert_subjects(conn: &Connection, book_id: i64, subjects: &[SubjectInput]) -> Result<(), String> {
    for (i, subj) in subjects.iter().enumerate() {
        // Normalize NULL subdivision to empty string so UNIQUE(heading, subdivision) works correctly
        let subdivision = subj.subdivision.as_deref().unwrap_or("");

        conn.execute(
            "INSERT OR IGNORE INTO subjects (heading, subdivision) VALUES (?1, ?2)",
            params![subj.heading, subdivision],
        ).map_err(|e| e.to_string())?;

        let subject_id: i64 = conn.query_row(
            "SELECT id FROM subjects WHERE heading = ?1 AND subdivision = ?2",
            params![subj.heading, subdivision],
            |row| row.get(0),
        ).map_err(|e| e.to_string())?;

        conn.execute(
            "INSERT INTO book_subjects (book_id, subject_id, position) VALUES (?1, ?2, ?3)",
            params![book_id, subject_id, i as i64],
        ).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
fn mark_book_read(db: State<DbState>, id: i64, date_read: String) -> Result<(), String> {
    let conn = db.0.lock().map_err(|e| e.to_string())?;
    conn.execute(
        "UPDATE books SET date_read = ?1, modified_at = datetime('now') WHERE id = ?2",
        params![date_read, id],
    ).map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
fn mark_book_unread(db: State<DbState>, id: i64) -> Result<(), String> {
    let conn = db.0.lock().map_err(|e| e.to_string())?;
    conn.execute(
        "UPDATE books SET date_read = NULL, modified_at = datetime('now') WHERE id = ?1",
        params![id],
    ).map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
fn delete_book(db: State<DbState>, id: i64) -> Result<(), String> {
    let conn = db.0.lock().map_err(|e| e.to_string())?;

    conn.execute_batch("BEGIN").map_err(|e| e.to_string())?;

    let result = (|| -> Result<(), String> {
        conn.execute("DELETE FROM books WHERE id = ?1", params![id])
            .map_err(|e| e.to_string())?;
        cleanup_orphaned_subjects(&conn)?;
        Ok(())
    })();

    match result {
        Ok(()) => {
            conn.execute_batch("COMMIT").map_err(|e| e.to_string())?;
            Ok(())
        }
        Err(e) => {
            let _ = conn.execute_batch("ROLLBACK");
            Err(e)
        }
    }
}

#[tauri::command]
fn get_book(db: State<DbState>, id: i64) -> Result<Book, String> {
    let conn = db.0.lock().map_err(|e| e.to_string())?;
    let book = conn.query_row(
        "SELECT id, title, subtitle, author, additional_authors, publisher, pub_place,
                pub_year, edition, pages, height_cm, isbn, lcc_call_number, lcc_class,
                lcc_subclass, notes, date_acquired, date_read
         FROM books WHERE id = ?1",
        params![id],
        book_from_row,
    ).map_err(|e| e.to_string())?;

    let subjects = load_subjects_for_book(&conn, id)?;
    let collections = load_collections_for_book(&conn, id)?;

    Ok(Book { subjects, collections, ..book })
}

#[tauri::command]
fn get_all_books(db: State<DbState>) -> Result<Vec<Book>, String> {
    let conn = db.0.lock().map_err(|e| e.to_string())?;
    let mut stmt = conn.prepare(
        "SELECT id, title, subtitle, author, additional_authors, publisher, pub_place,
                pub_year, edition, pages, height_cm, isbn, lcc_call_number, lcc_class,
                lcc_subclass, notes, date_acquired, date_read
         FROM books ORDER BY author, title"
    ).map_err(|e| e.to_string())?;

    let mut books: Vec<Book> = stmt.query_map([], book_from_row)
        .map_err(|e| e.to_string())?
      .collect::<Result<Vec<_>, _>>()
      .map_err(|e| e.to_string())?;

    // Batch-load subjects for all books
    let book_ids: Vec<i64> = books.iter().map(|b| b.id).collect();
    let mut subjects_map = load_subjects_for_books(&conn, &book_ids)?;

    for book in books.iter_mut() {
        book.subjects = subjects_map.remove(&book.id).unwrap_or_default();
    }

    Ok(books)
}

#[tauri::command]
fn get_catalog_cards(db: State<DbState>, card_type: String) -> Result<Vec<CatalogCard>, String> {
    let conn = db.0.lock().map_err(|e| e.to_string())?;
    let mut stmt = conn.prepare(
        "SELECT cc.id, cc.book_id, cc.card_type, cc.heading_text, cc.filing_key,
                b.title, b.subtitle, b.author, b.additional_authors,
                b.publisher, b.pub_place, b.pub_year, b.edition,
                b.pages, b.height_cm, b.isbn, b.lcc_call_number, b.date_read
         FROM catalog_cards cc
         JOIN books b ON cc.book_id = b.id
         WHERE cc.card_type = ?1
         ORDER BY cc.filing_key"
    ).map_err(|e| e.to_string())?;

    let mut cards: Vec<CatalogCard> = stmt.query_map(params![card_type], catalog_card_from_row)
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;

    // Batch-load subjects (clone, not remove — multiple cards can share a book_id)
    let book_ids: Vec<i64> = cards.iter().map(|c| c.book_id).collect();
    let subjects_map = load_subjects_for_books(&conn, &book_ids)?;
    for card in cards.iter_mut() {
        card.subjects = subjects_map.get(&card.book_id).cloned().unwrap_or_default();
    }

    Ok(cards)
}

#[tauri::command]
fn get_drawer_dividers(db: State<DbState>, card_type: String) -> Result<Vec<DrawerDivider>, String> {
    let conn = db.0.lock().map_err(|e| e.to_string())?;
    let mut stmt = conn.prepare(
        "SELECT UPPER(SUBSTR(filing_key, 1, 1)) AS letter, COUNT(*) AS cnt
         FROM catalog_cards WHERE card_type = ?1
         GROUP BY letter ORDER BY letter"
    ).map_err(|e| e.to_string())?;

    let results: Vec<DrawerDivider> = stmt.query_map(params![card_type], |row| {
        Ok(DrawerDivider {
            label: row.get(0)?,
            count: row.get(1)?,
        })
    }).map_err(|e| e.to_string())?
      .collect::<Result<Vec<_>, _>>()
      .map_err(|e| e.to_string())?;

    Ok(results)
}

#[tauri::command]
fn get_cards_by_letter(db: State<DbState>, card_type: String, letter: String) -> Result<Vec<CatalogCard>, String> {
    let conn = db.0.lock().map_err(|e| e.to_string())?;
    let pattern = format!("{}%", letter.to_lowercase());
    let mut stmt = conn.prepare(
        "SELECT cc.id, cc.book_id, cc.card_type, cc.heading_text, cc.filing_key,
                b.title, b.subtitle, b.author, b.additional_authors,
                b.publisher, b.pub_place, b.pub_year, b.edition,
                b.pages, b.height_cm, b.isbn, b.lcc_call_number, b.date_read
         FROM catalog_cards cc
         JOIN books b ON cc.book_id = b.id
         WHERE cc.card_type = ?1 AND cc.filing_key LIKE ?2
         ORDER BY cc.filing_key"
    ).map_err(|e| e.to_string())?;

    let mut cards: Vec<CatalogCard> = stmt.query_map(params![card_type, pattern], catalog_card_from_row)
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;

    // Batch-load subjects (clone, not remove — multiple cards can share a book_id)
    let book_ids: Vec<i64> = cards.iter().map(|c| c.book_id).collect();
    let subjects_map = load_subjects_for_books(&conn, &book_ids)?;
    for card in cards.iter_mut() {
        card.subjects = subjects_map.get(&card.book_id).cloned().unwrap_or_default();
    }

    Ok(cards)
}

/// Sanitize user input for FTS5 query syntax.
/// Strips FTS5 operators and special characters, then builds prefix queries.
fn sanitize_fts_query(query: &str) -> String {
    query.split_whitespace()
        .map(|w| {
            // Strip characters that are FTS5 syntax: " ( ) { } ^ * :
            let cleaned: String = w.chars()
                .filter(|c| c.is_alphanumeric() || *c == '-' || *c == '\'')
                .collect();
            cleaned
        })
        .filter(|w| {
            // Drop FTS5 keywords and empty tokens
            let upper = w.to_uppercase();
            !w.is_empty() && upper != "AND" && upper != "OR" && upper != "NOT" && upper != "NEAR"
        })
        .map(|w| format!("\"{}\"*", w))  // Quote each term to prevent operator interpretation
        .collect::<Vec<_>>()
        .join(" ")
}

/// Search and return full catalog cards (main entry) for matched books.
/// This avoids fetching ALL cards and filtering client-side.
#[tauri::command]
fn search_catalog_cards(db: State<DbState>, query: String) -> Result<Vec<CatalogCard>, String> {
    let conn = db.0.lock().map_err(|e| e.to_string())?;

    let fts_query = sanitize_fts_query(&query);
    if fts_query.is_empty() {
        return Ok(vec![]);
    }

    let mut stmt = conn.prepare(
        "SELECT cc.id, cc.book_id, cc.card_type, cc.heading_text, cc.filing_key,
                b.title, b.subtitle, b.author, b.additional_authors,
                b.publisher, b.pub_place, b.pub_year, b.edition,
                b.pages, b.height_cm, b.isbn, b.lcc_call_number, b.date_read
         FROM catalog_cards cc
         JOIN books b ON cc.book_id = b.id
         JOIN books_fts fts ON fts.rowid = b.id
         WHERE cc.card_type = 'main' AND books_fts MATCH ?1
         ORDER BY fts.rank
         LIMIT 50"
    ).map_err(|e| e.to_string())?;

    let mut cards: Vec<CatalogCard> = stmt.query_map(params![fts_query], catalog_card_from_row)
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;

    // Batch-load subjects (clone, not remove — multiple cards can share a book_id)
    let book_ids: Vec<i64> = cards.iter().map(|c| c.book_id).collect();
    let subjects_map = load_subjects_for_books(&conn, &book_ids)?;
    for card in cards.iter_mut() {
        card.subjects = subjects_map.get(&card.book_id).cloned().unwrap_or_default();
    }

    Ok(cards)
}

#[tauri::command]
fn get_subjects(db: State<DbState>) -> Result<Vec<Subject>, String> {
    let conn = db.0.lock().map_err(|e| e.to_string())?;
    let mut stmt = conn.prepare(
        "SELECT s.id, s.heading, s.subdivision, COUNT(bs.book_id) AS book_count
         FROM subjects s
         LEFT JOIN book_subjects bs ON s.id = bs.subject_id
         GROUP BY s.id
         ORDER BY s.heading, s.subdivision"
    ).map_err(|e| e.to_string())?;

    let results: Vec<Subject> = stmt.query_map([], |row| {
        Ok(Subject {
            id: row.get(0)?,
            heading: row.get(1)?,
            subdivision: row.get(2)?,
            book_count: row.get(3)?,
        })
    }).map_err(|e| e.to_string())?
      .collect::<Result<Vec<_>, _>>()
      .map_err(|e| e.to_string())?;

    Ok(results)
}

#[tauri::command]
fn get_collections(db: State<DbState>) -> Result<Vec<Collection>, String> {
    let conn = db.0.lock().map_err(|e| e.to_string())?;
    let mut stmt = conn.prepare(
        "SELECT c.id, c.name, c.description, COUNT(bc.book_id) AS book_count
         FROM collections c
         LEFT JOIN book_collections bc ON c.id = bc.collection_id
         GROUP BY c.id
         ORDER BY c.name"
    ).map_err(|e| e.to_string())?;

    let results: Vec<Collection> = stmt.query_map([], |row| {
        Ok(Collection {
            id: row.get(0)?,
            name: row.get(1)?,
            description: row.get(2)?,
            book_count: row.get(3)?,
        })
    }).map_err(|e| e.to_string())?
      .collect::<Result<Vec<_>, _>>()
      .map_err(|e| e.to_string())?;

    Ok(results)
}

#[tauri::command]
fn create_collection(db: State<DbState>, name: String, description: Option<String>) -> Result<i64, String> {
    let conn = db.0.lock().map_err(|e| e.to_string())?;
    conn.execute(
        "INSERT INTO collections (name, description) VALUES (?1, ?2)",
        params![name, description],
    ).map_err(|e| e.to_string())?;
    Ok(conn.last_insert_rowid())
}

#[tauri::command]
fn assign_book_collection(db: State<DbState>, book_id: i64, collection_id: i64) -> Result<(), String> {
    let conn = db.0.lock().map_err(|e| e.to_string())?;
    conn.execute(
        "INSERT OR IGNORE INTO book_collections (book_id, collection_id) VALUES (?1, ?2)",
        params![book_id, collection_id],
    ).map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
fn remove_book_collection(db: State<DbState>, book_id: i64, collection_id: i64) -> Result<(), String> {
    let conn = db.0.lock().map_err(|e| e.to_string())?;
    conn.execute(
        "DELETE FROM book_collections WHERE book_id = ?1 AND collection_id = ?2",
        params![book_id, collection_id],
    ).map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
fn get_stats(db: State<DbState>) -> Result<Stats, String> {
    let conn = db.0.lock().map_err(|e| e.to_string())?;

    let total_books: i64 = conn.query_row("SELECT COUNT(*) FROM books", [], |r| r.get(0))
        .map_err(|e| e.to_string())?;
    let total_subjects: i64 = conn.query_row(
        "SELECT COUNT(DISTINCT subject_id) FROM book_subjects", [], |r| r.get(0)
    ).map_err(|e| e.to_string())?;
    let total_collections: i64 = conn.query_row("SELECT COUNT(*) FROM collections", [], |r| r.get(0))
        .map_err(|e| e.to_string())?;

    let books_read: i64 = conn.query_row(
        "SELECT COUNT(*) FROM books WHERE date_read IS NOT NULL", [], |r| r.get(0)
    ).map_err(|e| e.to_string())?;
    let books_unread: i64 = total_books - books_read;

    // Books by LCC class
    let mut stmt = conn.prepare(
        "SELECT COALESCE(lcc_class, 'Unclassified'), COUNT(*) FROM books GROUP BY lcc_class ORDER BY lcc_class"
    ).map_err(|e| e.to_string())?;
    let books_by_lcc_class: Vec<ClassCount> = stmt.query_map([], |row| {
        let class: String = row.get(0)?;
        Ok(ClassCount {
            class_name: lcc_class_name(&class).to_string(),
            class,
            count: row.get(1)?,
        })
    }).map_err(|e| e.to_string())?
      .collect::<Result<Vec<_>, _>>()
      .map_err(|e| e.to_string())?;

    // Books by publication decade
    let mut stmt = conn.prepare(
        "SELECT (CAST(pub_year AS INTEGER) / 10) * 10 AS decade, COUNT(*)
         FROM books WHERE pub_year IS NOT NULL AND pub_year GLOB '[0-9][0-9][0-9][0-9]*'
         GROUP BY decade ORDER BY decade"
    ).map_err(|e| e.to_string())?;
    let books_by_decade: Vec<DecadeCount> = stmt.query_map([], |row| {
        Ok(DecadeCount {
            decade: format!("{}s", row.get::<_, i64>(0)?),
            count: row.get(1)?,
        })
    }).map_err(|e| e.to_string())?
      .collect::<Result<Vec<_>, _>>()
      .map_err(|e| e.to_string())?;

    // Top authors
    let mut stmt = conn.prepare(
        "SELECT author, COUNT(*) AS cnt FROM books GROUP BY author ORDER BY cnt DESC LIMIT 20"
    ).map_err(|e| e.to_string())?;
    let top_authors: Vec<AuthorCount> = stmt.query_map([], |row| {
        Ok(AuthorCount {
            author: row.get(0)?,
            count: row.get(1)?,
        })
    }).map_err(|e| e.to_string())?
      .collect::<Result<Vec<_>, _>>()
      .map_err(|e| e.to_string())?;

    // Acquisitions by month
    let mut stmt = conn.prepare(
        "SELECT SUBSTR(date_acquired, 1, 7) AS month, COUNT(*)
         FROM books WHERE date_acquired IS NOT NULL AND date_acquired != ''
         GROUP BY month ORDER BY month"
    ).map_err(|e| e.to_string())?;
    let acquisitions_by_month: Vec<MonthCount> = stmt.query_map([], |row| {
        Ok(MonthCount {
            month: row.get(0)?,
            count: row.get(1)?,
        })
    }).map_err(|e| e.to_string())?
      .collect::<Result<Vec<_>, _>>()
      .map_err(|e| e.to_string())?;

    // Reading by month
    let mut stmt = conn.prepare(
        "SELECT SUBSTR(date_read, 1, 7) AS month, COUNT(*)
         FROM books WHERE date_read IS NOT NULL AND date_read != ''
         GROUP BY month ORDER BY month"
    ).map_err(|e| e.to_string())?;
    let reading_by_month: Vec<MonthCount> = stmt.query_map([], |row| {
        Ok(MonthCount {
            month: row.get(0)?,
            count: row.get(1)?,
        })
    }).map_err(|e| e.to_string())?
      .collect::<Result<Vec<_>, _>>()
      .map_err(|e| e.to_string())?;

    Ok(Stats {
        total_books,
        total_subjects,
        total_collections,
        books_read,
        books_unread,
        books_by_lcc_class,
        books_by_decade,
        top_authors,
        acquisitions_by_month,
        reading_by_month,
    })
}

#[tauri::command]
fn get_book_count(db: State<DbState>) -> Result<i64, String> {
    let conn = db.0.lock().map_err(|e| e.to_string())?;
    conn.query_row("SELECT COUNT(*) FROM books", [], |r| r.get(0))
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_db_path(path: State<DbPath>) -> String {
    path.0.clone()
}

// --- Book Lookup (Open Library + Library of Congress) ---

/// Invert "Forename Surname" to "Surname, Forename" for catalog convention.
/// Handles simple two-part names; leaves already-inverted names unchanged.
fn invert_author_name(name: &str) -> String {
    let name = name.trim();
    if name.contains(',') {
        return name.to_string(); // Already inverted
    }
    match name.rsplit_once(' ') {
        Some((fore, sur)) => format!("{}, {}", sur, fore),
        None => name.to_string(),
    }
}

/// Normalize a title to sentence case (LoC catalog convention).
/// Lowercases all characters after the first, preserving existing uppercase
/// in single-letter words and acronyms (2+ consecutive capitals like "U.S.").
fn to_sentence_case(s: &str) -> String {
    let s = s.trim();
    if s.is_empty() {
        return String::new();
    }
    let mut result = String::with_capacity(s.len());
    let mut first_char = true;
    for word in s.split_whitespace() {
        if !result.is_empty() {
            result.push(' ');
        }
        if first_char {
            // Keep first word's first char uppercase, lowercase the rest
            let mut chars = word.chars();
            if let Some(c) = chars.next() {
                result.extend(c.to_uppercase());
                result.extend(chars.as_str().to_lowercase().chars());
            }
            first_char = false;
        } else {
            result.push_str(&word.to_lowercase());
        }
    }
    result
}

/// Extract a 4-digit year from a date string like "1991", "May 1991", "January 15, 2003"
fn extract_year(date_str: &str) -> Option<String> {
    date_str.split(|c: char| !c.is_ascii_digit())
        .find(|s| s.len() == 4)
        .map(|s| s.to_string())
}

/// Extract LCC class letter from a call number like "HD9502.U52 Y47 1991"
fn extract_lcc_class(call_number: &str) -> Option<String> {
    let first = call_number.chars().next()?;
    if first.is_ascii_alphabetic() {
        Some(first.to_uppercase().to_string())
    } else {
        None
    }
}

/// Generate a simplified Cutter number from a surname.
/// Uses LC Cutter table conventions: initial letter + 2-3 digits derived from subsequent letters.
fn generate_cutter(surname: &str) -> String {
    let name = surname.trim().to_lowercase();
    let chars: Vec<char> = name.chars().collect();
    if chars.is_empty() {
        return String::new();
    }

    let initial = chars[0].to_uppercase().to_string();
    if chars.len() < 2 {
        return initial;
    }

    // Second letter → first digit
    let second = chars[1];
    let first_digit = if chars[0] == 's' {
        // After initial S
        match second {
            'a' => '2', 'c' | 'b' => '3', 'e' | 'd' => '4',
            'h' | 'i' | 'f' | 'g' => '5', 'm' | 'n' | 'o' | 'p' | 'j' | 'k' | 'l' => '6',
            't' | 'q' | 'r' | 's' => '7', 'u' => '8', _ => '9',
        }
    } else if "aeiou".contains(chars[0]) {
        // After initial vowel
        match second {
            'b' => '2', 'd' | 'c' => '3', 'l' | 'm' | 'e' | 'f' | 'g' | 'h' | 'i' | 'j' | 'k' => '4',
            'n' => '5', 'p' => '6', 'r' | 's' | 'q' => '7', 't' => '8', _ => '9',
        }
    } else {
        // After other consonants
        match second {
            'a' | 'b' | 'c' => '3', 'e' | 'd' => '4', 'i' | 'f' | 'g' | 'h' => '5',
            'o' | 'j' | 'k' | 'l' | 'm' | 'n' => '6', 'u' | 'p' | 'q' | 'r' | 's' | 't' => '7',
            'y' | 'v' | 'w' | 'x' => '8', _ => '9',
        }
    };

    // Third letter → second digit
    let second_digit = if chars.len() > 2 {
        let third = chars[2];
        match third {
            'a' | 'b' | 'c' | 'd' => '3', 'e' | 'f' | 'g' | 'h' => '4',
            'i' | 'j' | 'k' | 'l' => '5', 'm' | 'n' | 'o' => '6',
            'p' | 'q' | 'r' | 's' => '7', 't' | 'u' | 'v' => '8', _ => '9',
        }
    } else {
        '0'
    };

    format!("{}{}{}", initial, first_digit, second_digit)
}

/// Infer a PLCC class letter from Open Library subjects.
/// Maps common subject keywords to LCC class letters.
fn infer_plcc_class(subjects: &[SubjectInput]) -> Option<String> {
    let all_text: String = subjects.iter()
        .map(|s| {
            let mut t = s.heading.to_lowercase();
            if let Some(ref sub) = s.subdivision {
                t.push(' ');
                t.push_str(&sub.to_lowercase());
            }
            t
        })
        .collect::<Vec<_>>()
        .join(" ");

    // Order matters — more specific matches first
    if all_text.contains("music") { return Some("M".into()); }
    if all_text.contains("law") || all_text.contains("legal") || all_text.contains("constitution") { return Some("K".into()); }
    if all_text.contains("medicine") || all_text.contains("medical") { return Some("R".into()); }
    if all_text.contains("military") || all_text.contains("war") || all_text.contains("army") { return Some("U".into()); }
    if all_text.contains("naval") || all_text.contains("navy") { return Some("V".into()); }
    if all_text.contains("agriculture") || all_text.contains("farming") { return Some("S".into()); }
    if all_text.contains("education") || all_text.contains("teaching") || all_text.contains("school") { return Some("L".into()); }
    if all_text.contains("art") || all_text.contains("painting") || all_text.contains("sculpture") { return Some("N".into()); }
    if all_text.contains("bibliography") || all_text.contains("library science") { return Some("Z".into()); }
    if all_text.contains("technology") || all_text.contains("engineering") || all_text.contains("industrial") || all_text.contains("telecommunication") { return Some("T".into()); }
    if all_text.contains("science") || all_text.contains("physics") || all_text.contains("chemistry") || all_text.contains("biology") || all_text.contains("mathematics") { return Some("Q".into()); }
    if all_text.contains("geography") || all_text.contains("anthropology") { return Some("G".into()); }
    if all_text.contains("literature") || all_text.contains("poetry") || all_text.contains("fiction") || all_text.contains("novel") || all_text.contains("language") || all_text.contains("linguistic") { return Some("P".into()); }
    if all_text.contains("politic") || all_text.contains("government") || all_text.contains("democracy") { return Some("J".into()); }
    if all_text.contains("econom") || all_text.contains("sociol") || all_text.contains("social") || all_text.contains("labor") || all_text.contains("commerce") || all_text.contains("industr") { return Some("H".into()); }
    if all_text.contains("america") || all_text.contains("united states") { return Some("E".into()); }
    if all_text.contains("history") || all_text.contains("historiograph") { return Some("D".into()); }
    if all_text.contains("philosophy") || all_text.contains("psychology") || all_text.contains("religion") || all_text.contains("ethics") { return Some("B".into()); }

    None
}

/// Generate a PLCC call number: {class} .{cutter} {year}
fn generate_plcc_call_number(author: Option<&str>, year: Option<&str>, subjects: &[SubjectInput]) -> (Option<String>, Option<String>) {
    let class = infer_plcc_class(subjects);
    let cutter = author.map(|a| {
        // Extract surname (before comma if inverted, last word otherwise)
        let surname = if let Some(idx) = a.find(',') {
            &a[..idx]
        } else {
            a.rsplit_once(' ').map(|(_, s)| s).unwrap_or(a)
        };
        generate_cutter(surname)
    });

    match (&class, &cutter) {
        (Some(c), Some(cut)) => {
            let call = if let Some(y) = year {
                format!("{} .{} {}", c, cut, y)
            } else {
                format!("{} .{}", c, cut)
            };
            (Some(call), Some(c.clone()))
        }
        _ => (None, class)
    }
}

/// Parse LoC subject strings into SubjectInput by splitting on " -- "
fn parse_loc_subjects(subjects: &[String]) -> Vec<SubjectInput> {
    subjects.iter().map(|s| {
        let parts: Vec<&str> = s.splitn(2, " -- ").collect();
        SubjectInput {
            heading: parts[0].trim().to_string(),
            subdivision: if parts.len() > 1 {
                Some(parts[1].trim().to_string())
            } else {
                None
            },
        }
    }).collect()
}

#[tauri::command]
async fn lookup_isbn(isbn: String) -> Result<LookupResult, String> {
    // Clean ISBN: strip hyphens, spaces
    let isbn_clean: String = isbn.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    if isbn_clean.is_empty() {
        return Err("ISBN is required".to_string());
    }

    let mut headers = reqwest::header::HeaderMap::new();
    headers.insert(
        reqwest::header::USER_AGENT,
        reqwest::header::HeaderValue::from_static("PenneyCardCatalog/0.1 (personal library app)"),
    );
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .default_headers(headers)
        .build()
        .map_err(|e| format!("HTTP client error: {}", e))?;

    let mut warnings: Vec<String> = Vec::new();

    // --- Open Library: ISBN lookup ---
    let ol_url = format!("https://openlibrary.org/isbn/{}.json", isbn_clean);
    let ol_result = client.get(&ol_url)
        .send().await
        .map_err(|e| format!("Open Library request failed: {}", e))?;

    if !ol_result.status().is_success() {
        return Err(format!("Book not found in Open Library (ISBN: {})", isbn_clean));
    }

    let edition: OLEdition = ol_result.json().await
        .map_err(|e| format!("Failed to parse Open Library response: {}", e))?;

    // --- Parallel phase: author lookups, works endpoint, LoC search ---

    // Build author lookup futures
    let author_keys: Vec<String> = edition.authors.as_ref()
        .map(|authors| {
            authors.iter().take(5)
                .filter_map(|a| a.key.clone())
                .collect()
        })
        .unwrap_or_default();

    let author_futures: Vec<_> = author_keys.iter().map(|key| {
        let client = client.clone();
        let url = format!("https://openlibrary.org{}.json", key);
        async move {
            match client.get(&url)
                .send().await
            {
                Ok(resp) => match resp.json::<OLAuthor>().await {
                    Ok(author) => Ok(author.name),
                    Err(e) => Err(format!("Failed to parse author: {}", e)),
                },
                Err(e) => Err(format!("Author lookup failed: {}", e)),
            }
        }
    }).collect();

    // Build works endpoint future
    let works_key = edition.works.as_ref()
        .and_then(|w| w.first())
        .and_then(|wr| wr.key.clone());

    let works_client = client.clone();
    let works_future = async move {
        if let Some(key) = works_key {
            let url = format!("https://openlibrary.org{}.json", key);
            match works_client.get(&url)
                .send().await
            {
                Ok(resp) => match resp.json::<OLWork>().await {
                    Ok(work) => Ok(work.subjects.unwrap_or_default()),
                    Err(_) => Ok(vec![]),
                },
                Err(_) => Ok(vec![]),
            }
        } else {
            Ok::<Vec<String>, String>(vec![])
        }
    };

    // Build LoC search future
    let loc_client = client.clone();
    let loc_isbn = isbn_clean.clone();
    let loc_future = async move {
        let url = format!("https://www.loc.gov/search/?q={}&fo=json", loc_isbn);
        match loc_client.get(&url)
            .send().await
        {
            Ok(resp) => match resp.json::<LOCSearchResponse>().await {
                Ok(loc_response) => Ok(Some(loc_response)),
                Err(e) => Err(format!("Failed to parse LoC response: {}", e)),
            },
            Err(e) => Err(format!("Library of Congress request failed: {}", e)),
        }
    };

    // Fire all requests concurrently
    let (author_results, works_result, loc_result) = tokio::join!(
        futures::future::join_all(author_futures),
        works_future,
        loc_future,
    );

    // Process author results
    let mut author_names: Vec<String> = Vec::new();
    let mut author_failures = 0;
    for result in author_results {
        match result {
            Ok(Some(name)) => author_names.push(name),
            Ok(None) => author_failures += 1,
            Err(_) => author_failures += 1,
        }
    }
    if author_failures > 0 && author_names.is_empty() {
        warnings.push("Author lookup failed — enter the author name manually".to_string());
    } else if author_failures > 0 {
        warnings.push(format!("{} author name(s) could not be resolved", author_failures));
    }

    // Invert author names to "Surname, Forename"
    let author = author_names.first().map(|n| invert_author_name(n));
    let additional_authors = if author_names.len() > 1 {
        Some(author_names[1..].iter()
            .map(|n| invert_author_name(n))
            .collect::<Vec<_>>()
            .join("; "))
    } else {
        None
    };

    // Get best ISBN (prefer 13-digit)
    let best_isbn = edition.isbn_13.as_ref().and_then(|v| v.first().cloned())
        .or_else(|| edition.isbn_10.as_ref().and_then(|v| v.first().cloned()))
        .unwrap_or(isbn_clean.clone());

    // Extract year from publish_date
    let pub_year = edition.publish_date.as_deref().and_then(extract_year);

    // Process works subjects
    let ol_subjects = works_result.unwrap_or_default();

    // Process LoC results
    let mut lcc_call_number: Option<String> = None;
    let mut loc_subjects: Vec<SubjectInput> = Vec::new();

    match loc_result {
        Ok(Some(loc_response)) => {
            if let Some(results) = loc_response.results {
                if let Some(first) = results.first() {
                    if let Some(ref cns) = first.call_number {
                        lcc_call_number = cns.first().cloned();
                    }
                    if let Some(ref subjects) = first.subject {
                        loc_subjects = parse_loc_subjects(subjects);
                    }
                }
            }
        }
        Ok(None) => {} // no response body
        Err(e) => {
            warnings.push(format!("LoC unavailable — call number may be missing ({})", e));
        }
    }

    // Use LoC subjects if available, otherwise convert Open Library subjects
    // Cap at 10 to keep catalog cards readable
    let subjects: Vec<SubjectInput> = if !loc_subjects.is_empty() {
        loc_subjects
    } else {
        parse_loc_subjects(&ol_subjects)
    }.into_iter().take(10).collect();

    // If LoC provided a call number, use it; otherwise generate a PLCC call number
    let (final_call_number, final_class) = if lcc_call_number.is_some() {
        let cls = lcc_call_number.as_deref().and_then(extract_lcc_class);
        (lcc_call_number, cls)
    } else {
        generate_plcc_call_number(author.as_deref(), pub_year.as_deref(), &subjects)
    };

    Ok(LookupResult {
        title: edition.title.map(|t| to_sentence_case(&t)),
        subtitle: edition.subtitle.map(|s| to_sentence_case(&s)),
        author,
        additional_authors,
        publisher: edition.publishers.and_then(|v| v.into_iter().next()),
        pub_place: edition.publish_places.and_then(|v| v.into_iter().next()),
        pub_year,
        pages: edition.number_of_pages,
        isbn: Some(best_isbn),
        lcc_call_number: final_call_number,
        lcc_class: final_class,
        subjects,
        warnings,
    })
}

// --- App Entry ---

pub fn run() {
    let db_path = dirs_next::data_dir()
        .unwrap_or_else(|| std::path::PathBuf::from("."))
        .join("com.penneyresearch.cardcatalog")
        .join("cardcatalog.db");

    if let Some(parent) = db_path.parent() {
        std::fs::create_dir_all(parent).expect("Failed to create data directory");
    }

    let db_path_str = db_path.to_string_lossy().to_string();
    let conn = Connection::open(&db_path).expect("Failed to open database");
    init_db(&conn).expect("Failed to initialize database");

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(DbState(Mutex::new(conn)))
        .manage(DbPath(db_path_str))
        .setup(|app| {
            if cfg!(debug_assertions) {
                app.handle().plugin(
                    tauri_plugin_log::Builder::default()
                        .level(log::LevelFilter::Info)
                        .build(),
                )?;
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            add_book,
            update_book,
            mark_book_read,
            mark_book_unread,
            delete_book,
            get_book,
            get_all_books,
            get_catalog_cards,
            get_drawer_dividers,
            get_cards_by_letter,
            search_catalog_cards,
            get_subjects,
            get_collections,
            create_collection,
            assign_book_collection,
            remove_book_collection,
            get_stats,
            get_book_count,
            get_db_path,
            lookup_isbn,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
