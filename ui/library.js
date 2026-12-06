// Library grid, search, tag filter and tag editor.
'use strict';

let editingBook = null;

function initLibrary() {
  $('#empty-path-form').onsubmit = (e) => { e.preventDefault(); submitPath($('#empty-path')); };
  $('#lib-path-form').onsubmit = (e) => { e.preventDefault(); submitPath($('#lib-path')); };
  $('#search').oninput = renderLibrary;
  $('#tag-filter').onchange = renderLibrary;
  $('#tags-close').onclick = () => $('#tags').close();
  $('#tags').addEventListener('close', renderLibrary);
  $('#tag-input').addEventListener('keydown', (e) => {
    if (e.key === 'Enter') {
      e.preventDefault();
      addTag(e.target.value);
      e.target.value = '';
    }
  });
  $('#grid').addEventListener('click', (e) => {
    const card = e.target.closest('.card');
    if (!card) return;
    const book = App.books[card.dataset.i];
    if (e.target.classList.contains('tag-btn')) openTagEditor(book);
    else openBook(book);
  });
  $('#grid').addEventListener('contextmenu', (e) => {
    const card = e.target.closest('.card');
    if (card) openTagEditor(App.books[card.dataset.i]);
  });
}

// Throws if the folder cannot be read; callers on startup fall back to empty.
async function openLibrary(input, { quiet = false } = {}) {
  let path, books;
  try {
    [path, books] = await invoke('scan_library', { path: input });
  } catch (e) {
    if (!quiet) alert(`Can't open folder:\n${input}\n\n${e}`);
    throw e;
  }
  App.library = path;
  App.books = books;
  App.tags = await invoke('read_tags', { library: path });
  $('#lib-path').value = path;
  $('#search').value = '';
  $('#tag-filter').value = '';
  if (!quiet) recordVisit({ book: null });
  await refreshHistory();
  renderLibrary();
  showView('library');
}

function submitPath(input) {
  const value = input.value.trim();
  if (value) openLibrary(value).catch(() => input.focus());
}

function allTags() {
  const set = new Set();
  for (const list of Object.values(App.tags.books)) list.forEach((t) => set.add(t));
  return [...set].sort((a, b) => a.localeCompare(b));
}

function renderTagFilter() {
  const sel = $('#tag-filter');
  const current = sel.value;
  const tags = allTags();
  sel.replaceChildren(new Option('All tags', ''), ...tags.map((t) => new Option(t, t)));
  sel.value = tags.includes(current) ? current : '';
}

function renderLibrary() {
  renderTagFilter();
  const q = $('#search').value.trim().toLowerCase();
  const tag = $('#tag-filter').value;
  const frag = document.createDocumentFragment();
  let shown = 0;
  App.books.forEach((book, i) => {
    const tags = App.tags.books[book.name] || [];
    if (q && !book.name.toLowerCase().includes(q)) return;
    if (tag && !tags.includes(tag)) return;
    shown++;
    const card = document.createElement('div');
    card.className = 'card';
    card.dataset.i = i;
    const img = document.createElement('img');
    img.loading = 'lazy';
    img.decoding = 'async';
    img.src = fileSrc(book.cover);
    const name = document.createElement('div');
    name.className = 'name';
    name.textContent = book.name;
    name.title = book.name;
    const meta = document.createElement('div');
    meta.className = 'meta';
    const unit = book.chaptered ? 'chapter' : 'page';
    meta.textContent = `${book.count} ${unit}${book.count === 1 ? '' : 's'}`;
    const tagline = document.createElement('div');
    tagline.className = 'tagline';
    tagline.textContent = tags.join(', ');
    const btn = document.createElement('button');
    btn.className = 'tag-btn';
    btn.textContent = 'Tags';
    card.append(img, btn, name, meta, tagline);
    const prog = App.history.books[book.path];
    if (prog) {
      const badge = document.createElement('span');
      badge.className = 'badge';
      badge.textContent = prog.chapter
        ? `${baseName(prog.chapter)} · p${prog.page + 1}`
        : `${prog.page + 1} / ${book.count}`;
      card.append(badge);
    }
    frag.append(card);
  });
  $('#grid').replaceChildren(frag);
  $('#no-books').hidden = shown > 0 || App.books.length > 0;

  const cont = $('#continue');
  const last = App.books.find((b) => b.path === App.history.lastBook);
  cont.hidden = !last;
  if (last) {
    cont.textContent = `Continue: ${last.name}`;
    cont.onclick = () => openBook(last);
  }
}

// ---- Tag editor ----

function openTagEditor(book) {
  editingBook = book;
  $('#tags-title').textContent = `Tags: ${book.name}`;
  $('#tag-error').hidden = true;
  renderTagEditor();
  $('#tags').showModal();
  $('#tag-input').focus();
}

function renderTagEditor() {
  const tags = App.tags.books[editingBook.name] || [];
  $('#tag-chips').replaceChildren(...tags.map((t) => {
    const chip = document.createElement('span');
    chip.className = 'chip';
    chip.textContent = t;
    const x = document.createElement('button');
    x.textContent = '×';
    x.title = 'Remove';
    x.onclick = () => setTags(tags.filter((o) => o !== t));
    chip.append(x);
    return chip;
  }));
  $('#tag-list').replaceChildren(...allTags().map((t) => new Option(t)));
}

function addTag(raw) {
  const t = raw.trim();
  const tags = App.tags.books[editingBook.name] || [];
  if (t && !tags.includes(t)) setTags([...tags, t]);
}

async function setTags(list) {
  try {
    // Re-read first so edits from another window are not overwritten.
    const next = await invoke('read_tags', { library: App.library });
    next.books[editingBook.name] = list;
    await invoke('write_tags', { library: App.library, tags: next });
    App.tags = await invoke('read_tags', { library: App.library });
    $('#tag-error').hidden = true;
  } catch (e) {
    $('#tag-error').textContent = `Couldn't save tags: ${e}`;
    $('#tag-error').hidden = false;
  }
  renderTagEditor();
  renderLibrary();
}
