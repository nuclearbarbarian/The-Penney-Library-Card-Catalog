# The Penney Library Card Catalog

## What It Is
A desktop application (Tauri 2) that manages a personal book collection as a digital card catalog. Simulates physical Library of Congress catalog cards using 1942-1970 era formatting, filing rules, and visual conventions, styled per the Penney Design System.

## Architecture
- **Tauri 2** — Rust backend with native SQLite, web frontend
- **Vanilla HTML/CSS/JS** — no frameworks, no build step for frontend
- **SQLite + FTS5** — local database with full-text search
- **1942 ALA Filing Rules** — word-by-word alphabetization engine in Rust

## Project Structure
```
The Penney Library Card Catalog/
├── src/                    Frontend (HTML/CSS/JS)
│   ├── index.html
│   ├── style.css
│   └── app.js
├── src-tauri/              Tauri backend (Rust)
│   ├── Cargo.toml
│   ├── tauri.conf.json
│   ├── src/
│   │   ├── main.rs
│   │   └── lib.rs          SQLite commands, filing engine, IPC
│   └── migrations/
│       └── 001_initial.sql  Schema definition
├── CLAUDE.md
└── .gitignore
```

## Data Model
- **Books**: core record — one per physical volume
- **Subjects**: Library of Congress Subject Headings, many-to-many with books
- **Catalog Cards**: virtual cards (main/author, title, subject, added_entry) with pre-computed filing keys
- **Collections**: user-defined groupings (shelves, rooms, etc.)
- **FTS5**: full-text search across titles, authors, subjects, notes

## Filing System
1942 ALA word-by-word rules: "nothing before something," Mc/Mac treated as equivalent, abbreviations spelled out, numerals spelled out in English, initial articles ignored in titles.

## Card Format
1942-1970 LoC printed card conventions: indention system (1st/2nd/3rd), sentence-case titles, ALL CAPS subject headings, Arabic numerals for subject tracings, Roman numerals for added entries. Subject cards have a red top stripe. Pre-ISBD punctuation style.

## Database Location
`~/Library/Application Support/com.penneyresearch.cardcatalog/cardcatalog.db`

## Design System
Penney Design System v1.0 — 1940s American Trade Journal aesthetic.
Full spec: `/Users/emmetpenney/Skills/PenneyDesignSystem/PENNEY-DESIGN-SYSTEM.md`

## Development
```bash
cd "The Penney Library Card Catalog"
cargo tauri dev          # Run in development mode
cargo tauri build        # Build for distribution
```

## Classification System
PLCC (Penney Library Card Catalog Classification) — a simplified scheme using LCC class letters + auto-generated Cutter numbers from author surnames + publication year. Format: `{class} .{cutter} {year}` (e.g., `T .M37 1990`). Generated automatically during ISBN lookup and by the `/catalog-shelve` skill. Not full LCC — no subclass numbers.

## Status
Phases 1–3 complete.
- **Phase 1**: Core catalog — card drawer UI, filing engine, manual book entry, search, statistics
- **Phase 2**: ISBN lookup (in-app via Open Library + LoC APIs), `/catalog-shelve` skill (cover photo ingestion), PLCC call number generation
- **Phase 3**: Read status tracking — `date_read` column, mark read/unread toggle on cards, read badge, Books Read stats + reading timeline chart

## Planned Phases
- **Phase 4**: Collection management, cross-app links, Inquisitor review
