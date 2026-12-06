// Reader: scroll / single / double page modes, fit + free zoom, keyboard.
'use strict';

const ZOOM_MIN = 0.25;
const ZOOM_MAX = 5;
const ZOOM_STEP = 1.1;

const R = {
  book: null,
  chapters: [],     // [{ name, path }]; a flat book has one
  ci: 0,            // current chapter index
  loading: false,
  pages: [],
  index: 0,
  mode: 'single',   // scroll | single | double
  fit: 'page',      // width | height | page | original
  scale: 1,
  saveTimer: null,
  idleTimer: null,
  scrollRaf: 0,
};

function initReader() {
  $('#back').onclick = closeBook;
  $('#mode').onchange = (e) => setMode(e.target.value);
  $('#fit').onchange = (e) => setFit(e.target.value);
  $('#zoom-in').onclick = () => zoomBy(ZOOM_STEP);
  $('#zoom-out').onclick = () => zoomBy(1 / ZOOM_STEP);
  $('#fullscreen').onclick = toggleFullscreen;
  $('#chapter').onchange = (e) => loadChapter(Number(e.target.value), 0);
  $('#prev-ch').onclick = () => prevChapter(0);
  $('#next-ch').onclick = nextChapter;

  const view = $('#view');
  view.addEventListener('wheel', (e) => {
    if (!e.ctrlKey) return;
    e.preventDefault();
    zoomBy(e.deltaY < 0 ? ZOOM_STEP : 1 / ZOOM_STEP, e.clientX, e.clientY);
  }, { passive: false });
  view.addEventListener('scroll', () => {
    if (R.mode !== 'scroll' || R.scrollRaf) return;
    R.scrollRaf = requestAnimationFrame(() => {
      R.scrollRaf = 0;
      trackScrollPage();
    });
  });
  view.addEventListener('click', (e) => {
    if (R.mode === 'scroll' || e.detail > 1) return;
    const rect = view.getBoundingClientRect();
    if (e.clientX - rect.left < rect.width / 2) prev();
    else next();
  });

  $('#reader').addEventListener('mousemove', wake);
  window.addEventListener('resize', () => { if (R.book) resizeAll(); });
  document.addEventListener('keydown', onKey);
}

function parseZoom(z) {
  const [fit, s] = (z || '').split('@');
  return {
    fit: ['width', 'height', 'page', 'original'].includes(fit) ? fit : null,
    scale: Number(s) > 0 ? Number(s) : 1,
  };
}

async function openBook(book) {
  let chapters;
  try {
    chapters = await invoke('list_chapters', { path: book.path });
  } catch (e) {
    alert(`Can't open "${book.name}":\n${e}`);
    return;
  }
  if (!chapters.length) {
    alert(`"${book.name}" has no images.`);
    return;
  }
  // Resume this book, else carry over the last book's mode and zoom.
  const saved = App.history.books[book.path];
  const last = App.history.books[App.history.lastBook];
  const prefs = saved || last;
  if (prefs && ['scroll', 'single', 'double'].includes(prefs.mode)) R.mode = prefs.mode;
  if (prefs) {
    const z = parseZoom(prefs.zoom);
    if (z.fit) R.fit = z.fit;
    R.scale = z.scale;
  }
  let ci = 0;
  let page = saved ? saved.page : 0;
  if (saved && saved.chapter) {
    ci = chapters.findIndex((c) => c.path === saved.chapter);
    if (ci < 0) [ci, page] = [0, 0];
  }
  R.book = book;
  R.chapters = chapters;
  const multi = chapters.length > 1;
  $('#chapter').replaceChildren(...chapters.map((c, i) => new Option(c.name, i)));
  for (const id of ['#chapter', '#prev-ch', '#next-ch']) $(id).hidden = !multi;
  $('#book-name').textContent = book.name;
  showView('reader');
  if (!(await loadChapter(ci, page))) {
    closeBook();
    return;
  }
  $('#view').focus();
  wake();
}

