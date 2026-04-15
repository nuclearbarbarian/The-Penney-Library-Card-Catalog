// The Penney Library Card Catalog — app.js v1
// Vanilla JS, no frameworks, no build step.

const { invoke } = window.__TAURI__.core;

// --- State ---
let currentView = 'catalog';
let currentCardType = 'main';
let currentLetter = null;
let expandedCardId = null;
let editingBookId = null;
let editingBookDateRead = null;

// --- Helpers ---

const _escapeDiv = document.createElement('div');
function escapeHtml(str) {
    if (!str) return '';
    _escapeDiv.textContent = str;
    return _escapeDiv.innerHTML;
}

function $(id) { return document.getElementById(id); }

// --- Init ---

document.addEventListener('DOMContentLoaded', async () => {
    // Nav buttons
    document.querySelectorAll('.nav-btn').forEach(btn => {
        btn.addEventListener('click', () => switchView(btn.dataset.view));
    });

    // Card type selector
    document.querySelectorAll('.view-btn').forEach(btn => {
        btn.addEventListener('click', () => switchCardType(btn.dataset.cardType));
    });

    // Search
    let searchTimeout;
    $('searchInput').addEventListener('input', (e) => {
        clearTimeout(searchTimeout);
        searchTimeout = setTimeout(() => handleSearch(e.target.value), 300);
    });

    // Add book button
    $('addBookBtn').addEventListener('click', () => openForm());

    // ISBN Lookup
    $('lookupBtn').addEventListener('click', handleLookup);
    $('lookupISBN').addEventListener('keydown', (e) => {
        if (e.key === 'Enter') { e.preventDefault(); handleLookup(); }
    });

    // Form
    $('bookForm').addEventListener('submit', handleFormSubmit);
    $('formCancelBtn').addEventListener('click', closeForm);
    $('addSubjectBtn').addEventListener('click', () => addSubjectRow());

    // Close overlays on background click
    $('formOverlay').addEventListener('click', (e) => {
        if (e.target === $('formOverlay')) closeForm();
    });

    // Escape key closes overlays
    document.addEventListener('keydown', (e) => {
        if (e.key === 'Escape') {
            if ($('confirmOverlay').classList.contains('visible')) {
                $('confirmOverlay').classList.remove('visible');
                pendingDeleteId = null;
            } else if ($('formOverlay').classList.contains('visible')) {
                closeForm();
            }
        }
    });

    // Auto-detect LCC class from call number
    $('formCallNumber').addEventListener('input', (e) => {
        const cn = e.target.value.trim();
        if (cn) {
            const match = cn.match(/^([A-Z]{1,3})/i);
            if (match) {
                const cls = match[1].charAt(0).toUpperCase();
                $('formLccClass').value = cls;
            }
        }
    });

    // Load initial data
    try {
        const dbPath = await invoke('get_db_path');
        $('dbPath').textContent = dbPath;
    } catch (e) {
        $('dbPath').textContent = 'unknown';
    }

    await loadDrawer();
});

// --- View Switching ---

function switchView(view) {
    currentView = view;
    document.querySelectorAll('.nav-btn').forEach(b => b.classList.toggle('active', b.dataset.view === view));
    $('catalogView').style.display = view === 'catalog' ? '' : 'none';
    $('statsView').style.display = view === 'stats' ? '' : 'none';
    $('searchBar').style.display = view === 'catalog' ? '' : 'none';

    if (view === 'stats') loadStats();
}

function switchCardType(type) {
    currentCardType = type;
    currentLetter = null;
    document.querySelectorAll('.view-btn').forEach(b => b.classList.toggle('active', b.dataset.cardType === type));
    loadDrawer();
}

// --- Card Drawer ---

