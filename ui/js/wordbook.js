/* Persistent wordbook (favorites) stored in localStorage with an Anki TSV export. */

const STORAGE_KEY = 'moedict.wordbook.v1';
const MAX_ITEMS = 2000;

let memoryFallback = [];

function storageAvailable() {
  try {
    return typeof localStorage !== 'undefined' && localStorage != null;
  } catch {
    return false;
  }
}

function readRaw() {
  if (storageAvailable()) {
    try {
      const raw = localStorage.getItem(STORAGE_KEY);
      if (!raw) return [];
      const parsed = JSON.parse(raw);
      return Array.isArray(parsed) ? parsed : [];
    } catch {
      return [];
    }
  }
  return memoryFallback.slice();
}

function writeRaw(items) {
  const clean = Array.isArray(items) ? items.slice(0, MAX_ITEMS) : [];
  memoryFallback = clean;
  if (!storageAvailable()) return;
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(clean));
  } catch {
    /* storage may be full or unavailable */
  }
}

function normalizeWord(word) {
  return String(word ?? '').trim();
}

function cleanSnippet(snippet) {
  return String(snippet ?? '').replace(/\s+/g, ' ').trim().slice(0, 240);
}

function normalizeItem(input) {
  const word = normalizeWord(input?.word);
  if (!word) return null;
  return {
    word,
    dictName: String(input?.dictName ?? '').trim(),
    snippet: cleanSnippet(input?.snippet),
    addedAt: Number(input?.addedAt) || Date.now(),
  };
}

export function loadWordbook() {
  const items = [];
  for (const entry of readRaw()) {
    const item = normalizeItem(entry);
    if (item) items.push(item);
  }
  return items.slice(0, MAX_ITEMS);
}

export function hasWord(word) {
  const target = normalizeWord(word).toLowerCase();
  if (!target) return false;
  return loadWordbook().some((item) => item.word.toLowerCase() === target);
}

export function toggleWord({ word, dictName = '', snippet = '' } = {}) {
  const target = normalizeWord(word);
  if (!target) return { added: false, items: loadWordbook() };
  const items = loadWordbook();
  const index = items.findIndex(
    (item) => item.word.toLowerCase() === target.toLowerCase()
  );
  if (index >= 0) {
    items.splice(index, 1);
    writeRaw(items);
    return { added: false, items };
  }
  const item = normalizeItem({ word: target, dictName, snippet });
  items.unshift(item);
  const trimmed = items.slice(0, MAX_ITEMS);
  writeRaw(trimmed);
  return { added: true, item, items: trimmed };
}

export function removeWord(word) {
  const target = normalizeWord(word).toLowerCase();
  if (!target) return false;
  const items = loadWordbook();
  const next = items.filter((item) => item.word.toLowerCase() !== target);
  if (next.length === items.length) return false;
  writeRaw(next);
  return true;
}

export function clearWordbook() {
  writeRaw([]);
}

function cleanField(value) {
  return String(value ?? '')
    .replace(/\r\n|\r|\n/g, ' ')
    .replace(/\t/g, ' ')
    .replace(/\s+/g, ' ')
    .trim();
}

export function exportAnkiTsv(items) {
  const source = Array.isArray(items) ? items : loadWordbook();
  const lines = [];
  for (const item of source) {
    const word = cleanField(item?.word);
    if (!word) continue;
    const snippet = cleanField(item?.snippet);
    const dictName = cleanField(item?.dictName);
    lines.push([word, snippet, dictName, 'MoeDict'].join('\t'));
  }
  return lines.join('\n');
}