// Load chapter `ci` at page `at` (a number, or 'last').
async function loadChapter(ci, at) {
  if (R.loading || ci < 0 || ci >= R.chapters.length) return false;
  R.loading = true;
  try {
    const pages = await invoke('list_pages', { path: R.chapters[ci].path });
    if (!pages.length) throw new Error('no images');
    R.ci = ci;
    R.pages = pages;
    R.index = at === 'last' ? pages.length - 1 : Math.max(0, Math.min(at, pages.length - 1));
  } catch (e) {
    alert(`Can't open chapter "${R.chapters[ci].name}":\n${e}`);
    return false;
  } finally {
    R.loading = false;
  }
  $('#chapter').value = ci;
  $('#prev-ch').disabled = ci === 0;
  $('#next-ch').disabled = ci === R.chapters.length - 1;
  render();
  save();
  return true;
}

function nextChapter() {
  return loadChapter(R.ci + 1, 0);
}

function prevChapter(at = 'last') {
  return loadChapter(R.ci - 1, at);
}

async function closeBook() {
  flushSave();
  R.book = null;
  $('#pages').replaceChildren();
  await refreshHistory();
  renderLibrary();
  showView('library');
}

// ---- Rendering ----

function makePage(i) {
  const img = document.createElement('img');
  img.dataset.i = i;
  img.decoding = 'async';
  if (R.mode === 'scroll') img.loading = 'lazy';
  img.onload = () => {
    // The header size can disagree with what the browser decodes (EXIF
    // rotation, unreadable header); trust the decoded size, keep the view.
    const p = R.pages[i];
    if (p.width === img.naturalWidth && p.height === img.naturalHeight) return;
    const anchor = captureAnchor();
    p.width = img.naturalWidth;
    p.height = img.naturalHeight;
    // In scroll mode one page can move the shared column width.
    if (R.mode === 'scroll') for (const el of $$('#pages img')) sizeImage(el);
    else sizeImage(img);
    restoreAnchor(anchor);
  };
  img.onerror = () => {
    const box = document.createElement('div');
    box.className = 'broken';
    box.dataset.i = i;
    box.textContent = `Can't load ${baseName(R.pages[i].path)}`;
    img.replaceWith(box);
  };
  img.src = fileSrc(R.pages[i].path);
  sizeImage(img);
  return img;
}

function visibleIndexes() {
  if (R.mode !== 'double') return [R.index];
  // Double: cover alone, then pairs (1,2), (3,4) ...
  if (R.index === 0) return [0];
  return [R.index, R.index + 1].filter((i) => i < R.pages.length);
}

function render() {
  const pages = $('#pages');
  pages.className = R.mode;
  // A permanent scrollbar keeps the view width stable while pages are sized.
  $('#view').classList.toggle('scroll', R.mode === 'scroll');
  $('#mode').value = R.mode;
  $('#fit').value = R.fit;
  if (R.mode === 'scroll') {
    pages.replaceChildren(...R.pages.map((_, i) => makePage(i)));
    if (R.ci < R.chapters.length - 1) {
      const btn = document.createElement('button');
      btn.className = 'next-chapter';
      btn.textContent = `Next chapter: ${R.chapters[R.ci + 1].name} →`;
      btn.onclick = nextChapter;
      pages.append(btn);
    }
    scrollToPage(R.index);
  } else {
    if (R.mode === 'double' && R.index > 0 && R.index % 2 === 0) R.index -= 1;
    pages.replaceChildren(...visibleIndexes().map(makePage));
    $('#view').scrollTo(0, 0);
    preload();
  }
  updateCounter();
}

function preload() {
  const last = visibleIndexes().at(-1);
  for (const i of [last + 1, last + 2]) {
    if (i < R.pages.length) new Image().src = fileSrc(R.pages[i].path);
  }
}

// Give the page its final box up front (from the header size), so nothing
// shifts while images load.
function sizeImage(img) {
  const page = R.pages[img.dataset.i];
  const nw = page.width || img.naturalWidth;
  const nh = page.height || img.naturalHeight;
  if (!nw || !nh) return;
  const view = $('#view');
  const perRow = R.mode === 'double' && R.index > 0 ? 2 : 1;
  const vw = view.clientWidth / perRow;
  const vh = view.clientHeight;
  let w;
  if (R.mode === 'scroll') w = columnWidth(vw, vh);
  else switch (R.fit) {
    case 'width': w = vw; break;
    case 'height': w = (nw * vh) / nh; break;
    case 'original': w = nw; break;
    default: w = Math.min(vw, (nw * vh) / nh);
  }
  w *= R.scale;
  img.style.width = `${Math.round(w)}px`;
  img.style.height = `${Math.round((w * nh) / nw)}px`;
  img.classList.add('sized');
}