async function loadDrawer() {
    try {
        // Fetch dividers, book count, and cards in parallel
        const cardsPromise = currentLetter
            ? invoke('get_cards_by_letter', { cardType: currentCardType, letter: currentLetter.toLowerCase() })
            : invoke('get_catalog_cards', { cardType: currentCardType });

        const [dividers, bookTotal, cards] = await Promise.all([
            invoke('get_drawer_dividers', { cardType: currentCardType }),
            invoke('get_book_count').catch(() => null),
            cardsPromise,
        ]);

        const tabsEl = $('drawerTabs');
        tabsEl.innerHTML = '';

        // Show "ALL" tab
        const allBtn = document.createElement('button');
        allBtn.className = 'drawer-tab' + (currentLetter === null ? ' active' : '');
        allBtn.innerHTML = 'ALL';
        allBtn.addEventListener('click', () => {
            currentLetter = null;
            loadDrawer();
        });
        tabsEl.appendChild(allBtn);

        for (const div of dividers) {
            const btn = document.createElement('button');
            btn.className = 'drawer-tab' + (currentLetter === div.label ? ' active' : '');
            btn.innerHTML = `${escapeHtml(div.label)}<span class="tab-count">${div.count}</span>`;
            btn.addEventListener('click', () => {
                currentLetter = div.label;
                loadDrawer();
            });
            tabsEl.appendChild(btn);
        }

        // Show actual book count
        if (bookTotal !== null) {
            $('bookCount').textContent = `${bookTotal} book${bookTotal !== 1 ? 's' : ''}`;
        } else {
            $('bookCount').textContent = '';
        }

        // Set drawer label
        if (currentLetter) {
            $('drawerLabel').textContent = currentLetter;
        } else {
            const typeLabels = { main: 'All Authors', title: 'All Titles', subject: 'All Subjects' };
            $('drawerLabel').textContent = typeLabels[currentCardType] || 'All';
        }

        renderCards(cards);
    } catch (e) {
        console.error('Failed to load drawer:', e);
        $('cardList').innerHTML = `<div class="empty-state">Error loading catalog: ${escapeHtml(String(e))}</div>`;
    }
}

// --- Card Rendering (1942-1970 LoC format) ---

function formatCallNumber(callNum) {
    if (!callNum) return '';
    // Split LCC call number into display lines
    // e.g., "HD9502.U52 Y47 1991" -> ["HD", "9502", ".U52", "Y47", "1991"]
    const parts = callNum.match(/([A-Z]+)|(\d+\.?\d*)|(\.[A-Z]\d+)/gi);
    if (!parts) return `<span class="call-line">${escapeHtml(callNum)}</span>`;
    return parts.map(p => `<span class="call-line">${escapeHtml(p)}</span>`).join('');
}

function formatPhysicalDesc(card) {
    const parts = [];
    if (card.pages) parts.push(`${card.pages} p.`);
    if (card.height_cm) parts.push(`${card.height_cm} cm.`);
    return parts.join(' ; ');
}

function formatImprint(card) {
    const parts = [];
    if (card.pub_place) parts.push(card.pub_place);
    if (card.publisher) parts.push(card.publisher);
    let imprint = parts.join(' : ');
    if (card.pub_year) imprint += `, ${card.pub_year}`;
    return imprint;
}

