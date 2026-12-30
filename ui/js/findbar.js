/* Floating in-entry find bar (Ctrl+F / Cmd+F). */

export function createFindBar({ resultsEl, scrollTo } = {}) {
  if (!resultsEl) throw new Error('createFindBar requires resultsEl');

  const bar = document.createElement('div');
  bar.className = 'findbar';
  bar.hidden = true;
  bar.setAttribute('role', 'search');
  bar.setAttribute('aria-label', '页内查找');
  bar.innerHTML = `
    <svg class="icon findbar-icon" aria-hidden="true"><use href="#i-search"/></svg>
    <input class="findbar-input" type="text" placeholder="在释义中查找…" autocomplete="off" spellcheck="false" aria-label="在释义中查找" />
    <span class="findbar-count" aria-live="polite">0 / 0</span>
    <button type="button" class="icon-btn findbar-btn" data-find="prev" title="上一个 (Shift+Enter)" aria-label="上一个">
      <svg class="icon" aria-hidden="true"><use href="#i-back"/></svg>
    </button>
    <button type="button" class="icon-btn findbar-btn" data-find="next" title="下一个 (Enter)" aria-label="下一个">
      <svg class="icon" aria-hidden="true"><use href="#i-forward"/></svg>
    </button>
    <button type="button" class="icon-btn findbar-btn" data-find="close" title="关闭 (Esc)" aria-label="关闭">
      <svg class="icon" aria-hidden="true"><use href="#i-x"/></svg>
    </button>
  `;
  document.body.append(bar);

  const input = bar.querySelector('.findbar-input');
  const countEl = bar.querySelector('.findbar-count');
  const prevBtn = bar.querySelector('[data-find="prev"]');
  const nextBtn = bar.querySelector('[data-find="next"]');
  const closeBtn = bar.querySelector('[data-find="close"]');

  let marks = [];
  let activeIndex = -1;
  let open = false;

  function prefersReducedMotion() {
    return Boolean(
      window.matchMedia?.('(prefers-reduced-motion: reduce)')?.matches
    );
  }

  function ensureMarkStyle(doc) {
    if (!doc || doc.getElementById('moedict-find-style')) return;
    const style = doc.createElement('style');
    style.id = 'moedict-find-style';
    style.textContent =
      'mark.moedict-find-hit{background:#ffe066;color:#1a1a1a;border-radius:2px;padding:0 1px}' +
      'mark.moedict-find-hit.current{background:#f59e0b;color:#111;box-shadow:0 0 0 2px rgba(245,158,11,.35)}';
    (doc.head || doc.documentElement)?.append(style);
  }

  function updateCount() {
    countEl.textContent = marks.length
      ? `${activeIndex >= 0 ? activeIndex + 1 : 1} / ${marks.length}`
      : '0 / 0';
  }

  function clearMarks() {
    if (!marks.length) return;
    const parents = new Set();
    for (const entry of marks) {
      const mark = entry.mark;
      const parent = mark.parentNode;
      if (!parent) continue;
      parent.insertBefore(mark.ownerDocument.createTextNode(mark.textContent || ''), mark);
      parent.removeChild(mark);
      parents.add(parent);
    }
    for (const parent of parents) {
      try {
        parent.normalize();
      } catch {
        /* ignore detached nodes */
      }
    }
    marks = [];
    activeIndex = -1;
  }

  function scrollMarkIntoView(entry) {
    if (!entry) return;
    const { card, mark } = entry;
    if (!card || !mark?.isConnected) return;
    const iframe = card.querySelector('iframe.entry-frame');
    if (!iframe) return;
    const iframeRect = iframe.getBoundingClientRect();
    const markRect = mark.getBoundingClientRect();
    const resultsRect = resultsEl.getBoundingClientRect();
    const topInViewport = iframeRect.top + markRect.top;
    const absoluteTop = resultsEl.scrollTop + (topInViewport - resultsRect.top);
    const max = Math.max(0, resultsEl.scrollHeight - resultsEl.clientHeight);
    const target = Math.max(0, Math.min(max, absoluteTop - resultsEl.clientHeight * 0.32));
    if (typeof scrollTo === 'function') {
      scrollTo(target);
    } else if (prefersReducedMotion()) {
      resultsEl.scrollTop = target;
    } else {
      resultsEl.scrollTo({ top: target, behavior: 'smooth' });
    }
  }

  function setActive(index, { scroll = true } = {}) {
    if (!marks.length) {
      activeIndex = -1;
      updateCount();
      return;
    }
    if (activeIndex >= 0 && marks[activeIndex]) {
      marks[activeIndex].mark.classList.remove('current');
    }
    activeIndex = ((index % marks.length) + marks.length) % marks.length;
    const entry = marks[activeIndex];
    entry.mark.classList.add('current');
    updateCount();
    if (scroll) scrollMarkIntoView(entry);
  }

  function collectMarks(query) {
    clearMarks();
    const needle = String(query ?? '').trim();
    if (!needle) {
      updateCount();
      return;
    }
    const needleLower = needle.toLowerCase();
    const cards = resultsEl.querySelectorAll('.result-card:not(.collapsed)');
    for (const card of cards) {
      if (card.hidden) continue;
      const iframe = card.querySelector('iframe.entry-frame');
      const doc = iframe?.contentDocument;
      const body = doc?.body;
      if (!doc || !body) continue;
      ensureMarkStyle(doc);
      const walker = doc.createTreeWalker(body, 4, {
        acceptNode(node) {
          const parent = node.parentElement;
          if (!parent) return 2;
          const tag = parent.tagName;
          if (tag === 'STYLE' || tag === 'SCRIPT' || tag === 'NOSCRIPT') return 2;
          if (!node.nodeValue || !node.nodeValue.trim()) return 2;
          return 1;
        },
      });
      const textNodes = [];
      while (walker.nextNode()) textNodes.push(walker.currentNode);
      for (const node of textNodes) {
        const text = node.nodeValue || '';
        const lower = text.toLowerCase();
        let idx = lower.indexOf(needleLower);
        if (idx < 0) continue;
        const frag = doc.createDocumentFragment();
        let last = 0;
        while (idx >= 0) {
          if (idx > last) frag.append(doc.createTextNode(text.slice(last, idx)));
          const mark = doc.createElement('mark');
          mark.className = 'moedict-find-hit';
          mark.textContent = text.slice(idx, idx + needle.length);
          frag.append(mark);
          marks.push({ mark, doc, card });
          last = idx + needle.length;
          idx = lower.indexOf(needleLower, last);
        }
        if (last < text.length) frag.append(doc.createTextNode(text.slice(last)));
        node.parentNode?.replaceChild(frag, node);
      }
    }
    if (marks.length) setActive(0);
    else updateCount();
  }

  function next() {
    if (!marks.length) {
      if (input.value.trim()) collectMarks(input.value);
      if (!marks.length) return;
      setActive(0);
      return;
    }
    setActive(activeIndex + 1);
  }

  function prev() {
    if (!marks.length) return;
    setActive(activeIndex - 1);
  }

  function openBar() {
    open = true;
    bar.hidden = false;
    requestAnimationFrame(() => {
      input.focus();
      input.select();
    });
  }

  function closeBar() {
    open = false;
    bar.hidden = true;
    input.value = '';
    clearMarks();
    updateCount();
  }

  input.addEventListener('input', () => {
    collectMarks(input.value);
  });
  input.addEventListener('keydown', (event) => {
    if (event.key === 'Enter') {
      event.preventDefault();
      if (event.shiftKey) prev();
      else next();
    } else if (event.key === 'Escape') {
      event.preventDefault();
      event.stopPropagation();
      closeBar();
    }
  });
  prevBtn.addEventListener('click', prev);
  nextBtn.addEventListener('click', next);
  closeBtn.addEventListener('click', closeBar);

  function onGlobalKeydown(event) {
    if (!(event.ctrlKey || event.metaKey) || event.altKey || event.shiftKey) return;
    if (String(event.key || '').toLowerCase() !== 'f') return;
    const modal = document.querySelector('#modal-layer');
    if (modal && !modal.hidden) return;
    event.preventDefault();
    openBar();
  }
  document.addEventListener('keydown', onGlobalKeydown, true);

  return {
    open: openBar,
    close: closeBar,
    next,
    prev,
    refresh() {
      if (open && input.value.trim()) collectMarks(input.value);
    },
    isOpen() {
      return open;
    },
    destroy() {
      closeBar();
      document.removeEventListener('keydown', onGlobalKeydown, true);
      bar.remove();
    },
  };
}