// Scroll mode lays every page out at one shared width (scaled, never
// stretched), so pages of different pixel widths line up as one strip.
// The base is the wider typical page width (75th percentile).
function columnWidth(vw, vh) {
  const sizes = R.pages.filter((p) => p.width && p.height);
  if (!sizes.length) return vw;
  const widths = sizes.map((p) => p.width).sort((a, b) => a - b);
  const bw = widths[Math.ceil((widths.length - 1) * 0.75)];
  const ratios = sizes.map((p) => p.height / p.width).sort((a, b) => a - b);
  const bh = bw * ratios[Math.floor((ratios.length - 1) / 2)];
  switch (R.fit) {
    case 'width': return vw;
    case 'height': return (bw * vh) / bh;
    case 'original': return bw;
    default: return Math.min(vw, bw);
  }
}

// Resize every page while keeping the point at (clientX, clientY), or the
// view centre, in place.
function resizeAll(clientX, clientY) {
  const anchor = captureAnchor(clientX, clientY);
  for (const img of $$('#pages img')) sizeImage(img);
  restoreAnchor(anchor);
}

// Remember which spot of which page sits under a viewport point.
function captureAnchor(clientX, clientY) {
  const view = $('#view');
  const r = view.getBoundingClientRect();
  const x = (clientX ?? r.left + view.clientWidth / 2) - r.left;
  const y = (clientY ?? r.top + view.clientHeight / 2) - r.top;
  const a = { x, y, fx: (view.scrollLeft + x) / view.scrollWidth };
  const el = R.mode === 'scroll' ? pageAt(view.scrollTop + y) : null;
  if (el && el.offsetHeight) {
    a.i = el.dataset.i;
    a.fy = (view.scrollTop + y - el.offsetTop) / el.offsetHeight;
  } else {
    a.fy = (view.scrollTop + y) / view.scrollHeight;
  }
  return a;
}

function restoreAnchor(a) {
  const view = $('#view');
  view.scrollLeft = a.fx * view.scrollWidth - a.x;
  const el = a.i != null && $(`#pages > [data-i="${a.i}"]`);
  view.scrollTop = el
    ? el.offsetTop + a.fy * el.offsetHeight - a.y
    : a.fy * view.scrollHeight - a.y;
}

function updateCounter() {
  const shown = R.mode === 'double' ? visibleIndexes() : [R.index];
  const label = shown.map((i) => i + 1).join('–');
  $('#counter').textContent = `${label} / ${R.pages.length}`;
  $('#zoom-level').textContent = `${Math.round(R.scale * 100)}%`;
}

// ---- Scroll mode ----

function scrollToPage(i) {
  const el = $(`#pages [data-i="${i}"]`);
  if (el) $('#view').scrollTop = el.offsetTop;
}

// The page element covering content offset `y` (binary search; pages are
// stacked in order).
function pageAt(y) {
  const els = $$('#pages > [data-i]');
  let lo = 0;
  let hi = els.length - 1;
  while (lo < hi) {
    const mid = (lo + hi + 1) >> 1;
    if (els[mid].offsetTop <= y) lo = mid;
    else hi = mid - 1;
  }
  return els[lo];
}

function trackScrollPage() {
  const el = pageAt($('#view').scrollTop + 1);
  const lo = el ? Number(el.dataset.i) : 0;
  if (lo !== R.index) {
    R.index = lo;
    updateCounter();
    save();
  }
}

// ---- Navigation ----

function goTo(i) {
  i = Math.max(0, Math.min(R.pages.length - 1, i));
  if (R.mode === 'double' && i > 0 && i % 2 === 0) i -= 1;
  if (i === R.index && R.mode !== 'scroll') return;
  R.index = i;
  if (R.mode === 'scroll') {
    scrollToPage(i);
    updateCounter();
  } else {
    render();
  }
  save();
}

function next() {
  if (visibleIndexes().at(-1) >= R.pages.length - 1) {
    nextChapter();
    return;
  }
  if (R.mode === 'double') goTo(R.index === 0 ? 1 : R.index + 2);
  else goTo(R.index + 1);
}