function renderCatalogCard(card) {
    const el = document.createElement('div');
    el.className = `catalog-card card-${card.card_type}`;
    el.dataset.cardId = card.id;
    el.dataset.bookId = card.book_id;

    const isExpanded = expandedCardId === card.id;
    if (isExpanded) el.classList.add('expanded');

    // Build the typed heading for non-main cards
    let headingHtml = '';
    if (card.card_type !== 'main') {
        headingHtml = `<div class="card-typed-heading">${escapeHtml(card.heading_text)}</div>`;
    }

    // Build title + statement of responsibility
    let titleStr = escapeHtml(card.title);
    if (card.subtitle) titleStr += ` : ${escapeHtml(card.subtitle)}`;
    titleStr += ` / ${escapeHtml(card.author)}`;
    if (card.additional_authors) titleStr += ` ; ${escapeHtml(card.additional_authors)}`;
    titleStr += '.';

    // Edition
    let editionStr = '';
    if (card.edition) editionStr = ` -- ${escapeHtml(card.edition)}.`;

    // Imprint
    const imprint = formatImprint(card);
    let imprintStr = imprint ? ` -- ${escapeHtml(imprint)}.` : '';

    // Physical description
    const physDesc = formatPhysicalDesc(card);

    // Tracings
    let tracingsHtml = '';
    if (card.subjects && card.subjects.length > 0) {
        const subjectTracings = card.subjects.map((s, i) => {
            const full = s.subdivision ? `${s.heading} -- ${s.subdivision}` : s.heading;
            return `<span class="subject-tracing">${i + 1}. ${escapeHtml(full)}.</span>`;
        }).join(' ');

        // Added entries (Roman numerals)
        let addedEntries = '';
        let roman = ['I', 'II', 'III', 'IV', 'V', 'VI', 'VII', 'VIII'];
        let addedIdx = 0;
        if (card.card_type !== 'title') {
            addedEntries += ` ${roman[addedIdx++]}. Title.`;
        }
        if (card.additional_authors) {
            card.additional_authors.split(';').forEach(a => {
                const name = a.trim();
                if (name && addedIdx < roman.length) {
                    addedEntries += ` ${roman[addedIdx++]}. ${escapeHtml(name)}.`;
                }
            });
        }

        tracingsHtml = `<div class="card-tracings">${subjectTracings}${addedEntries}</div>`;
    }

    // Detail panel (shown on expand)
    let detailHtml = `<div class="card-detail">`;
    if (card.isbn) detailHtml += `<div class="card-detail-row"><span class="card-detail-label">ISBN</span><span class="card-detail-value">${escapeHtml(card.isbn)}</span></div>`;
    if (card.lcc_call_number) detailHtml += `<div class="card-detail-row"><span class="card-detail-label">Call Number</span><span class="card-detail-value">${escapeHtml(card.lcc_call_number)}</span></div>`;
    const readBtnLabel = card.date_read ? 'Mark unread' : 'Mark as read';
    const readBtnClass = card.date_read ? 'btn card-read-btn' : 'btn btn-primary card-read-btn';
    const readAction = card.date_read ? 'unread' : 'read';
    detailHtml += `<div class="card-actions">
        <button class="${readBtnClass}" data-book-id="${card.book_id}" data-action="${readAction}">${readBtnLabel}</button>
        <button class="btn card-edit-btn" data-book-id="${card.book_id}">Edit</button>
        <button class="btn btn-danger card-delete-btn" data-book-id="${card.book_id}" data-book-title="${escapeHtml(card.title)}">Delete</button>
    </div>`;
    detailHtml += `</div>`;

    el.innerHTML = `
        ${headingHtml}
        <div class="card-body">
            <div class="card-call-number">${formatCallNumber(card.lcc_call_number)}</div>
            <div class="card-biblio">
                <div class="card-main-entry">${escapeHtml(card.author)}.</div>
                <div class="card-title-line">${titleStr}${editionStr}${imprintStr}</div>
                ${physDesc ? `<div class="card-physical">${escapeHtml(physDesc)}</div>` : ''}
                ${card.isbn ? `<div class="card-isbn">ISBN ${escapeHtml(card.isbn)}</div>` : ''}
                ${tracingsHtml}
                <div class="card-hole"></div>
            </div>
            ${card.date_read ? '<div class="card-read-badge">Read</div>' : ''}
        </div>
        ${detailHtml}
    `;

    el.addEventListener('click', async (e) => {
        const readBtn = e.target.closest('.card-read-btn');
        if (readBtn) {
            const bookId = Number(readBtn.dataset.bookId);
            const action = readBtn.dataset.action;
            if (action === 'read') {
                const today = new Date().toISOString().split('T')[0];
                await invoke('mark_book_read', { id: bookId, dateRead: today });
            } else {
                await invoke('mark_book_unread', { id: bookId });
            }
            loadDrawer();
            return;
        }
        const editBtn = e.target.closest('.card-edit-btn');
        if (editBtn) {
            openForm(Number(editBtn.dataset.bookId));
            return;
        }
        const deleteBtn = e.target.closest('.card-delete-btn');
        if (deleteBtn) {
            confirmDeleteBook(Number(deleteBtn.dataset.bookId), deleteBtn.dataset.bookTitle);
            return;
        }
        if (e.target.closest('button')) return;
        toggleCard(card.id);
    });

    return el;
}

