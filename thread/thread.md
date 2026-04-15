# The Penney Library Card Catalog — Twitter Thread

## Tweet 1 (Hook)
📎 Attach: 01_drawer_overview.png

I built a desktop app that simulates a physical Library of Congress card catalog — 1942 ALA filing rules, rod holes, subject tracings, the whole thing.

It manages my personal library. I'm not a programmer. 🧵

## Tweet 2 (Card Format)
📎 Attach: 02_subject_cards.png

Each card follows the 1942-1970 LoC printed card format. Call number left, bibliographic data right, subject tracings at the bottom.

Subject cards get a red top stripe. Title cards get blue. Just like the originals.

## Tweet 3 (Filing Engine)
📎 Attach: 01_drawer_overview.png

The filing engine uses the 1942 ALA word-by-word rules: "nothing before something," Mc and Mac treated as equivalent, numerals spelled out in English, initial articles ignored.

The same system the Library of Congress used for decades.

## Tweet 4 (ISBN Lookup)
📎 Attach: 04_isbn_lookup.png

Adding books: paste an ISBN, the app pulls title, author, publisher, subjects, and classification from Open Library. It generates a call number using PLCC — my own simplified version of Library of Congress Classification.

## Tweet 5 (Statistics)
📎 Attach: 05_statistics.png

10 books cataloged so far. 25 subject headings. The collection skews toward philosophy and technology — which tracks.

The stats view breaks it down by classification, author, publisher, and decade.

## Tweet 6 (Punchline)

Card catalogs were a knowledge technology — a way of making a collection legible to its owner. That's what I wanted: not a reading list, not a spreadsheet, but a catalog. A system for knowing what you have.

## Tweet 7 (Close)

Built with Tauri 2 (Rust backend, vanilla HTML/CSS/JS frontend), SQLite, and @ClaudeAI. No frameworks, no build step. Bibliographic data from @opabordigital.

Design follows my own spec — 1940s American trade journal aesthetic.

---

## Notes

### Screenshot files
- `01_drawer_overview.png` — Card drawer, By Author view (used for Tweets 1 and 3)
- `02_subject_cards.png` — Card drawer, By Subject view with red stripes
- `04_isbn_lookup.png` — Add Book form with ISBN lookup
- `05_statistics.png` — Statistics view with KPIs and bar charts

### Handles to verify
- `@ClaudeAI` — confirm this is the current Anthropic handle
- `@opabordigital` — Open Library's handle; verify before posting (may be `@OpenLibrary_org` or similar)

### Character counts
- Tweet 1: 229 chars (URL would add 23 if included)
- Tweet 2: 213 chars
- Tweet 3: 230 chars
- Tweet 4: 240 chars
- Tweet 5: 196 chars
- Tweet 6: 233 chars
- Tweet 7: 224 chars

All tweets under 280 ✓
Total tweets: 7