function prev() {
  if (R.index === 0) {
    prevChapter();
    return;
  }
  if (R.mode === 'double') goTo(R.index <= 1 ? 0 : R.index - 2);
  else goTo(R.index - 1);
}

function setMode(mode) {
  R.mode = mode;
  render();
  save();
}

function setFit(fit) {
  R.fit = fit;
  R.scale = 1;
  resizeAll();
  updateCounter();
  $('#fit').value = fit;
  save();
}

function zoomBy(f, clientX, clientY) {
  R.scale = Math.min(ZOOM_MAX, Math.max(ZOOM_MIN, R.scale * f));
  resizeAll(clientX, clientY);
  updateCounter();
  save();
}

function resetZoom() {
  R.scale = 1;
  resizeAll();
  updateCounter();
  save();
}

async function toggleFullscreen() {
  const w = T.window.getCurrentWindow();
  await w.setFullscreen(!(await w.isFullscreen()));
}

// ---- History (debounced) ----

function save() {
  clearTimeout(R.saveTimer);
  R.saveTimer = setTimeout(flushSave, 500);
}

function flushSave() {
  clearTimeout(R.saveTimer);
  if (!R.book) return;
  recordVisit({
    book: R.book.path,
    chapter: R.chapters.length > 1 ? R.chapters[R.ci].path : null,
    page: R.index,
    mode: R.mode,
    zoom: `${R.fit}@${R.scale.toFixed(3)}`,
  });
}

// ---- Bar auto-hide ----

function wake() {
  $('#reader').classList.remove('idle');
  clearTimeout(R.idleTimer);
  R.idleTimer = setTimeout(() => {
    if (!$('#reader-bar').matches(':hover')) $('#reader').classList.add('idle');
  }, 2000);
}

// ---- Keyboard ----

function atBottom(view) {
  return view.scrollTop + view.clientHeight >= view.scrollHeight - 2;
}

async function onEscape() {
  const w = T.window.getCurrentWindow();
  if (await w.isFullscreen()) await w.setFullscreen(false);
  else closeBook();
}

function onKey(e) {
  if (!R.book || $('#reader').hidden || document.querySelector('dialog[open]')) return;
  if (e.target.matches?.('input, select')) return;
  const view = $('#view');
  const screen = view.clientHeight * 0.9;
  const k = e.key;
  let handled = true;
  if (k === 'ArrowRight' || (k === 'PageDown' && R.mode !== 'scroll')) next();
  else if (k === 'ArrowLeft' || (k === 'PageUp' && R.mode !== 'scroll')) prev();
  else if (k === ' ') {
    if (R.mode === 'scroll' || view.scrollHeight > view.clientHeight + 2) {
      const atEnd = view.scrollTop + view.clientHeight >= view.scrollHeight - 2;
      const atTop = view.scrollTop <= 0;
      if (R.mode !== 'scroll' && !e.shiftKey && atEnd) next();
      else if (R.mode !== 'scroll' && e.shiftKey && atTop) prev();
      else if (R.mode === 'scroll' && !e.shiftKey && atBottom(view)) nextChapter();
      else view.scrollBy(0, e.shiftKey ? -screen : screen);
    } else if (e.shiftKey) prev();
    else next();
  } else if (k === ']') nextChapter();
  else if (k === '[') prevChapter(0);
  else if (k === 'PageDown' && atBottom(view)) nextChapter();
  else if (k === 'PageDown') view.scrollBy(0, screen);
  else if (k === 'PageUp') view.scrollBy(0, -screen);
  else if (k === 'Home') goTo(0);
  else if (k === 'End') goTo(R.pages.length - 1);
  else if (k === '+' || k === '=') zoomBy(ZOOM_STEP);
  else if (k === '-') zoomBy(1 / ZOOM_STEP);
  else if (k === '0') resetZoom();
  else if (k === '1') setMode('scroll');
  else if (k === '2') setMode('single');
  else if (k === '3') setMode('double');
  else if (k === 'w' || k === 'W') setFit('width');
  else if (k === 'h' || k === 'H') setFit('height');
  else if (k === 'p' || k === 'P') setFit('page');
  else if (k === 'o' || k === 'O') setFit('original');
  else if (k === 'f' || k === 'F' || k === 'F11') toggleFullscreen();
  else if (k === 'Escape') onEscape();
  else handled = false;
  if (handled) e.preventDefault();
}