function renderCards(cards) {
    const list = $('cardList');
    list.innerHTML = '';

    if (cards.length === 0) {
        list.innerHTML = '<div class="empty-state">No cards filed under this heading.<br>Add a book to begin cataloging.</div>';
        return;
    }

    const fragment = document.createDocumentFragment();
    for (const card of cards) {
        fragment.appendChild(renderCatalogCard(card));
    }
    list.appendChild(fragment);
}

function toggleCard(cardId) {
    expandedCardId = expandedCardId === cardId ? null : cardId;
    document.querySelectorAll('.catalog-card').forEach(el => {
        el.classList.toggle('expanded', Number(el.dataset.cardId) === expandedCardId);
    });
}

// --- Search ---

async function handleSearch(query) {
    if (!query.trim()) {
        loadDrawer();
        return;
    }

    try {
        const cards = await invoke('search_catalog_cards', { query: query.trim() });
        $('drawerLabel').textContent = `Search: "${query}"`;
        $('drawerTabs').querySelectorAll('.drawer-tab').forEach(t => t.classList.remove('active'));

        if (cards.length === 0) {
            $('cardList').innerHTML = '<div class="empty-state">No books match your search.</div>';
            return;
        }

        renderCards(cards);
    } catch (e) {
        console.error('Search failed:', e);
        $('cardList').innerHTML = `<div class="empty-state">Search failed: ${escapeHtml(String(e))}</div>`;
    }
}

// --- Book Form ---

function openForm(bookId) {
    editingBookId = bookId || null;
    $('formTitle').textContent = bookId ? 'Edit Book' : 'Add Book';
    $('formSubmitBtn').textContent = bookId ? 'Save Changes' : 'Add Book';

    // Show lookup section only for new books
    $('lookupSection').style.display = bookId ? 'none' : '';
    $('lookupISBN').value = '';
    $('lookupStatus').textContent = '';
    $('lookupStatus').className = 'lookup-status';

    if (bookId) {
        loadBookIntoForm(bookId);
    } else {
        $('bookForm').reset();
        $('subjectsList').innerHTML = '';
        addSubjectRow();
        // Default date_acquired to today for new books
        $('formDateAcquired').value = new Date().toISOString().split('T')[0];
    }

    $('formOverlay').classList.add('visible');
    if (bookId) {
        $('formAuthor').focus();
    } else {
        $('lookupISBN').focus();
    }
}

function closeForm() {
    $('formOverlay').classList.remove('visible');
    editingBookId = null;
    editingBookDateRead = null;
}

async function handleLookup() {
    const isbn = $('lookupISBN').value.trim();
    if (!isbn) return;

    const statusEl = $('lookupStatus');
    const btn = $('lookupBtn');
    statusEl.textContent = 'Looking up...';
    statusEl.className = 'lookup-status lookup-loading';
    btn.disabled = true;

    try {
        const result = await invoke('lookup_isbn', { isbn });
        prefillForm(result);
        const title = result.title || 'Unknown';
        const author = result.author || 'Unknown';
        let statusMsg = `Found: ${title} by ${author} — review and edit below`;
        if (result.warnings && result.warnings.length > 0) {
            statusMsg += '\n' + result.warnings.join('\n');
            statusEl.textContent = statusMsg;
            statusEl.className = 'lookup-status lookup-warning';
        } else {
            statusEl.textContent = statusMsg;
            statusEl.className = 'lookup-status lookup-success';
        }
    } catch (e) {
        console.error('Lookup failed:', e);
        statusEl.textContent = `Not found: ${e}`;
        statusEl.className = 'lookup-status lookup-error';
    } finally {
        btn.disabled = false;
    }
}

