/* Perceptual color helpers and deterministic dictionary accents. */

const NAMED_COLORS = {
  black: [0, 0, 0],
  white: [255, 255, 255],
  navy: [0, 0, 128],
  blue: [0, 0, 255],
  darkred: [139, 0, 0],
  red: [255, 0, 0],
  green: [0, 128, 0],
  darkgreen: [0, 100, 0],
  gray: [128, 128, 128],
  grey: [128, 128, 128],
  maroon: [128, 0, 0],
  purple: [128, 0, 128],
  teal: [0, 128, 128],
  olive: [128, 128, 0],
  silver: [192, 192, 192],
  whitesmoke: [245, 245, 245],
  beige: [245, 245, 220],
  ivory: [255, 255, 240],
  cornsilk: [255, 248, 220],
  aliceblue: [240, 248, 255],
  lavender: [230, 230, 250],
};

const DARK_BORDER = '#343946';

function hashId(id) {
  const value = String(id ?? '');
  let hash = 2166136261 >>> 0;
  for (let i = 0; i < value.length; i += 1) {
    hash ^= value.charCodeAt(i);
    hash = Math.imul(hash, 16777619) >>> 0;
  }
  return hash >>> 0;
}

function isDarkUi() {
  return (
    typeof document !== 'undefined' &&
    document.documentElement?.dataset?.theme === 'dark'
  );
}

export function dictAccentColor(id) {
  const hue = hashId(id) % 360;
  if (isDarkUi()) return `hsl(${hue}, 58%, 66%)`;
  return `hsl(${hue}, 48%, 48%)`;
}

function clamp(value, min, max) {
  return Math.max(min, Math.min(max, value));
}

function clamp01(value) {
  return clamp(value, 0, 1);
}

function rgbToHsl(r, g, b) {
  const rr = r / 255;
  const gg = g / 255;
  const bb = b / 255;
  const max = Math.max(rr, gg, bb);
  const min = Math.min(rr, gg, bb);
  const l = (max + min) / 2;
  const d = max - min;
  let h = 0;
  let s = 0;
  if (d !== 0) {
    s = l > 0.5 ? d / (2 - max - min) : d / (max + min);
    if (max === rr) h = (gg - bb) / d + (gg < bb ? 6 : 0);
    else if (max === gg) h = (bb - rr) / d + 2;
    else h = (rr - gg) / d + 4;
    h *= 60;
  }
  return { h, s, l };
}

function hslToRgb(h, s, l) {
  const hue = (((h % 360) + 360) % 360) / 360;
  const sat = clamp01(s);
  const light = clamp01(l);
  if (sat === 0) {
    const v = Math.round(light * 255);
    return [v, v, v];
  }
  const q = light < 0.5 ? light * (1 + sat) : light + sat - light * sat;
  const p = 2 * light - q;
  const hueToRgb = (t) => {
    let x = t;
    if (x < 0) x += 1;
    if (x > 1) x -= 1;
    if (x < 1 / 6) return p + (q - p) * 6 * x;
    if (x < 1 / 2) return q;
    if (x < 2 / 3) return p + (q - p) * (2 / 3 - x) * 6;
    return p;
  };
  return [
    Math.round(hueToRgb(hue + 1 / 3) * 255),
    Math.round(hueToRgb(hue) * 255),
    Math.round(hueToRgb(hue - 1 / 3) * 255),
  ];
}

function parseHex(hex) {
  const raw = hex.slice(1);
  let r;
  let g;
  let b;
  let a = 1;
  if (raw.length === 3 || raw.length === 4) {
    r = parseInt(raw[0] + raw[0], 16);
    g = parseInt(raw[1] + raw[1], 16);
    b = parseInt(raw[2] + raw[2], 16);
    if (raw.length === 4) a = parseInt(raw[3] + raw[3], 16) / 255;
  } else if (raw.length === 6 || raw.length === 8) {
    r = parseInt(raw.slice(0, 2), 16);
    g = parseInt(raw.slice(2, 4), 16);
    b = parseInt(raw.slice(4, 6), 16);
    if (raw.length === 8) a = parseInt(raw.slice(6, 8), 16) / 255;
  } else {
    return null;
  }
  if (![r, g, b].every(Number.isFinite)) return null;
  return { r, g, b, a };
}

function parseAlpha(token) {
  if (token == null || token === '') return 1;
  const text = String(token).trim();
  if (text.endsWith('%')) {
    const value = Number.parseFloat(text);
    return Number.isFinite(value) ? clamp01(value / 100) : 1;
  }
  const value = Number.parseFloat(text);
  return Number.isFinite(value) ? clamp01(value) : 1;
}

