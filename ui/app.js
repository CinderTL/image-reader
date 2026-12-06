// Shared state, Tauri helpers, settings dialog and startup.
'use strict';

const T = window.__TAURI__;
const invoke = T.core.invoke;
const fileSrc = (p) => T.core.convertFileSrc(p);
const $ = (s) => document.querySelector(s);
const $$ = (s) => document.querySelectorAll(s);

const App = {
  incognito: false,
  library: null,     // absolute path of the open library
  books: [],         // Book[] from scan_library
  tags: { version: 1, books: {} },
  history: { lastLibrary: null, lastBook: null, books: {}, recent: [] },
};

function showView(id) {
  for (const v of $$('.view')) v.hidden = v.id !== id;
}

function baseName(p) {
  return p.replace(/\/+$/, '').split('/').pop();
}

async function refreshHistory() {
  App.history = await invoke('load_history');
}

// Record a visit; the backend ignores it for incognito, paused or off.
function recordVisit(visit) {
  invoke('record_history', { visit: { library: App.library, ...visit } }).catch(() => {});
}

async function pickFolder() {
  const path = await T.dialog.open({ directory: true, multiple: false });
  if (path) await openLibrary(path);
}

function openIncognito() {
  invoke('open_incognito');
}

// ---- Settings ----

async function openSettings() {
  const s = await invoke('get_settings');
  $('#set-enabled').checked = s.historyEnabled;
  $('#set-paused').checked = s.historyPaused;
  $('#set-paused').disabled = !s.historyEnabled;
  $('#settings').showModal();
}

async function saveSettings() {
  const enabled = $('#set-enabled').checked;
  const before = await invoke('get_settings');
  if (before.historyEnabled && !enabled &&
      !confirm('Turn off history? Everything saved so far will be deleted.')) {
    $('#set-enabled').checked = true;
    return;
  }
  const settings = { historyEnabled: enabled, historyPaused: enabled && $('#set-paused').checked };
  await invoke('set_settings', { settings });
  $('#set-paused').disabled = !enabled;
  if (!enabled) $('#set-paused').checked = false;
  await refreshHistory();
  if (App.library) renderLibrary();
}

async function clearHistory() {
  if (!confirm('Delete all saved history?')) return;
  await invoke('clear_history');
  await refreshHistory();
  if (App.library) renderLibrary();
}

// ---- Startup ----

document.addEventListener('DOMContentLoaded', async () => {
  App.incognito = await invoke('is_incognito_window');
  if (App.incognito) document.body.classList.add('incognito');

  $('#pick').onclick = pickFolder;
  for (const b of $$('[data-act=pick]')) b.onclick = pickFolder;
  for (const b of $$('[data-act=incognito]')) b.onclick = openIncognito;
  for (const b of $$('[data-act=settings]')) b.onclick = openSettings;
  $('#set-enabled').onchange = saveSettings;
  $('#set-paused').onchange = saveSettings;
  $('#clear-history').onclick = clearHistory;
  $('#settings-close').onclick = () => $('#settings').close();

  document.addEventListener('keydown', (e) => {
    if (e.ctrlKey && e.shiftKey && e.key.toLowerCase() === 'n') {
      e.preventDefault();
      openIncognito();
    }
  });
  // Block the webview's own zoom and context menu; the reader has its own.
  document.addEventListener('contextmenu', (e) => e.preventDefault());

  initLibrary();
  initReader();

  await refreshHistory();
  if (App.history.lastLibrary) {
    try {
      await openLibrary(App.history.lastLibrary, { quiet: true });
      return;
    } catch {
      // Library moved or deleted: fall through to the empty workspace.
    }
  }
  showView('empty');
});