function prefillForm(result) {
    const fieldMap = [
        ['author', 'formAuthor'], ['title', 'formBookTitle'],
        ['subtitle', 'formSubtitle'], ['additional_authors', 'formAdditionalAuthors'],
        ['publisher', 'formPublisher'], ['pub_place', 'formPubPlace'],
        ['pub_year', 'formPubYear'], ['pages', 'formPages'],
        ['isbn', 'formISBN'], ['lcc_call_number', 'formCallNumber'],
        ['lcc_class', 'formLccClass'],
    ];
    for (const [key, id] of fieldMap) {
        if (result[key]) $(id).value = result[key];
    }

    // Populate subjects
    if (result.subjects && result.subjects.length > 0) {
        $('subjectsList').innerHTML = '';
        for (const subj of result.subjects) {
            addSubjectRow(subj.heading, subj.subdivision);
        }
    }
}

async function loadBookIntoForm(bookId) {
    try {
        const book = await invoke('get_book', { id: bookId });
        $('formAuthor').value = book.author;
        $('formBookTitle').value = book.title;
        $('formSubtitle').value = book.subtitle || '';
        $('formAdditionalAuthors').value = book.additional_authors || '';
        $('formPublisher').value = book.publisher || '';
        $('formPubPlace').value = book.pub_place || '';
        $('formPubYear').value = book.pub_year || '';
        $('formEdition').value = book.edition || '';
        $('formPages').value = book.pages || '';
        $('formHeight').value = book.height_cm || '';
        $('formISBN').value = book.isbn || '';
        $('formCallNumber').value = book.lcc_call_number || '';
        $('formLccClass').value = book.lcc_class || '';
        $('formDateAcquired').value = book.date_acquired || '';
        $('formNotes').value = book.notes || '';
        editingBookDateRead = book.date_read || null;

        $('subjectsList').innerHTML = '';
        if (book.subjects.length > 0) {
            for (const subj of book.subjects) {
                addSubjectRow(subj.heading, subj.subdivision);
            }
        } else {
            addSubjectRow();
        }
    } catch (e) {
        console.error('Failed to load book:', e);
    }
}

function addSubjectRow(heading, subdivision) {
    const row = document.createElement('div');
    row.className = 'subject-entry';
    row.innerHTML = `
        <input type="text" class="subject-heading" placeholder="Subject heading" value="${escapeHtml(heading || '')}">
        <input type="text" class="subject-subdivision" placeholder="Subdivision" value="${escapeHtml(subdivision || '')}" style="max-width:200px">
        <button type="button" class="subject-remove" title="Remove">&times;</button>
    `;
    row.querySelector('.subject-remove').addEventListener('click', () => {
        row.remove();
    });
    $('subjectsList').appendChild(row);
}

async function handleFormSubmit(e) {
    e.preventDefault();

    const subjects = [];
    $('subjectsList').querySelectorAll('.subject-entry').forEach(row => {
        const heading = row.querySelector('.subject-heading').value.trim();
        if (heading) {
            subjects.push({
                heading,
                subdivision: row.querySelector('.subject-subdivision').value.trim() || null,
            });
        }
    });

    const bookData = {
        title: $('formBookTitle').value.trim(),
        subtitle: $('formSubtitle').value.trim() || null,
        author: $('formAuthor').value.trim(),
        additional_authors: $('formAdditionalAuthors').value.trim() || null,
        publisher: $('formPublisher').value.trim() || null,
        pub_place: $('formPubPlace').value.trim() || null,
        pub_year: $('formPubYear').value.trim() || null,
        edition: $('formEdition').value.trim() || null,
        pages: $('formPages').value ? parseInt($('formPages').value) : null,
        height_cm: $('formHeight').value ? parseFloat($('formHeight').value) : null,
        isbn: $('formISBN').value.trim() || null,
        lcc_call_number: $('formCallNumber').value.trim() || null,
        lcc_class: $('formLccClass').value || null,
        lcc_subclass: null,
        notes: $('formNotes').value.trim() || null,
        date_acquired: $('formDateAcquired').value || null,
        date_read: editingBookId ? editingBookDateRead : null,
        subjects,
    };

    try {
        if (editingBookId) {
            await invoke('update_book', { id: editingBookId, book: bookData });
        } else {
            await invoke('add_book', { book: bookData });
        }
        closeForm();
        await loadDrawer();
    } catch (e) {
        console.error('Failed to save book:', e);
        alert('Failed to save: ' + e);
    }
}