function parseFunctionColor(token, kind) {
  const inner = token.slice(token.indexOf('(') + 1, token.lastIndexOf(')'));
  const parts = inner
    .replace(/\//g, ' ')
    .split(/[\s,]+/)
    .map((part) => part.trim())
    .filter(Boolean);
  if (parts.length < 3) return null;
  if (kind === 'rgb') {
    const channel = (part) => {
      if (part.endsWith('%')) {
        const pct = Number.parseFloat(part);
        return Number.isFinite(pct) ? clamp(pct * 2.55, 0, 255) : 0;
      }
      const value = Number.parseFloat(part);
      return Number.isFinite(value) ? clamp(value, 0, 255) : 0;
    };
    return {
      r: channel(parts[0]),
      g: channel(parts[1]),
      b: channel(parts[2]),
      a: parseAlpha(parts[3]),
    };
  }
  const h = Number.parseFloat(parts[0]) || 0;
  const s = clamp01((Number.parseFloat(parts[1]) || 0) / 100);
  const l = clamp01((Number.parseFloat(parts[2]) || 0) / 100);
  const [r, g, b] = hslToRgb(h, s, l);
  return { r, g, b, a: parseAlpha(parts[3]) };
}

function parseColor(token) {
  const text = String(token || '').trim();
  if (!text) return null;
  const lower = text.toLowerCase();
  if (Object.prototype.hasOwnProperty.call(NAMED_COLORS, lower)) {
    const [r, g, b] = NAMED_COLORS[lower];
    return { r, g, b, a: 1 };
  }
  if (lower.startsWith('#')) return parseHex(lower);
  const fn = lower.match(/^(rgba?|hsla?)\((.*)\)$/);
  if (fn) return parseFunctionColor(lower, fn[1].startsWith('rgb') ? 'rgb' : 'hsl');
  return null;
}

function formatColor(r, g, b, a) {
  const rr = Math.round(clamp(r, 0, 255));
  const gg = Math.round(clamp(g, 0, 255));
  const bb = Math.round(clamp(b, 0, 255));
  if (a < 0.999) {
    return `rgba(${rr}, ${gg}, ${bb}, ${Math.round(a * 1000) / 1000})`;
  }
  return `rgb(${rr}, ${gg}, ${bb})`;
}

function remapColor(token, kind) {
  const color = parseColor(token);
  if (!color) return token;
  const { h, s, l } = rgbToHsl(color.r, color.g, color.b);
  let nextH = h;
  let nextS = Math.min(s, 0.85);
  let nextL = l;

  if (kind === 'fg') {
    if (l < 0.55) {
      nextL = Math.min(0.88, 0.92 - l * 0.65);
      nextS = Math.min(s, 0.75);
    }
  } else if (kind === 'bg') {
    if (l > 0.72) {
      if (l >= 0.97 && s <= 0.08) return 'transparent';
      nextL = 0.16 + (1 - l) * 0.25;
      nextS = Math.min(s, 0.55);
    } else {
      nextS = Math.min(s, 0.6);
    }
  } else {
    if (l > 0.72 || l < 0.22) return DARK_BORDER;
    if (l < 0.35) {
      nextL = 0.32;
      nextS = Math.min(s, 0.25);
    } else {
      nextL = Math.min(l, 0.6);
      nextS = Math.min(s, 0.35);
    }
  }

  const [r, g, b] = hslToRgb(nextH, nextS, nextL);
  return formatColor(r, g, b, color.a);
}

function remapColorTokens(value, kind) {
  const text = String(value ?? '');
  let out = '';
  let i = 0;
  while (i < text.length) {
    const ch = text[i];
    if (ch === '"' || ch === "'") {
      const quote = ch;
      let j = i + 1;
      while (j < text.length) {
        if (text[j] === '\\') {
          j += 2;
          continue;
        }
        if (text[j] === quote) {
          j += 1;
          break;
        }
        j += 1;
      }
      out += text.slice(i, j);
      i = j;
      continue;
    }
    const rest = text.slice(i);
    const skipFn = rest.match(/^(url|var)\(/i);
    if (skipFn) {
      const start = i;
      let depth = 1;
      i += skipFn[0].length;
      while (i < text.length && depth > 0) {
        if (text[i] === '(') depth += 1;
        else if (text[i] === ')') depth -= 1;
        i += 1;
      }
      out += text.slice(start, i);
      continue;
    }
    const fnColor = rest.match(/^(?:rgba?|hsla?)\([^)]*\)/i);
    if (fnColor) {
      out += remapColor(fnColor[0], kind);
      i += fnColor[0].length;
      continue;
    }
    const hex = rest.match(/^#[0-9a-fA-F]{3,8}\b/);
    if (hex) {
      out += remapColor(hex[0], kind);
      i += hex[0].length;
      continue;
    }
    const wordMatch = rest.match(/^[a-zA-Z]+/);
    if (wordMatch) {
      const word = wordMatch[0];
      const prev = i > 0 ? text[i - 1] : '';
      const nextChar = text[i + word.length] || '';
      const boundaryBefore = !prev || !/[a-zA-Z0-9_-]/.test(prev);
      const boundaryAfter = !nextChar || !/[a-zA-Z0-9_-]/.test(nextChar);
      if (
        boundaryBefore &&
        boundaryAfter &&
        Object.prototype.hasOwnProperty.call(NAMED_COLORS, word.toLowerCase())
      ) {
        out += remapColor(word, kind);
        i += word.length;
        continue;
      }
      out += word;
      i += word.length;
      continue;
    }
    out += ch;
    i += 1;
  }
  return out;
}

const DECLARATION_RE =
  /(^|[;{}\s])((?:background-color|border-color|border-(?:top|right|bottom|left)(?:-color)?|background|color|border))(\s*:)([^;{}]*)/gi;

function kindForProperty(prop) {
  const name = String(prop || '').toLowerCase();
  if (name === 'color') return 'fg';
  if (name === 'background' || name === 'background-color') return 'bg';
  return 'border';
}

export function remapCssForDark(cssText) {
  const input = String(cssText ?? '');
  if (!input) return '';
  return input.replace(
    DECLARATION_RE,
    (match, prefix, prop, colon, value) => {
      const kind = kindForProperty(prop);
      return `${prefix}${prop}${colon}${remapColorTokens(value, kind)}`;
    }
  );
}

export function remapInlineStyleForDark(styleAttr) {
  return remapCssForDark(String(styleAttr ?? ''));
}
