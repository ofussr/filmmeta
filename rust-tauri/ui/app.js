import { basename, mergePaths, complete, visibleFields, selectedEntry } from './model.js';

const $ = id => document.getElementById(id);
const invoke = (command, args) => {
  if (!window.__TAURI__?.core?.invoke) return Promise.reject(new Error('The Tauri host is unavailable. Start the desktop application.'));
  return window.__TAURI__.core.invoke(command, args);
};
const dictionaries = Object.fromEntries(await Promise.all(['ru', 'en'].map(async lang => {
  const response = await fetch(`locales/${lang}.json`);
  if (!response.ok) throw new Error(`Cannot load ${lang} translations`);
  return [lang, await response.json()];
})));
function saved(key, fallback) { try { return localStorage.getItem(`filmmeta.reader.${key}`) || fallback; } catch { return fallback; } }
function save(key, value) { try { localStorage.setItem(`filmmeta.reader.${key}`, value); } catch { /* Preferences are optional. */ } }
let language = saved('language', 'ru');
if (!dictionaries[language]) language = 'ru';
let theme = saved('theme', 'light');
if (!['light', 'dark'].includes(theme)) theme = 'light';
let fields = [], entries = [], selection = null, busy = false, cancelled = false, version = '';
let fatal = '', operationError = '';
const t = key => dictionaries[language][key] || key;
const node = (tag, text, className) => {
  const element = document.createElement(tag);
  if (text !== undefined) element.textContent = text;
  if (className) element.className = className;
  return element;
};

function translate() {
  document.documentElement.lang = language;
  document.documentElement.dataset.theme = theme;
  $('language').value = language;
  $('theme').value = theme;
  document.querySelectorAll('[data-i18n]').forEach(element => { element.textContent = t(element.dataset.i18n); });
  document.querySelectorAll('[data-placeholder]').forEach(element => { element.placeholder = t(element.dataset.placeholder); });
  $('file-list').setAttribute('aria-label', t('reader.files'));
  $('version').textContent = version ? `v${version}` : '';
  $('about-version').textContent = version ? `${t('reader.version')} ${version}` : '';
  render();
}

function renderList() {
  const focused = document.activeElement?.dataset.path;
  const query = $('search').value.toLocaleLowerCase(language);
  $('file-count').textContent = entries.length;
  const shown = entries.filter(entry => basename(entry.path).toLocaleLowerCase(language).includes(query));
  $('file-list').replaceChildren(...shown.map(entry => {
    const button = node('button', undefined, `file-item ${entry.state}`);
    button.dataset.path = entry.path;
    button.setAttribute('aria-current', String(entry.path === selection));
    button.title = entry.path;
    button.append(node('span', basename(entry.path), 'file-name'), node('span', t(`reader.${entry.state}`), 'file-state'));
    button.addEventListener('click', () => { selection = entry.path; operationError = ''; render(); });
    return button;
  }));
  if (focused) [...$('file-list').children].find(element => element.dataset.path === focused)?.focus();
  $('no-files').hidden = entries.length > 0 && shown.length > 0;
  $('no-files').textContent = t(entries.length ? 'reader.noMatches' : 'reader.formats');
  $('clear').disabled = busy || entries.length === 0;
  $('choose').disabled = busy || !!fatal;
  $('cancel').hidden = !busy;
  $('cancel').disabled = cancelled;
}

function renderDetail() {
  const entry = selectedEntry(entries, selection);
  $('detail-title').textContent = entry ? basename(entry.path) : t('reader.select');
  $('file-path').textContent = entry?.path || '';
  $('metadata').replaceChildren();
  if (fatal || operationError || !entry || entry.state !== 'ready') {
    const error = fatal || operationError || entry?.error;
    $('metadata').append(node('div', error || t(entry ? `reader.${entry.state}Hint` : 'reader.empty'), error ? 'message error' : 'message'));
    return;
  }
  const groups = new Map();
  for (const field of visibleFields(fields, $('all-fields').checked)) {
    if (!groups.has(field.role)) groups.set(field.role, []);
    groups.get(field.role).push(field);
  }
  for (const [role, definitions] of groups) {
    const section = node('section', undefined, 'group');
    section.append(node('h3', t(`role.${role}`)));
    const list = node('dl');
    for (const field of definitions) {
      const row = node('div', undefined, 'field');
      const value = entry.data.values[field.id] || '';
      const cell = node('dd', value || '—', value ? '' : 'empty-value');
      cell.dataset.field = field.id;
      if ($('sources').checked && entry.data.sources[field.id]) cell.append(node('span', entry.data.sources[field.id], 'source'));
      row.append(node('dt', t(field.labelKey)), cell);
      list.append(row);
    }
    section.append(list);
    $('metadata').append(section);
  }
  if (entry.data.warnings?.length) {
    const warnings = node('div', undefined, 'warnings');
    warnings.append(node('strong', t('reader.warnings')));
    entry.data.warnings.forEach(warning => warnings.append(node('p', warning)));
    $('metadata').append(warnings);
  }
}

function render() {
  renderList();
  renderDetail();
  const done = entries.filter(entry => entry.state === 'ready').length;
  const failed = entries.filter(entry => entry.state === 'error').length;
  $('status').textContent = busy ? `${t('reader.reading')} ${done + failed}/${entries.length}`
    : entries.length ? `${t('reader.loaded')}: ${done} · ${t('reader.errors')}: ${failed} · ${t('reader.total')}: ${entries.length}` : t('reader.safe');
}

$('choose').addEventListener('click', async () => {
  if (busy) return;
  busy = true;
  cancelled = false;
  operationError = '';
  render();
  try {
    const paths = await invoke('choose_files');
    if (!paths.length) return;
    entries = mergePaths(entries, paths);
    selection = paths[0];
    render();
    for (let index = 0; index < entries.length; index++) {
      if (cancelled) break;
      const entry = entries[index];
      if (entry.state !== 'pending') continue;
      entry.state = 'reading';
      render();
      try { entries[index] = complete(entry, await invoke('read_image', { path: entry.path })); }
      catch (error) { entries[index] = complete(entry, null, String(error)); }
      render();
    }
  } catch (error) {
    // Picker failures have no file entry; display the error without stale metadata.
    selection = null;
    operationError = String(error);
  } finally { busy = false; render(); }
});
$('cancel').addEventListener('click', () => { cancelled = true; render(); });
$('clear').addEventListener('click', () => { if (!busy) { entries = []; selection = null; operationError = ''; $('search').value = ''; render(); } });
$('search').addEventListener('input', renderList);
$('all-fields').addEventListener('change', renderDetail);
$('sources').addEventListener('change', renderDetail);
$('language').addEventListener('change', event => { language = event.target.value; save('language', language); translate(); });
$('theme').addEventListener('change', event => { theme = event.target.value; save('theme', theme); translate(); });
$('about-open').addEventListener('click', () => $('about').showModal());
$('file-list').addEventListener('keydown', event => {
  if (!['ArrowDown', 'ArrowUp', 'Home', 'End'].includes(event.key)) return;
  const buttons = [...$('file-list').children];
  const index = buttons.indexOf(document.activeElement);
  const next = event.key === 'Home' ? 0 : event.key === 'End' ? buttons.length - 1 : Math.max(0, Math.min(buttons.length - 1, index + (event.key === 'ArrowDown' ? 1 : -1)));
  buttons[next]?.focus();
  event.preventDefault();
});
translate();
try {
  const initial = await invoke('bootstrap');
  fields = initial.fields;
  version = initial.version;
} catch (error) { fatal = String(error); }
translate();