// --- Delete ---

let pendingDeleteId = null;

function confirmDeleteBook(bookId, title) {
    pendingDeleteId = bookId;
    $('confirmMessage').textContent = `Remove "${title}" from the catalog? This cannot be undone.`;
    $('confirmOverlay').classList.add('visible');
}

$('confirmNo').addEventListener('click', () => {
    $('confirmOverlay').classList.remove('visible');
    pendingDeleteId = null;
});

$('confirmYes').addEventListener('click', async () => {
    if (pendingDeleteId) {
        try {
            await invoke('delete_book', { id: pendingDeleteId });
            $('confirmOverlay').classList.remove('visible');
            pendingDeleteId = null;
            expandedCardId = null;
            await loadDrawer();
        } catch (e) {
            console.error('Delete failed:', e);
        }
    }
});

// --- Statistics ---

async function loadStats() {
    try {
        const stats = await invoke('get_stats');

        // Summary boxes
        $('statsGrid').innerHTML = `
            <div class="stat-box">
                <span class="stat-number">${stats.total_books}</span>
                <div class="stat-label">Books</div>
            </div>
            <div class="stat-box">
                <span class="stat-number">${stats.total_subjects}</span>
                <div class="stat-label">Subjects</div>
            </div>
            <div class="stat-box">
                <span class="stat-number">${stats.books_read} / ${stats.total_books}</span>
                <div class="stat-label">Books Read</div>
            </div>
        `;

        // Charts
        let chartsHtml = '';

        // LCC Class distribution
        if (stats.books_by_lcc_class.length > 0) {
            chartsHtml += renderBarChart(
                'Collection by PLCC Class',
                stats.books_by_lcc_class.map(c => ({
                    label: `${c.class} — ${c.class_name}`,
                    value: c.count
                }))
            );
        }

        // Top authors
        if (stats.top_authors.length > 0) {
            chartsHtml += renderBarChart(
                'Top Authors',
                stats.top_authors.map(a => ({
                    label: a.author,
                    value: a.count
                }))
            );
        }

        // Publication decade
        if (stats.books_by_decade.length > 0) {
            chartsHtml += renderBarChart(
                'Books by Publication Decade',
                stats.books_by_decade.map(d => ({
                    label: d.decade,
                    value: d.count
                }))
            );
        }

        // Acquisitions timeline
        if (stats.acquisitions_by_month.length > 0) {
            chartsHtml += renderBarChart(
                'Acquisitions by Month',
                stats.acquisitions_by_month.map(m => ({
                    label: m.month,
                    value: m.count
                }))
            );
        }


        if (!chartsHtml) {
            chartsHtml = '<div class="empty-state">Add books to see collection statistics.</div>';
        }

        $('statsCharts').innerHTML = chartsHtml;
    } catch (e) {
        console.error('Failed to load stats:', e);
        $('statsCharts').innerHTML = `<div class="empty-state">Error: ${escapeHtml(String(e))}</div>`;
    }
}

function renderBarChart(title, data) {
    const max = Math.max(...data.map(d => d.value), 1);
    const bars = data.map(d => `
        <div class="bar-row">
            <span class="bar-label" title="${escapeHtml(d.label)}">${escapeHtml(d.label)}</span>
            <div class="bar-track">
                <div class="bar-fill" style="width: ${(d.value / max * 100).toFixed(1)}%"></div>
            </div>
            <span class="bar-value">${d.value}</span>
        </div>
    `).join('');

    return `
        <div class="chart-container">
            <div class="chart-title">${escapeHtml(title)}</div>
            <div class="bar-chart">${bars}</div>
        </div>
    `;
}
