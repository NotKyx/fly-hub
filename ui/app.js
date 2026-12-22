'use strict';
const api = window.FlyHub;
const $ = (s, r = document) => r.querySelector(s);
const el = (tag, props = {}, ...kids) => {
  const n = document.createElement(tag);
  for (const [k, v] of Object.entries(props)) {
    if (k === 'class') n.className = v;
    else if (k === 'style') n.style.cssText = v;
    else if (k.startsWith('on')) n.addEventListener(k.slice(2), v);
    else if (v === true) n.setAttribute(k, '');
    else if (v !== false && v != null) n.setAttribute(k, v);
  }
  for (const k of kids.flat()) if (k != null) n.append(k);
  return n;
};
const icon = (id) => {
  const s = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
  s.setAttribute('aria-hidden', 'true');
  const u = document.createElementNS('http://www.w3.org/2000/svg', 'use');
  u.setAttribute('href', '#i-' + id);
  s.append(u);
  return s;
};
const reduceMotion = matchMedia('(prefers-reduced-motion: reduce)').matches;

// ---------- Catálogo ----------
const EFFECTS = [
  { id: 'static', name: 'Fijo', hw: true, color: true, speed: false },
  { id: 'breathing', name: 'Respiración', hw: true, color: true, speed: true },
  { id: 'cycle', name: 'Ciclo de color', hw: true, color: false, speed: true },
  { id: 'wave', name: 'Ola', hw: false, color: true, speed: true },
  { id: 'rain', name: 'Lluvia', hw: false, color: true, speed: true, rain: true },
  { id: 'off', name: 'Apagado', hw: true, color: false, speed: false },
];
const fx = (id) => EFFECTS.find((e) => e.id === id) || EFFECTS[0];
// Efectos por zona: los mismos de Fly Hub 3 (ids compatibles con su configuración).
const ZONE_FX = [
  { id: 'solid', name: 'Fijo', color: true, speed: false },
  { id: 'breathing', name: 'Respiración', color: true, speed: true },
  { id: 'strobe', name: 'Destello', color: true, speed: true },
  { id: 'music', name: 'Pulso', color: true, speed: true },
  { id: 'scan', name: 'Escáner', color: true, speed: true },
  { id: 'cycling', name: 'Ciclo', color: false, speed: true },
  { id: 'rainbow', name: 'Arcoíris', color: false, speed: true },
  { id: 'wave', name: 'Ola de color', color: false, speed: true },
  { id: 'spring', name: 'Resorte', color: false, speed: true },
  { id: 'stack', name: 'Pila', color: false, speed: true },
  { id: 'cram', name: 'Desde el centro', color: false, speed: true },
  { id: 'neon', name: 'Neón', color: false, speed: true },
  { id: 'random', name: 'Aleatorio', color: false, speed: true },
  { id: 'water', name: 'Agua', color: false, speed: true },
  { id: 'off', name: 'Apagado', color: false, speed: false },
];
const zfx = (id) => ZONE_FX.find((e) => e.id === id) || ZONE_FX[0];
// Placas ASRock por USB: cada zona corre el efecto oficial de la placa, como en Fly Hub 3.
// Solo Fijo, Respiración, Destello, Pila y Neón usan tu color; Pulso y Neón van a su ritmo.
const HW_COLOR = new Set(['solid', 'breathing', 'strobe', 'stack', 'neon']);
const ZONE_FX_HW = ZONE_FX.map((e) => ({ ...e, hw: true, color: HW_COLOR.has(e.id), speed: !['solid', 'off', 'music', 'neon'].includes(e.id) }));
const zoneFxList = (d) => (d.hardwareZones ? ZONE_FX_HW : ZONE_FX);
// Colores puros: en un LED, cualquier mezcla de los otros canales se ve pastel.
const SWATCHES = ['#FF0000', '#FF4000', '#FFB000', '#00FF00', '#00E0C8', '#00FFFF', '#0080FF', '#0000FF', '#8000FF', '#FF00FF', '#FFFFFF'];
const THEMES = [
  { id: 'neon', name: 'Fly Neón', desc: 'Turquesa fijo', look: { effect: 'static', color: '#00E0C8', brightness: 100, speed: 50 }, g: 'linear-gradient(90deg,#00e0c8,#65ded5)' },
  { id: 'white', name: 'Blanco puro', desc: 'Blanco fijo, limpio', look: { effect: 'static', color: '#FFFFFF', brightness: 85, speed: 50 }, g: 'linear-gradient(90deg,#e9f3f8,#ffffff)' },
  { id: 'ocean', name: 'Océano', desc: 'Azul que respira', look: { effect: 'breathing', color: '#0050FF', brightness: 100, speed: 35 }, g: 'linear-gradient(90deg,#0b3d91,#3a7bff,#65ded5)' },
  { id: 'fire', name: 'Fuego', desc: 'Naranjo que respira', look: { effect: 'breathing', color: '#FF3000', brightness: 100, speed: 55 }, g: 'linear-gradient(90deg,#ff2d2d,#ff8a3d,#ffd23f)' },
  { id: 'rainbow', name: 'Arcoíris', desc: 'Ciclo de todos los colores', look: { effect: 'cycle', color: '#FF4D6D', brightness: 100, speed: 45 }, g: 'linear-gradient(90deg,#f55,#fd5,#5f8,#5ef,#58f,#c6f)' },
  { id: 'off', name: 'Apagado', desc: 'Sin luces', look: { effect: 'off', color: '#000000', brightness: 0, speed: 50 }, g: 'linear-gradient(90deg,#0c252f,#102b35)' },
];
const DEFAULT_SCENES = [
  { id: 'game', name: 'Juego', look: { effect: 'cycle', color: '#FF4D6D', brightness: 100, speed: 70 } },
  { id: 'work', name: 'Trabajo', look: { effect: 'static', color: '#FFFFFF', brightness: 60, speed: 50 } },
  { id: 'night', name: 'Noche', look: { effect: 'breathing', color: '#8A00FF', brightness: 25, speed: 20 } },
];
const KIND = { board: { icon: 'board', label: 'Placa base' }, gpu: { icon: 'gpu', label: 'Tarjeta gráfica' }, ram: { icon: 'ram', label: 'Memoria RAM' }, other: { icon: 'device', label: 'Dispositivo' } };

// Nombres de zona legibles (OpenRGB los reporta en inglés).
const ZONE_NAMES = [
  [/^pch$/i, 'Chipset (PCH)'], [/io/i, 'Tapa del panel I/O'], [/pcb/i, 'Borde de la placa'],
  [/addressable.*1|argb.*1/i, 'Conector ARGB 1'], [/addressable.*2|argb.*2/i, 'Conector ARGB 2'],
  [/rgb.*1/i, 'Conector RGB 1'], [/rgb.*2/i, 'Conector RGB 2'],
];
const zoneLabel = (z) => (ZONE_NAMES.find(([re]) => re.test(z)) || [null, z])[1];

// ---------- Estado ----------
let devices = [];
let settings = null;
const undoStack = [];
let undoTimer = 0;
let selected = { id: null, zone: null };
// Componentes sin validar que se probaron y activaron. El núcleo los reconoce aparte de los compatibles.
const inTrial = (d) => !!(d.experimental && settings.experimental && settings.experimental[d.id]);
const markTrials = (list) => { for (const d of list) if (d.experimental) d.writable = inTrial(d); return list; };
const scanAll = async (onDevice) => markTrials(await restoreChannels(await api.scan(onDevice)));
// OpenRGB recuerda los LED de cada canal. Si los perdió (vuelven a estar en 0), se usa la copia de Fly Hub.
async function restoreChannels(list) {
  for (const { id } of list.filter((d) => d.channels && d.channels.length)) {
    const saved = (settings.channels || {})[id] || {};
    const sizes = list.find((d) => d.id === id)?.channels.filter((c) => c.leds === 0 && saved[c.zone] > 0).map((c) => ({ zone: c.zone, leds: saved[c.zone] })) || [];
    if (!sizes.length) continue;
    try { list = (await api.setChannelLeds(id, sizes)).devices; } catch { /* sigue en 0: se puede indicar a mano */ }
  }
  return list;
}
const sendTrials = () => api.setExperimental(Object.keys(settings.experimental || {}));
const clone = (o) => JSON.parse(JSON.stringify(o));
const defaultApp = () => ({ showOnStartup: true, trayMode: true, autoUpdate: true });
const freshSettings = () => ({
  version: 2, firstRunDone: false, power: true, activeScene: null,
  global: { ...THEMES[0].look }, devices: {}, favorites: [], app: defaultApp(),
  scenes: DEFAULT_SCENES.map((s) => ({ id: s.id, name: s.name, global: { ...s.look }, devices: {} })),
});
// Componentes iguales (las dos XPG): se pueden vincular para que compartan un solo estilo.
// Vinculados, todos usan la configuración del primero, así que cambiar uno cambia todos.
const twinKey = (d) => `${d.kind}|${d.name.replace(/\s*[·#]\s*\d+\s*$/, '')}`;
const twinsOf = (d) => devices.filter((x) => x.writable && twinKey(x) === twinKey(d));
const linked = (d) => !!(settings.links && settings.links[twinKey(d)]) && twinsOf(d).length > 1;
const cfgId = (id) => { const d = devices.find((x) => x.id === id); return d && linked(d) ? twinsOf(d)[0].id : id; };
const devCfg = (id) => (settings.devices[cfgId(id)] ||= { follow: true, ...settings.global });
function setLinked(d, on) {
  const key = twinKey(d), mates = twinsOf(d);
  change(() => {
    if (on) {
      // El que estás mirando pasa a ser el estilo de todos.
      const look = structuredClone(devCfg(d.id));
      settings.links = { ...(settings.links || {}), [key]: true };
      settings.devices[mates[0].id] = look;
    } else {
      const look = devCfg(d.id);
      delete settings.links[key];
      // Cada uno se queda con el estilo que tenían juntos y vuelve a ser independiente.
      for (const m of mates) settings.devices[m.id] = structuredClone(look);
    }
  });
}
const controlled = (d) => d.writable && !devCfg(d.id).untouched;
const zoneLook = (c, z) => (c.zones ||= {})[z] ||= { effect: 'solid', color: c.color || settings.global.color, brightness: 100, speed: 50 };
const zonesOn = (d, c = devCfg(d.id)) => d.zoneStudio && !c.follow && c.zoneMode;
// Efecto propio del componente (sus modos de hardware, como "Rain" en la RAM Corsair).
const nativeOn = (d, c = devCfg(d.id)) => !d.hardwareZones && !c.follow && c.nativeMode && c.native && (d.nativeModes || []).some((m) => m.name === c.native.mode);
// Nombres en español de los efectos del fabricante (ASRock, Corsair...).
const NATIVE_NAMES = { 'Breathing': 'Respiración', 'Strobe': 'Destello', 'Spectrum Cycle': 'Ciclo', 'Random': 'Aleatorio', 'Music': 'Música',
  'Wave': 'Ola de color', 'Spring': 'Resorte', 'Stack': 'Pila', 'Cram': 'Desde el centro', 'Scan': 'Escáner', 'Neon': 'Neón', 'Water': 'Agua',
  'Rainbow': 'Arcoíris', 'Color Shift': 'Cambio de color', 'Color Pulse': 'Pulso de color', 'Rainbow Wave': 'Ola arcoíris', 'Color Wave': 'Ola de color',
  'Visor': 'Visor', 'Rain': 'Lluvia', 'Marquee': 'Marquesina', 'Sequential': 'Secuencial', 'Flashing': 'Destello', 'Chase': 'Persecución',
  'Chase Fade': 'Persecución suave', 'Random Flicker': 'Parpadeo aleatorio', 'Color Cycle': 'Ciclo de color' };
const nativeName = (n) => NATIVE_NAMES[n] || n;
const DIRECTIONS = [['Izquierda', 0], ['Derecha', 1], ['Arriba', 2], ['Abajo', 3]];

// ---------- Color ----------
const hexOk = (h) => /^#[0-9a-f]{6}$/i.test(h);
const hexToRgb = (h) => { const n = parseInt(h.slice(1), 16); return [n >> 16, (n >> 8) & 255, n & 255]; };
const rgbToHex = ([r, g, b]) => '#' + [r, g, b].map((v) => Math.round(Math.max(0, Math.min(255, v))).toString(16).padStart(2, '0')).join('').toUpperCase();
// Los LED muestran las mezclas más pálidas que la pantalla: un rojo como #FF4747 se ve rosado.
// Se baja lo que acompaña al canal más fuerte; los colores puros y el brillo no cambian.
// Además su blanco tira a celeste: se le quita verde y azul según `warm` (0 frío, 100 cálido),
// en proporción a lo blanco que sea el color.
// Los LED del teclado tiran mucho más a celeste: su valor inicial sale de medir una foto.
const WHITE = 25, KBD_WHITE = 75;
const whiteLed = (warm) => [255, Math.round(255 * (1 - 0.65 * warm / 100)), Math.round(255 * (1 - 0.76 * warm / 100))];
const ledRgb = (hex, warm = settings.white ?? WHITE) => {
  const c = hexToRgb(hex), top = Math.max(...c);
  if (!top) return c;
  const pure = c.map((v) => top * (v / top) ** 1.8), pale = Math.min(...pure) / top, white = whiteLed(warm);
  return pure.map((v, i) => Math.round(v * (1 - pale * (1 - white[i] / 255))));
};
// El teclado guarda sus colores: aquí se reconoce su blanco, ya corregido o no, para mostrarlo blanco.
const kbdWarm = () => settings.keyboardWarm ?? KBD_WHITE;
const isLedWhite = (c) => {
  const top = Math.max(...c);
  if (!top || c[0] < top) return false;
  const [, g, b] = c.map((v) => v / top), warm = (1 - b) / 0.76;
  return warm <= 1.05 && Math.abs(g - (1 - 0.65 * warm)) < 0.025;
};
const kbdToScreen = (c) => (isLedWhite(c) ? '#FFFFFF' : rgbToHex(c));
const kbdToLed = (hex) => (hex.toUpperCase() === '#FFFFFF' ? whiteLed(kbdWarm()) : hexToRgb(hex));
const ledHex = (hex) => (hexOk(hex || '') ? rgbToHex(ledRgb(hex)) : hex);
const hexToHue = (hex) => {
  const [r0, g0, b0] = hexToRgb(hex), r = r0 / 255, g = g0 / 255, b = b0 / 255;
  const mx = Math.max(r, g, b), mn = Math.min(r, g, b), d = mx - mn;
  if (!d) return 0;
  const h = mx === r ? ((g - b) / d) % 6 : mx === g ? (b - r) / d + 2 : (r - g) / d + 4;
  return Math.round((h * 60 + 360) % 360);
};
const hsv = (h, s = 1, v = 1) => {
  h = ((h % 360) + 360) % 360;
  const c = v * s, x = c * (1 - Math.abs(((h / 60) % 2) - 1)), m = v - c;
  const [r, g, b] = h < 60 ? [c, x, 0] : h < 120 ? [x, c, 0] : h < 180 ? [0, c, x] : h < 240 ? [0, x, c] : h < 300 ? [x, 0, c] : [c, 0, x];
  return [(r + m) * 255, (g + m) * 255, (b + m) * 255];
};
const hueToHex = (h) => rgbToHex(hsv(h));
const mul = (c, k) => c.map((v) => v * k);
const allSwatches = () => [...SWATCHES, ...(settings.favorites || []).filter((f) => !SWATCHES.includes(f))];

// ---------- Plan ----------
function effectiveLook(d) {
  if (!settings.power) return { effect: 'off', color: '#000000', brightness: 0, speed: 0 };
  const c = devCfg(d.id);
  if (nativeOn(d, c)) return { effect: 'native', color: c.native.colors[0] || '#FFFFFF', colors: c.native.colors, brightness: c.brightness, speed: c.speed };
  const look = c.follow ? settings.global : c;
  return d.experimental && look.effect !== 'off' ? { ...look, effect: 'static' } : look;
}
const pick = ({ effect, color, brightness, speed, color2, direction }) => ({ effect, color, brightness, speed,
  ...(effect === 'rain' ? { color2: color2 || RAIN_COLOR2, direction: direction || 'down' } : {}) });
// Lluvia: las gotas alternan entre el color elegido y este, como la de la RAM Corsair.
const RAIN_COLOR2 = '#FF0000';
// Look de zona: además indica si un efecto multicolor usa el color elegido.
const zpick = ({ effect, color, brightness, speed, mono }) => ({ effect, color, brightness, speed, mono: !!mono });
const MULTI_FX = new Set(['cycling', 'random', 'wave', 'spring', 'stack', 'cram', 'neon', 'water', 'rainbow']);
function buildPlan() {
  const items = devices.filter(controlled).map((d) => {
    const c = devCfg(d.id);
    if (settings.power && zonesOn(d, c)) {
      return { deviceId: d.id, effect: 'static', color: c.color || '#FFFFFF', brightness: 100, speed: 50,
        zones: d.zones.map((z) => ({ name: z, ...zpick(zoneLook(c, z)) })) };
    }
    if (settings.power && nativeOn(d, c)) {
      const n = c.native;
      return { deviceId: d.id, effect: 'native', color: n.colors[0] || '#FFFFFF', brightness: c.brightness, speed: c.speed,
        native: { mode: n.mode, colors: [...n.colors], direction: n.direction } };
    }
    return { deviceId: d.id, ...pick(effectiveLook(d)) };
  });
  for (const i of items) {
    i.color = ledHex(i.color);
    if (i.color2) i.color2 = ledHex(i.color2);
    if (i.native) i.native.colors = i.native.colors.map(ledHex);
    i.zones?.forEach((z) => { z.color = ledHex(z.color); });
  }
  return { items, needsBackground: items.some(animated) };
}
// Efectos que dibuja Fly Hub cuadro a cuadro: se detienen cuando la app se cierra.
function animated(i) {
  const d = devices.find((x) => x.id === i.deviceId);
  // En prueba: al cerrar el motor el componente puede perder el color.
  if (d && d.experimental) return true;
  if (i.zones) return i.zones.some((z) => z.effect !== 'solid' && z.effect !== 'off');
  return (i.effect === 'wave' || i.effect === 'rain') && d && d.animatable;
}
// Al abrir Fly Hub (o tras una actualización) esos efectos quedaron congelados: se retoman.
// Lo demás sigue funcionando solo en cada componente y no se vuelve a escribir.
async function resumeAnimations() {
  const items = buildPlan().items.filter(animated);
  if (!items.length) return;
  // Si mientras tanto el usuario cambió algo, su cambio ya lleva todo el estilo.
  if (applying || applyTimer) return;
  applying = true;
  try { await api.apply({ items, needsBackground: true }); }
  catch (e) { toast(errText(e)); }
  finally { applying = false; if (applyAgain) flush(); }
}

// Al arrastrar un control solo se envía el último estado: nunca hay dos envíos a la vez.
let applyTimer = 0, applying = false, applyAgain = false;
async function flush() {
  if (applying) { applyAgain = true; return; }
  applying = true;
  try {
    do {
      applyAgain = false;
      try {
        const res = await api.apply(buildPlan());
        if (res && res.moved) {
          // Se conectó o se quitó algo: se lee la lista nueva y se aplica otra vez sobre ella.
          devices = await scanAll(() => {});
          renderAll();
          applyAgain = true;
        } else if (res && res.failures && res.failures.length) toast(`No se pudo aplicar en ${res.failures.length} componente(s): ${res.failures[0].message}`);
      } catch (e) { toast(errText(e)); }
    } while (applyAgain);
  } finally { applying = false; }
  saveSettings();
}
const saveSettings = () => api.saveSettings(settings).catch(() => toast('No se pudo guardar la configuración.'));
// `light`: cambios mientras se arrastra un control (brillo, velocidad, tono). No se redibujan los
// paneles: así el control no se suelta, la lista no salta arriba y nada se reinicia. La vista
// previa lee la configuración en cada cuadro, así que igual se ve el cambio al instante.
function commit({ clearScene = true, light = false } = {}) {
  if (clearScene) settings.activeScene = null;
  $('#undo-btn').disabled = undoStack.length === 0;
  if (!light) renderAll();
  clearTimeout(applyTimer);
  applyTimer = setTimeout(flush, 140);
}
function snapshot() {
  // Agrupa los cambios rápidos (arrastrar un control) en un solo paso de deshacer.
  if (!undoTimer) undoStack.push(clone(settings));
  if (undoStack.length > 40) undoStack.shift();
  clearTimeout(undoTimer);
  undoTimer = setTimeout(() => { undoTimer = 0; }, 600);
}
function change(fn) { snapshot(); fn(); commit(); }
function undo() {
  if (!undoStack.length) return;
  // Activar o quitar un componente en prueba, o sus LED por canal, no es parte del estilo.
  const { experimental, channels } = settings;
  settings = undoStack.pop();
  settings.experimental = experimental;
  settings.channels = channels;
  commit({ clearScene: false });
}
const errText = (e) => (typeof e === 'string' ? e : e && e.message) || 'Algo falló al hablar con el motor.';

// ---------- Vista previa interactiva ----------
const SVGNS = 'http://www.w3.org/2000/svg';
const sv = (tag, a = {}) => { const n = document.createElementNS(SVGNS, tag); for (const k in a) { if (k === 'style') n.style.cssText = a[k]; else n.setAttribute(k, a[k]); } return n; };
let regions = [];

// Partes de la placa según el nombre de la zona.
const BOARD_PARTS = [
  { re: /io/i, shape: { x: 74, y: 44, w: 34, h: 74 }, segs: 3, dir: 'v' },
  { re: /^pch$/i, shape: { x: 206, y: 186, w: 34, h: 30 }, segs: 5, dir: 'h' },
  { re: /pcb/i, shape: { x: 268, y: 46, w: 4, h: 190 }, segs: 14, dir: 'v' },
  { re: /addressable.*1|argb.*1/i, shape: { x: 70, y: 20, w: 228, h: 4 }, segs: 16, dir: 'h', strip: true },
  { re: /addressable.*2|argb.*2/i, shape: { x: 320, y: 40, w: 4, h: 230 }, segs: 16, dir: 'v', strip: true },
  { re: /rgb.*1/i, shape: { x: 84, y: 244, w: 10, h: 6 }, segs: 1, dir: 'h' },
  { re: /rgb.*2/i, shape: { x: 100, y: 244, w: 10, h: 6 }, segs: 1, dir: 'h' },
];

function addRegion(svg, d, zone, shape, segs, dir, label) {
  const g = sv('g', { class: 'part', tabindex: '0', role: 'button', 'data-id': d.id, 'aria-label': label, style: `--o:${regions.length}` });
  if (zone) g.dataset.zone = zone;
  const hit = sv('rect', { class: 'part-hit', x: shape.x - 5, y: shape.y - 5, width: shape.w + 10, height: shape.h + 10 });
  const glow = sv('rect', { class: 'led-glow', x: shape.x, y: shape.y, width: shape.w, height: shape.h });
  g.append(hit, glow);
  const cells = [];
  for (let i = 0; i < segs; i++) {
    const a = dir === 'v'
      ? { x: shape.x, y: shape.y + (shape.h / segs) * i, width: shape.w, height: shape.h / segs - (segs > 1 ? 1 : 0) }
      : { x: shape.x + (shape.w / segs) * i, y: shape.y, width: shape.w / segs - (segs > 1 ? 1 : 0), height: shape.h };
    const r = sv('rect', { class: 'led', ...a });
    cells.push(r); g.append(r);
  }
  g.addEventListener('click', () => selectPart(d.id, zone));
  g.addEventListener('keydown', (e) => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); selectPart(d.id, zone); } });
  g.addEventListener('pointerenter', () => showTag(g, label));
  g.addEventListener('pointerleave', hideTag);
  g.addEventListener('focus', () => showTag(g, label));
  g.addEventListener('blur', hideTag);
  svg.append(g);
  regions.push({ g, glow, cells, id: d.id, zone, order: regions.length, last: [] });
}

function renderPreview() {
  const svg = $('#pc-preview');
  svg.replaceChildren();
  regions = [];
  const defs = sv('defs');
  const pat = sv('pattern', { id: 'hatch', width: 5, height: 5, patternUnits: 'userSpaceOnUse', patternTransform: 'rotate(45)' });
  pat.append(sv('rect', { width: 2, height: 5, fill: '#24414b' }));
  defs.append(pat);
  svg.append(defs);
  // Gabinete y placa.
  svg.append(sv('path', { class: 'case', d: 'M40 8H318L342 32V306L328 322H40L24 306V24Z' }));
  svg.append(sv('path', { class: 'case-inner', d: 'M48 30H300V290H48Z' }));
  svg.append(sv('rect', { class: 'mobo', x: 64, y: 38, width: 212, height: 220 }));
  svg.append(sv('rect', { class: 'socket', x: 128, y: 62, width: 54, height: 54 }));
  svg.append(sv('rect', { class: 'socket-in', x: 140, y: 74, width: 30, height: 30 }));
  svg.append(sv('path', { class: 'trace-line', d: 'M182 89H198M155 116V140M90 140H250M90 170H200' }));
  const label = (x, y, t) => { const n = sv('text', { class: 'part-label', x, y }); n.textContent = t; svg.append(n); };

  const boards = devices.filter((d) => d.kind === 'board');
  const rams = devices.filter((d) => d.kind === 'ram');
  const gpus = devices.filter((d) => d.kind === 'gpu');
  const others = devices.filter((d) => d.kind === 'other');

  for (const d of boards) {
    const used = new Set();
    for (const z of d.zones) {
      const p = BOARD_PARTS.find((b, i) => !used.has(i) && b.re.test(z));
      if (!p) continue;
      used.add(BOARD_PARTS.indexOf(p));
      addRegion(svg, d, d.zoneStudio ? z : null, p.shape, p.segs, p.dir, `${d.name} · ${zoneLabel(z)}`);
    }
    if (!used.size) addRegion(svg, d, null, BOARD_PARTS[1].shape, 5, 'h', d.name);
    label(206, 230, 'PLACA');
  }
  rams.slice(0, 4).forEach((d, i) => addRegion(svg, d, null, { x: 204 + i * 14, y: 52, w: 8, h: 92 }, 5, 'v', d.name));
  if (rams.length) label(204, 158, 'RAM');
  gpus.slice(0, 2).forEach((d, i) => {
    const y = 162 + i * 42;
    svg.append(sv('path', { class: 'gpu-body', d: `M78 ${y}H196L202 ${y + 6}V${y + 26}H78Z` }));
    svg.append(sv('circle', { class: 'fan', cx: 108, cy: y + 13, r: 9 }));
    svg.append(sv('circle', { class: 'fan', cx: 160, cy: y + 13, r: 9 }));
    addRegion(svg, d, null, { x: 78, y: y + 28, w: 124, h: 4 }, 10, 'h', d.name);
    label(78, y + 44, 'GPU');
  });
  others.slice(0, 1).forEach((d) => addRegion(svg, d, null, { x: 48, y: 300, w: 60, h: 6 }, 6, 'h', d.name));
  paintPreview(performance.now() / 1000, true);
}

function showTag(g, text) {
  const tag = $('#hover-tag');
  const fig = $('.preview').getBoundingClientRect();
  const r = g.getBoundingClientRect();
  tag.textContent = text;
  tag.hidden = false;
  const x = Math.min(Math.max(r.left + r.width / 2 - fig.left, 70), fig.width - 70);
  tag.style.left = x + 'px';
  tag.style.top = Math.max(r.top - fig.top - 30, 6) + 'px';
}
function hideTag() { $('#hover-tag').hidden = true; }

function selectPart(id, zone) {
  selected = { id, zone };
  openRows.clear();
  openRows.add(id);
  const d = devices.find((x) => x.id === id);
  const c = d && devCfg(d.id);
  if (d && zone && controlled(d) && !zonesOn(d, c)) {
    // Tocar una zona de la placa abre su editor por zonas.
    snapshot();
    if (c.follow) Object.assign(c, pick(settings.global));
    c.follow = false;
    c.zoneMode = true;
    for (const z of d.zones) zoneLook(c, z);
    commit();
  } else {
    renderAll();
  }
  requestAnimationFrame(() => {
    const row = document.querySelector(`.device[data-id="${CSS.escape(id)}"]`);
    if (row) row.scrollIntoView({ block: 'nearest', behavior: reduceMotion ? 'auto' : 'smooth' });
  });
}

// Mismos efectos que el núcleo (aproximados para la vista previa).
const pingPong = (v) => { const w = v % 2; return w <= 1 ? w : 2 - w; };
const rndHue = (i, step) => { const v = Math.sin((i + 1) * 12.9898 + (step + 1) * 78.233) * 43758.5453; return (v - Math.floor(v)) * 360; };
function zonePixel(look, i, pos, t) {
  const out = zonePixelRaw(look, i, pos, t);
  if (!look.mono || !MULTI_FX.has(look.effect)) return out;
  // Igual que `tint` del motor: el dibujo del efecto en el color elegido.
  const [r, g, b] = out; const mx = Math.max(r, g, b);
  if (mx <= 0) return [0, 0, 0];
  const mn = Math.min(r, g, b), d = mx - mn;
  const h = d === 0 ? 0 : mx === r ? 60 * ((((g - b) / d) % 6 + 6) % 6) : mx === g ? 60 * ((b - r) / d + 2) : 60 * ((r - g) / d + 4);
  return mul(hexToRgb(hexOk(look.color) ? look.color : '#FFFFFF'), (mx / 255) * (0.25 + 0.75 * (0.5 + 0.5 * Math.cos(h * Math.PI / 180))));
}
function zonePixelRaw(look, i, pos, t) {
  const color = hexToRgb(hexOk(look.color) ? look.color : '#FFFFFF');
  const p = t * (0.15 + (look.speed / 100) * 2.35);
  switch (look.effect) {
    case 'off': return [0, 0, 0];
    case 'breathing': return mul(color, 0.18 + 0.82 * ((Math.sin(p * Math.PI * 2) + 1) / 2));
    case 'strobe': return p % 1 < 0.18 ? color : [0, 0, 0];
    case 'cycling': return hsv(p * 90);
    case 'random': return hsv(rndHue(i, Math.floor(p * 2)));
    case 'music': return mul(color, 0.18 + 0.82 * Math.min(1, Math.max(0, (Math.sin(p * Math.PI * 2) + Math.sin(p * Math.PI * 5.2) * 0.45 + 1.45) / 2.9)));
    case 'wave': return hsv(pos * 360 + p * 105);
    case 'spring': { const d = Math.abs(pos - pingPong(p)); return mul(hsv(pos * 210 + p * 120), 0.22 + 0.78 * Math.max(0, 1 - Math.min(d, 1 - d) * 3) ** 2); }
    case 'stack': return pos <= pingPong(p * 0.65) ? hsv(pos * 280 + p * 75) : [0, 0, 0];
    case 'cram': return hsv(Math.abs(pos - 0.5) * 500 + p * 125);
    case 'scan': return mul(color, Math.max(0.06, Math.max(0, 1 - Math.abs(pos - pingPong(p)) * 9) ** 2));
    case 'neon': return hsv(rndHue(i, Math.floor(p * 0.55)), 0.9);
    case 'water': { const k = (Math.sin(pos * Math.PI * 4 - p * Math.PI * 2) + 1) / 2; return [77 * k, 58 + 171 * k, 190 + 65 * k]; }
    case 'rainbow': return hsv(pos * 360 + p * 110);
    default: return color;
  }
}
function globalPixel(look, order, pos, t) {
  const color = hexToRgb(hexOk(look.color) ? look.color : '#FFFFFF');
  const hz = 0.15 + 0.85 * (look.speed / 100);
  switch (look.effect) {
    case 'off': return [0, 0, 0];
    case 'native': {
      // Vista aproximada de un efecto propio: recorre sus colores.
      const cs = (look.colors && look.colors.length ? look.colors : [look.color]).filter(hexOk);
      if (cs.length < 2) return mul(color, 0.55 + 0.45 * Math.sin(t * hz * Math.PI * 2 - pos * 6) ** 2);
      const k = (t * hz * 1.5 + pos * 2 + order * 0.3) % cs.length;
      const a = hexToRgb(cs[Math.floor(k)]), b = hexToRgb(cs[(Math.floor(k) + 1) % cs.length]), f = k % 1;
      return a.map((v, j) => v + (b[j] - v) * f);
    }
    case 'breathing': return mul(color, 0.15 + 0.85 * ((Math.sin(t * hz * Math.PI * 2) + 1) / 2));
    case 'cycle': return hsv(t * hz * 120 + pos * 30);
    case 'wave': return mul(color, 0.25 + 0.75 * (0.5 + 0.5 * Math.sin(t * hz * Math.PI * 2 - order * 0.9)));
    case 'rain': return rainPixel(look, order, pos, t);
    default: return color;
  }
}
// Mismo dibujo que `rain_frame` del motor (como la Lluvia de la RAM Corsair), sobre 6 LEDs.
const hash01 = (x) => { const v = Math.sin(x * 12.9898) * 43758.5453; return v - Math.floor(v); };
function rainPixel(look, order, pos, t) {
  const n = 6, tail = n * 0.9, span = n + tail + n * 0.25;
  const hz = 0.3 + (look.speed / 100);
  const led = (look.direction === 'up' ? 1 - pos : pos) * (n - 1);
  const [c1, c2] = [look.color, look.color2 || RAIN_COLOR2].map((h) => hexToRgb(hexOk(h) ? h : '#FFFFFF'));
  const phase = t * hz * span, cycle = Math.floor(phase / span);
  const head = phase - cycle * span - hash01(cycle * 31) * n * 0.2;
  const d = head - led;
  if (d < 0 || d >= tail) return [0, 0, 0];
  const k = 1 - d / tail, mix = Math.min(1, Math.max(0, (k - 0.7) / 0.15));
  return mul(c2.map((v, i) => v + (c1[i] - v) * mix), k);
}
function paintPreview(t, force = false) {
  const tt = reduceMotion ? 0 : t;
  for (const r of regions) {
    const d = devices.find((x) => x.id === r.id);
    if (!d) continue;
    const c = devCfg(d.id);
    const isSel = selected.id === r.id && (!r.zone || !selected.zone || selected.zone === r.zone);
    r.g.classList.toggle('selected', isSel);
    const ctl = controlled(d);
    r.g.classList.toggle('untouched', !ctl);
    if (!ctl) {
      if (force) for (const cell of r.cells) cell.setAttribute('fill', 'url(#hatch)');
      if (r.glowOp !== '0') { r.glow.setAttribute('opacity', '0'); r.glowOp = '0'; }
      continue;
    }
    let look, perZone = false;
    if (settings.power && r.zone && zonesOn(d, c)) { look = zoneLook(c, r.zone); perZone = true; } else look = effectiveLook(d);
    // Placa por USB: Pila y Neón usan tu color; los demás efectos multicolor, sus propios colores.
    let bri = (look.brightness ?? 100) / 100;
    if (perZone && d.hardwareZones) { look = { ...look, mono: HW_COLOR.has(look.effect) }; if (!HW_COLOR.has(look.effect)) bri = 1; }
    let sum = [0, 0, 0];
    r.cells.forEach((cell, i) => {
      const pos = r.cells.length > 1 ? i / r.cells.length : 0.5;
      const rgb = mul(perZone ? zonePixel(look, i + r.order * 7, pos, tt) : globalPixel(look, r.order, pos, tt), bri);
      sum = sum.map((v, k) => v + rgb[k]);
      const hex = rgbToHex(rgb);
      if (force || r.last[i] !== hex) { cell.setAttribute('fill', hex === '#000000' ? '#10252d' : hex); r.last[i] = hex; }
    });
    // El halo lleva desenfoque, que es lo más caro de redibujar: se actualiza
    // pocas veces por segundo y solo si cambió de verdad.
    if (!force && t - (r.glowAt || 0) < 0.25) continue;
    r.glowAt = t;
    const avg = sum.map((v) => Math.round(v / r.cells.length / 8) * 8);
    const fill = rgbToHex(avg), op = (Math.max(...avg) / 255 * 0.75).toFixed(1);
    if (force || r.glowFill !== fill) { r.glow.setAttribute('fill', fill); r.glowFill = fill; }
    if (force || r.glowOp !== op) { r.glow.setAttribute('opacity', op); r.glowOp = op; }
  }
}
// La vista previa es solo una guía: 20 cuadros por segundo bastan y gastan
// mucho menos. Con la ventana oculta o minimizada no se dibuja nada.
// WebView2 no siempre se entera de que la ventana está oculta, así que Fly Hub
// se lo avisa (`shown`) y aquí se pausa todo, también las animaciones CSS.
let lastPaint = 0, loopOn = false, shown = true;
const paused = () => document.hidden || !shown;
function previewLoop(now) {
  if (paused()) { loopOn = false; return; }
  if (now - lastPaint > 50 && !$('#app').hidden) { lastPaint = now; paintPreview(now / 1000); }
  requestAnimationFrame(previewLoop);
}
function startPreview() {
  document.documentElement.classList.toggle('paused', paused());
  if (!loopOn && !paused()) { loopOn = true; requestAnimationFrame(previewLoop); }
}
function setShown(v) { shown = v !== false; startPreview(); }
document.addEventListener('visibilitychange', startPreview);

// ---------- Editor de estilo (efecto, color, brillo, velocidad) ----------
function lookEditor(look, onChange, { effects = EFFECTS, compact = false } = {}) {
  const f = effects.find((e) => e.id === look.effect) || effects[0];
  const wrap = el('div', { class: compact ? 'controls compact' : 'controls' });
  wrap.append(el('div', { class: 'field' }, el('span', { class: 'label' }, 'Efecto'),
    el('div', { class: 'segmented' + (effects.length > 6 ? ' dense' : ''), role: 'radiogroup', 'aria-label': 'Efecto' },
      effects.map((e) => el('button', { class: 'seg', role: 'radio', 'aria-checked': String(look.effect === e.id), onclick: () => onChange({ effect: e.id }) }, e.name)))));
  if (f.color) wrap.append(colorField(look.color, (color, grouped) => onChange({ color }, grouped), { label: f.rain ? 'Color de las gotas' : 'Color' }));
  if (f.rain) {
    wrap.append(colorField(look.color2 || RAIN_COLOR2, (color2, grouped) => onChange({ color2 }, grouped), { label: 'Segundo color (la estela)', favorite: false }));
    const dir = look.direction || 'down';
    wrap.append(el('div', { class: 'field' }, el('span', { class: 'label' }, 'Dirección'),
      el('div', { class: 'segmented', role: 'radiogroup', 'aria-label': 'Dirección' },
        [['Abajo', 'down'], ['Arriba', 'up']].map(([label, v]) => el('button', { class: 'seg', role: 'radio', 'aria-checked': String(dir === v), onclick: () => onChange({ direction: v }) }, label)))));
  }
  else if (compact && !f.hw && MULTI_FX.has(look.effect)) {
    // Efectos multicolor: sus propios colores, o el dibujo en el color que elijas.
    wrap.append(colorField(look.mono ? look.color : null, (color, grouped) => onChange({ color, mono: true }, grouped),
      { multi: !look.mono, onMulti: () => onChange({ mono: false }) }));
  }
  if (look.effect !== 'off') {
    const sliders = el('div', { class: 'field two' });
    // `true` mientras se arrastra, 'end' al soltar.
    if (!f.hw || f.color) sliders.append(slider('Brillo', look.brightness, (v) => onChange({ brightness: v }, true), (v) => onChange({ brightness: v }, 'end')));
    if (f.speed) sliders.append(slider('Velocidad', look.speed, (v) => onChange({ speed: v }, true), (v) => onChange({ speed: v }, 'end')));
    if (sliders.children.length) wrap.append(sliders);
  }
  return wrap;
}
function slider(name, value, onInput, onDone = null) {
  const out = el('output', {}, value + ' %');
  const r = el('input', { type: 'range', min: 0, max: 100, value, 'aria-label': name, style: `--p:${value}%` });
  r.addEventListener('input', () => { r.style.setProperty('--p', r.value + '%'); out.textContent = r.value + ' %'; onInput(+r.value); });
  if (onDone) r.addEventListener('change', () => onDone(+r.value));
  return el('label', { class: 'slider' }, el('span', { class: 'label' }, name, out), r);
}
// Selector de color: colores puros, tus favoritos, el selector de Windows para cualquier
// color, un deslizador de tono y el código. El cuadro grande siempre muestra el color real.
function colorField(current, onColor, { multi = null, onMulti = null, label = 'Color', favorite = true } = {}) {
  current = hexOk(current || '') ? current.toUpperCase() : null;
  const sw = el('div', { class: 'swatches', role: 'radiogroup', 'aria-label': 'Colores' },
    onMulti ? el('button', { class: 'sw multi', role: 'radio', title: 'Colores del efecto', 'aria-label': 'Colores del efecto', 'aria-checked': String(!!multi), onclick: onMulti }) : null,
    allSwatches().map((c) => el('button', { class: 'sw', style: `--c:${c}`, role: 'radio', 'aria-label': `Color ${c}`, title: c, 'aria-checked': String(current === c && !multi), onclick: () => onColor(c) })),
    favorite ? el('button', { class: 'sw add', title: 'Guardar este color en favoritos', 'aria-label': 'Guardar color en favoritos', onclick: () => addFavorite(shown) }, icon('plus')) : null);
  let shown = current || '#FFFFFF';
  const show = (v) => {
    shown = v;
    pick.style.setProperty('--c', v);
    native.value = v.toLowerCase();
    hex.value = v; hex.removeAttribute('aria-invalid');
    for (const b of sw.querySelectorAll('.sw:not(.add):not(.multi)')) b.setAttribute('aria-checked', String(b.title === v));
  };
  const native = el('input', { type: 'color', value: shown.toLowerCase(), 'aria-label': 'Elegir cualquier color' });
  native.addEventListener('input', () => { const v = native.value.toUpperCase(); show(v); onColor(v, true); });
  native.addEventListener('change', () => { const v = native.value.toUpperCase(); show(v); onColor(v, 'end'); });
  const pick = el('label', { class: 'pick', title: 'Elegir cualquier color', style: `--c:${shown}` }, native, icon('drop'));
  const hue = el('input', { type: 'range', class: 'hue', min: 0, max: 359, value: hexToHue(shown), 'aria-label': 'Tono' });
  hue.addEventListener('input', () => { const v = hueToHex(+hue.value); show(v); onColor(v, true); });
  hue.addEventListener('change', () => onColor(hueToHex(+hue.value), 'end'));
  const hex = el('input', { value: current || '', placeholder: '#FFFFFF', maxlength: 7, spellcheck: 'false', autocomplete: 'off', 'aria-label': 'Código de color' });
  hex.addEventListener('change', () => {
    let v = hex.value.trim().toUpperCase(); if (!v.startsWith('#')) v = '#' + v;
    if (hexOk(v)) { show(v); onColor(v); } else hex.setAttribute('aria-invalid', 'true');
  });
  return el('div', { class: 'field' }, el('span', { class: 'label' }, label), sw,
    el('div', { class: 'color-row' }, pick, hue, el('label', { class: 'hex' }, hex)));
}
function addFavorite(color) {
  if (!hexOk(color)) return;
  settings.favorites ||= [];
  if (SWATCHES.includes(color) || settings.favorites.includes(color)) { toast('Ese color ya está entre tus colores.'); return; }
  settings.favorites.push(color);
  saveSettings();
  renderAll(); renderSettings();
  toast(`${color} guardado en favoritos.`);
}

// ---------- Todo el PC ----------
function renderGlobal() {
  const g = settings.global;
  const ed = lookEditor(g, (patch, grouped) => setGlobal(patch, grouped));
  const host = $('.pc-body .controls');
  const hint = el('p', { class: 'hint' });
  const f = fx(g.effect);
  hint.textContent = g.effect === 'off' ? 'Todas las luces que siguen al PC quedan apagadas.'
    : f.hw && devices.some((d) => controlled(d) && d.experimental) ? 'Corre en el propio hardware, salvo en los componentes en prueba: para ellos Fly Hub queda en los iconos ocultos.'
    : f.hw ? 'Corre en el propio hardware: Fly Hub no necesita quedar abierto.'
    : 'Este efecto mantiene Fly Hub en los iconos ocultos para animarlo.';
  hint.dataset.tone = f.hw ? '' : 'warn';
  ed.firstChild.append(hint);
  host.replaceWith(ed);

  const ctl = devices.filter(controlled);
  const following = ctl.filter((d) => devCfg(d.id).follow);
  const scope = $('#scope');
  scope.replaceChildren();
  if (!ctl.length) scope.append('Sin componentes controlados');
  else if (following.length === ctl.length) scope.append(`Controla los ${ctl.length} componentes`);
  else {
    scope.append(el('span', {}, `Controla ${following.length} de ${ctl.length} componentes`),
      el('button', { class: 'link', onclick: syncAll }, icon('sync'), 'Sincronizar todo'));
  }
  scope.dataset.tone = following.length === 0 && ctl.length ? 'warn' : '';

  const p = $('#power-btn');
  p.setAttribute('aria-pressed', String(!settings.power));
  p.querySelector('span').textContent = settings.power ? 'Apagar todo' : 'Encender todo';
}
function setGlobal(patch, grouped = false) {
  snapshot();
  Object.assign(settings.global, patch);
  if (!settings.power) settings.power = true;
  commit({ light: grouped && settings.power });
  if (!grouped) $('#undo-btn').disabled = false;
}
function syncAll() {
  change(() => {
    for (const d of devices.filter((x) => x.writable)) {
      const c = devCfg(d.id);
      c.follow = true; c.zoneMode = false; delete c.untouched; delete c.note;
    }
  });
  toast('Todos los componentes siguen ahora a Todo el PC.', 'Deshacer', undo);
}

// ---------- Escenas ----------
function renderScenes() {
  $('#scene-list').replaceChildren(...settings.scenes.map((s) => el('button', {
    class: 'scene', 'aria-pressed': String(settings.activeScene === s.id),
    onclick: () => { snapshot(); settings.global = { ...s.global }; for (const [id, c] of Object.entries(s.devices)) settings.devices[id] = clone(c); settings.power = true; settings.activeScene = s.id; commit({ clearScene: false }); },
  }, el('i', { style: `--c:${s.global.effect === 'cycle' ? 'linear-gradient(90deg,#f55,#5ef,#c6f)' : s.global.color}` }), s.name)));
}
function saveScene() {
  const n = settings.scenes.filter((s) => s.id.startsWith('mine-')).length + 1;
  const scene = { id: 'mine-' + Date.now(), name: `Mi escena ${n}`, global: { ...settings.global }, devices: clone(settings.devices) };
  snapshot();
  settings.scenes.push(scene);
  settings.activeScene = scene.id;
  commit({ clearScene: false });
  toast(`Guardada como "${scene.name}".`, 'Deshacer', undo);
}

// ---------- Componentes ----------
const openRows = new Set();
const swatchOf = (look) => look.effect === 'off' ? 'transparent' : look.effect === 'native' ? `linear-gradient(90deg,${(look.colors.length > 1 ? look.colors : [look.color, look.color]).join(',')})` : look.effect === 'cycle' ? 'linear-gradient(90deg,#f55,#5ef,#c6f)' : look.color;
function renderDevices({ animate = false } = {}) {
  const list = $('#device-list');
  const top = list.scrollTop;
  list.classList.toggle('settled', !animate && list.childElementCount > 0);
  const ctl = devices.filter(controlled).length;
  $('#dev-count').textContent = `${devices.length} detectados · ${ctl} con Fly Hub`;
  list.replaceChildren(...devices.map((d, i) => {
    const c = devCfg(d.id);
    const open = openRows.has(d.id);
    const zoned = zonesOn(d, c);
    const ledColor = !controlled(d) ? 'transparent' : zoned ? 'linear-gradient(90deg,#5ef,#fd5,#c6f)' : swatchOf(effectiveLook(d));
    const mode = !d.writable ? null : c.untouched ? 'Sin cambios' : c.follow ? 'Sigue al PC' : zoned ? 'Por zonas' : nativeOn(d, c) ? nativeName(c.native.mode) : 'Personalizado';
    const row = el('button', { class: 'dev-row', 'aria-expanded': String(open), onclick: () => { if (open) { openRows.delete(d.id); selected = { id: null, zone: null }; } else { openRows.clear(); openRows.add(d.id); selected = { id: d.id, zone: null }; } renderDevices({ animate: true }); paintPreview(performance.now() / 1000, true); } },
      el('span', { class: 'dev-icon', style: `--led:${ledColor}` }, icon(KIND[d.kind].icon)),
      el('span', { style: 'min-width:0' },
        el('span', { class: 'dev-name' }, d.name),
        el('span', { class: 'dev-meta' }, KIND[d.kind].label, linked(d) ? ' · Vinculada' : null, d.experimental && d.writable ? el('span', { class: 'ro' }, 'En prueba') : d.writable ? null : el('span', { class: 'ro' }, icon('lock'), 'Solo lectura'))),
      el('span', { class: 'dev-mode', 'data-mode': c.untouched ? 'keep' : '' }, mode, icon('chevron')));
    const li = el('li', { class: 'device', 'data-open': String(open), 'data-id': d.id, style: `--i:${i}` }, row);
    if (open) li.append(deviceDetail(d, c));
    return li;
  }));
  list.scrollTop = top;
}
function deviceDetail(d, c) {
  const box = el('div', { class: 'dev-detail' });
  if (!d.writable) {
    box.append(el('p', { class: 'ro-note' }, d.experimental
      ? 'Todavía no está validado, así que Fly Hub no le envía cambios. Puedes probarlo con tres colores y activarlo si responde bien.'
      : hasChannels(d) ? 'A este controlador le falta saber cuántos LED tiene conectados. Indícalo y después podrás probarlo con tres colores.'
      : 'Fly Hub lo detecta, pero todavía no puede cambiar sus luces de forma segura. No le envía cambios.'),
    el('div', { class: 'trial-links' },
      d.experimental ? el('button', { class: 'ghost small', onclick: () => openTrial(d) }, 'Probar este componente') : null,
      channelsButton(d),
      el('button', { class: 'ghost small', onclick: () => openTrial(d, true) }, 'Ver informe')));
    return box;
  }
  const li = c.untouched && legacyNative.find((i) => i.deviceId === d.id);
  if (li) {
    const n = nativeName(li.native.mode);
    box.append(el('p', { class: 'ro-note' }, `En Fly Hub 3 usaba el efecto ${n} del fabricante. Fly Hub 4 todavía no le ha enviado nada.`));
    box.append(el('button', { class: 'primary small-primary', onclick: () => { legacyNative = legacyNative.filter((x) => x !== li); change(() => applyLegacy([li])); } }, `Usar ${n} como en Fly Hub 3`));
    return box;
  }
  if (c.untouched) {
    box.append(el('p', { class: 'ro-note' }, c.note || 'Fly Hub no le envía cambios: queda con el estilo que ya tenía.'));
    box.append(el('button', { class: 'ghost small', onclick: () => change(() => { delete c.untouched; delete c.note; c.follow = true; }) }, 'Controlar con Fly Hub'));
    return box;
  }
  const sw = el('button', { class: 'switch', role: 'switch', 'aria-checked': String(c.follow), 'aria-label': 'Seguir a Todo el PC',
    onclick: () => change(() => { if (c.follow) Object.assign(c, pick(settings.global)); c.follow = !c.follow; if (c.follow) c.zoneMode = false; }) });
  box.append(el('div', { class: 'follow' }, sw, c.follow ? 'Sigue el estilo de Todo el PC' : 'Tiene su propio estilo'));
  const mates = twinsOf(d);
  if (mates.length > 1) {
    const on = linked(d);
    const others = mates.filter((m) => m.id !== d.id).map((m) => m.name).join(', ');
    box.append(el('div', { class: 'follow' },
      el('button', { class: 'switch', role: 'switch', 'aria-checked': String(on), 'aria-label': 'Vincular componentes iguales', onclick: () => setLinked(d, !on) }),
      on ? `Vinculada con ${others}: los cambios se aplican a ${mates.length === 2 ? 'las dos' : 'todas'}` : `Vincular con ${others}`));
  }
  if (d.experimental) {
    if (!c.follow) box.append(lookEditor(effectiveLook(d), (patch, grouped) => { snapshot(); Object.assign(c, patch); commit({ light: grouped }); if (!grouped) $('#undo-btn').disabled = false; },
      { effects: EFFECTS.filter((e) => e.id === 'static' || e.id === 'off'), compact: true }));
    box.append(el('p', { class: 'ro-note' }, 'En prueba: solo color fijo, sin guardar en su memoria. Fly Hub debe quedar en los iconos ocultos para mantenerlo.'),
      el('div', { class: 'trial-links' },
        el('button', { class: 'ghost small', onclick: () => openTrial(d) }, 'Repetir la prueba'),
        channelsButton(d),
        el('button', { class: 'ghost small', onclick: () => setTrial(d, false) }, 'Dejar de usar')));
    return box;
  }
  if (c.follow) { box.append(...rainNote(d)); return box; }

  // Placas por USB: sus efectos oficiales ya están en «Por zonas», cada zona con el suyo.
  const natives = d.hardwareZones ? [] : d.nativeModes || [];
  const nat = nativeOn(d, c);
  if (d.zoneStudio || natives.length) {
    box.append(el('div', { class: 'segmented mode-switch', role: 'radiogroup', 'aria-label': 'Modo' },
      el('button', { class: 'seg', role: 'radio', 'aria-checked': String(!c.zoneMode && !nat), onclick: () => change(() => { c.zoneMode = false; c.nativeMode = false; }) }, 'Efectos Fly Hub'),
      d.zoneStudio ? el('button', { class: 'seg', role: 'radio', 'aria-checked': String(!!c.zoneMode && !nat), onclick: () => change(() => { c.zoneMode = true; c.nativeMode = false; for (const z of d.zones) zoneLook(c, z); }) }, icon('zones'), 'Por zonas') : null,
      natives.length ? el('button', { class: 'seg', role: 'radio', 'aria-checked': String(nat), onclick: () => change(() => {
        c.zoneMode = false; c.nativeMode = true;
        if (!c.native || !natives.some((m) => m.name === c.native.mode)) c.native = { mode: natives[0].name, colors: [c.color || '#FFFFFF'], direction: 1 };
      }) }, 'Del fabricante') : null));
  }
  if (nat) box.append(nativeEditor(d, c));
  else if (zonesOn(d, c)) box.append(zoneStudio(d, c));
  else box.append(lookEditor(c, (patch, grouped) => { snapshot(); Object.assign(c, patch); commit({ light: grouped }); if (!grouped) $('#undo-btn').disabled = false; }, { compact: true }));
  if (!nat && !d.animatable && (c.effect === 'wave')) box.append(el('p', { class: 'ro-note warn' }, 'Este componente guarda en su memoria con cada cambio, así que Ola queda como color fijo para no desgastarla.'));
  if (!nat) box.append(...rainNote(d));
  return box;
}
// Editor de efectos propios: se escribe en el componente solo al soltar o elegir, nunca
// mientras se arrastra (algunos, como la RAM Corsair, guardan en su memoria con cada cambio).
function nativeEditor(d, c) {
  const n = c.native;
  const m = d.nativeModes.find((x) => x.name === n.mode);
  const set = (fn) => change(fn);
  const wrap = el('div', { class: 'controls compact native' });
  wrap.append(el('div', { class: 'field' }, el('span', { class: 'label' }, 'Efecto'),
    el('div', { class: 'segmented dense', role: 'radiogroup', 'aria-label': 'Efecto propio' },
      d.nativeModes.map((x) => el('button', { class: 'seg', role: 'radio', 'aria-checked': String(x.name === n.mode), onclick: () => set(() => { n.mode = x.name; }) }, nativeName(x.name))))));
  if (m.colors > 0) {
    while (n.colors.length < m.colors) n.colors.push(n.colors[n.colors.length - 1] || '#FFFFFF');
    const slots = n.colors.slice(0, m.colors);
    wrap.append(el('div', { class: 'field' }, el('span', { class: 'label' }, m.colors > 1 ? 'Colores' : 'Color'),
      el('div', { class: 'color-slots' }, slots.map((col, k) => {
        const input = el('input', { type: 'color', value: col.toLowerCase(), 'aria-label': `Color ${k + 1}` });
        input.addEventListener('change', () => set(() => { n.colors[k] = input.value.toUpperCase(); }));
        return el('label', { class: 'slot', style: `--c:${col}` }, input, el('span', {}, col));
      })),
      el('div', { class: 'swatches mini' }, allSwatches().map((col) => el('button', { class: 'sw', style: `--c:${col}`, 'aria-label': `Usar ${col} en el primer color`, title: 'Primer color', onclick: () => set(() => { n.colors[0] = col; }) })))));
  }
  const sliders = el('div', { class: 'field two' });
  const commitSlider = (name, key, value) => {
    const out = el('output', {}, value + ' %');
    const r = el('input', { type: 'range', min: 0, max: 100, value, 'aria-label': name, style: `--p:${value}%` });
    r.addEventListener('input', () => { r.style.setProperty('--p', r.value + '%'); out.textContent = r.value + ' %'; });
    r.addEventListener('change', () => set(() => { c[key] = +r.value; }));
    return el('label', { class: 'slider' }, el('span', { class: 'label' }, name, out), r);
  };
  if (m.brightness) sliders.append(commitSlider('Brillo', 'brightness', c.brightness ?? 100));
  if (m.speed) sliders.append(commitSlider('Velocidad', 'speed', c.speed ?? 50));
  if (sliders.children.length) wrap.append(sliders);
  if (m.direction) {
    wrap.append(el('div', { class: 'field' }, el('span', { class: 'label' }, 'Dirección'),
      el('div', { class: 'segmented', role: 'radiogroup', 'aria-label': 'Dirección' },
        DIRECTIONS.map(([label, v]) => el('button', { class: 'seg', role: 'radio', 'aria-checked': String((n.direction ?? 1) === v), onclick: () => set(() => { n.direction = v; }) }, label)))));
  }
  wrap.append(el('p', { class: 'hint' }, d.animatable
    ? 'Animación oficial del fabricante: corre en el propio componente, igual en todas sus zonas, y Fly Hub no necesita quedar abierto.'
    : 'Corre en el propio componente y queda guardado en su memoria. Fly Hub solo le escribe cuando cambias algo aquí.'));
  return wrap;
}
// Lluvia en lo que no se puede animar (RAM Corsair RS): usa la suya de fábrica.
function rainNote(d) {
  if (d.animatable || effectiveLook(d).effect !== 'rain') return [];
  return [el('p', { class: 'ro-note' }, (d.nativeModes || []).some((m) => m.name === 'Rain')
    ? 'Usa su propia Lluvia de fábrica con tus colores: la corre el componente y queda guardada en su memoria.'
    : 'Este componente guarda en su memoria con cada cambio, así que Lluvia queda como color fijo para no desgastarla.')];
}
function zoneStudio(d, c) {
  const current = d.zones.includes(selected.zone) && selected.id === d.id ? selected.zone : d.zones[0];
  const look = zoneLook(c, current);
  const chips = el('div', { class: 'zone-chips', role: 'radiogroup', 'aria-label': 'Zonas' }, d.zones.map((z) => {
    const l = zoneLook(c, z);
    const f = zoneFxList(d).find((e) => e.id === l.effect) || zfx(l.effect);
    return el('button', { class: 'zone-chip', role: 'radio', 'aria-checked': String(z === current), onclick: () => { selected = { id: d.id, zone: z }; renderDevices(); paintPreview(performance.now() / 1000, true); } },
      el('i', { style: `--c:${l.effect === 'off' ? '#10252d' : f.color ? l.color : 'linear-gradient(135deg,#f55,#fd5,#5ef,#c6f)'}` }),
      el('span', {}, el('strong', {}, zoneLabel(z)), el('small', {}, f.name)));
  }));
  const hw = !!d.hardwareZones;
  const editor = lookEditor(look, (patch, grouped) => {
    snapshot(); Object.assign(look, patch);
    // La placa guarda cada cambio en su memoria: mientras arrastras solo cambia la vista previa.
    if (hw && grouped === true) return;
    commit({ light: !!grouped }); if (!grouped) $('#undo-btn').disabled = false;
  }, { effects: zoneFxList(d), compact: true });
  const toAll = el('button', { class: 'ghost small', onclick: () => change(() => { for (const z of d.zones) Object.assign(zoneLook(c, z), zpick(look)); }) }, icon('zones'), 'Usar en todas las zonas');
  const animated = d.zones.some((z) => { const e = zoneLook(c, z).effect; return e !== 'solid' && e !== 'off'; });
  return el('div', { class: 'zone-studio' }, chips,
    el('div', { class: 'zone-editor' }, el('div', { class: 'zone-title' }, el('strong', {}, zoneLabel(current)), toAll), editor),
    hw ? el('p', { class: 'hint' }, 'Efectos oficiales de ASRock, como en Fly Hub 3: los corre la propia placa, cada zona con el suyo, y Fly Hub no necesita quedar abierto.')
      : animated ? el('p', { class: 'hint', 'data-tone': 'warn' }, 'Las zonas animadas mantienen Fly Hub en los iconos ocultos (16 cuadros por segundo, bajo consumo).') : null);
}

// ---------- Ajustes ----------
function openSettings() {
  renderSettings();
  ['#settings', '#drawer-scrim'].forEach((q) => $(q).classList.remove('closing'));
  $('#settings').hidden = false; $('#drawer-scrim').hidden = false;
  requestAnimationFrame(() => $('#close-settings').focus());
}
// Cierra un panel con su animación de salida (corta) y luego lo oculta.
function closeAnimated(...els) {
  els.forEach((n) => {
    if (n.hidden || n.classList.contains('closing')) return;
    n.classList.add('closing');
    // Si se vuelve a abrir antes de terminar, 'closing' ya no está y no se oculta.
    const done = () => { if (!n.classList.contains('closing')) return; n.hidden = true; n.classList.remove('closing'); };
    const onEnd = (e) => { if (e.target === n) { n.removeEventListener('animationend', onEnd); done(); } };
    n.addEventListener('animationend', onEnd);
    setTimeout(() => { n.removeEventListener('animationend', onEnd); done(); }, 260);
  });
}
function closeSettings() { closeAnimated($('#settings'), $('#drawer-scrim')); $('#open-settings').focus(); }
async function renderSettings() {
  const app = settings.app;
  $('#set-show').setAttribute('aria-checked', String(app.showOnStartup));
  $('#set-tray').setAttribute('aria-checked', String(app.trayMode));
  $('#set-update').setAttribute('aria-checked', String(app.autoUpdate));
  $('#set-start').setAttribute('aria-checked', String(await api.startWithWindows().catch(() => false)));
  const favs = settings.favorites || [];
  $('#fav-list').replaceChildren(...favs.map((f) => el('span', { class: 'fav' }, el('i', { style: `--c:${f}` }), f,
    el('button', { 'aria-label': `Quitar ${f}`, title: 'Quitar', onclick: () => { settings.favorites = favs.filter((x) => x !== f); saveSettings(); renderSettings(); renderAll(); } }, icon('trash')))),
    ...(favs.length ? [] : [el('p', { class: 'set-lead' }, 'Aún no tienes favoritos. Usa el botón + junto a los colores para guardar uno.')]));
  $('#white-tone').replaceChildren(slider('Tono', settings.white ?? WHITE, (v) => { settings.white = v; commit({ clearScene: false, light: true }); }));
  const env = await api.environment().catch(() => ({}));
  const rows = [
    ['Versión', `Fly Hub ${env.version || '—'}`],
    ['Permisos de administrador', env.elevated ? 'Sí' : 'No: la RAM puede no aparecer'],
    ['PawnIO (acceso a RAM y placa)', pawnioText(env)],
    ['Motor', $('#engine-status').textContent],
    ...devices.map((d) => [d.name, d.experimental ? (d.writable ? 'En prueba' : 'Solo lectura · se puede probar') : hasChannels(d) ? 'Solo lectura · falta indicar sus LED' : !d.writable ? 'Solo lectura' : [d.zoneStudio ? 'Por zonas' : null, d.animatable ? 'Animable' : 'Sin animaciones (guarda en su memoria)'].filter(Boolean).join(' · ')]),
  ];
  $('#diag').replaceChildren(...rows.flatMap(([k, v]) => [el('dt', {}, k), el('dd', {}, v)]));
  $('#set-pawnio').hidden = env.pawnio !== false;
}
function wireSettings() {
  $('#open-settings').addEventListener('click', openSettings);
  $('#close-settings').addEventListener('click', closeSettings);
  $('#drawer-scrim').addEventListener('click', closeSettings);
  document.addEventListener('keydown', (e) => { if (e.key === 'Escape' && !$('#settings').hidden) closeSettings(); });
  $('#set-start').addEventListener('click', async (e) => {
    // Guardar el botón antes de esperar: después de `await`, currentTarget ya es null.
    const btn = e.currentTarget;
    const on = btn.getAttribute('aria-checked') !== 'true';
    try { await api.setStartWithWindows(on); btn.setAttribute('aria-checked', String(on)); }
    catch (err) { toast(errText(err)); }
  });
  $('#set-show').addEventListener('click', (e) => { settings.app.showOnStartup = !settings.app.showOnStartup; e.currentTarget.setAttribute('aria-checked', String(settings.app.showOnStartup)); saveSettings(); });
  $('#set-tray').addEventListener('click', (e) => {
    settings.app.trayMode = !settings.app.trayMode;
    e.currentTarget.setAttribute('aria-checked', String(settings.app.trayMode));
    api.setTrayMode(settings.app.trayMode);
    updateCloseLabel();
    saveSettings();
  });
  $('#set-update').addEventListener('click', (e) => { settings.app.autoUpdate = !settings.app.autoUpdate; e.currentTarget.setAttribute('aria-checked', String(settings.app.autoUpdate)); saveSettings(); });
  $('#reimport').addEventListener('click', reimportLegacy);
  $('#rescan').addEventListener('click', async (e) => {
    const btn = e.currentTarget;
    btn.disabled = true;
    findKeyboard();
    // Si la búsqueda falla se conserva la lista que ya había.
    try { devices = await scanAll(() => {}); renderAll(); toast(`${devices.length} componentes encontrados.`); }
    catch (err) { toast(errText(err)); }
    finally { btn.disabled = false; renderSettings(); }
  });
}
function pawnioText(env) {
  if (!env.pawnio) return 'Falta';
  if (env.pawnioTested) return `${env.pawnioVersion} · probamos Fly Hub con la ${env.pawnioTested}`;
  return env.pawnioVersion ? `Instalado · ${env.pawnioVersion}` : 'Instalado';
}
function updateCloseLabel() {
  const b = $('#win-close');
  const label = settings.app.trayMode ? 'Cerrar a los iconos ocultos' : 'Cerrar Fly Hub';
  b.setAttribute('aria-label', label); b.title = label;
}

// Aplica lo importado de Fly Hub 3 sobre la configuración actual.
function applyLegacy(items) {
  for (const i of items) {
    if (!i.supported) continue;
    const c = (settings.devices[i.deviceId] = { follow: false, effect: i.effect, color: i.color, brightness: i.brightness, speed: i.speed });
    if (i.zones && i.zones.length) {
      c.zoneMode = true; c.effect = 'static';
      c.zones = Object.fromEntries(i.zones.map((z) => [z.name, zpick(z)]));
    }
    if (i.native) {
      c.nativeMode = true; c.effect = 'static';
      c.native = { mode: i.native.mode, colors: [...i.native.colors], direction: i.native.direction ?? 1 };
    }
  }
}
async function reimportLegacy() {
  const items = await api.legacyImport().catch(() => []);
  const ok = items.filter((i) => i.supported);
  if (!ok.length) { toast('No se encontró configuración de Fly Hub 3 que se pueda traer.'); return; }
  change(() => applyLegacy(ok));
  closeSettings();
  toast(`Importado desde Fly Hub 3: ${ok.length} componente(s).`, 'Deshacer', undo);
}

// ---------- Avisos ----------
let toastTimer = 0;
function toast(text, action, onAction) {
  const t = $('#toast');
  t.replaceChildren(el('span', {}, text));
  if (action) t.append(el('button', { onclick: () => { t.hidden = true; onAction(); } }, action));
  t.hidden = false;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => { t.hidden = true; }, action ? 8000 : 5000);
}

function renderAll() { renderGlobal(); renderScenes(); renderDevices(); renderPreview(); }

// ---------- Asistente de primer uso ----------
function wizStep(step) {
  const order = ['scan', 'style', 'done'];
  const shown = step === 'import' ? 'style' : step;
  for (const li of document.querySelectorAll('.steps li')) {
    const i = order.indexOf(li.dataset.step), cur = order.indexOf(shown);
    li.dataset.state = i < cur ? 'done' : i === cur ? 'current' : '';
  }
  for (const p of document.querySelectorAll('.wiz-page')) p.hidden = p.dataset.page !== step;
}
const scanRow = (d, state, cls) => el('li', {},
  el('span', { class: 'dev-icon' }, icon(KIND[d.kind].icon)),
  el('span', { style: 'min-width:0' }, el('span', { class: 'dev-name' }, d.name), el('span', { class: 'dev-meta' }, KIND[d.kind].label)),
  el('span', { class: 'state ' + cls }, icon(cls === 'ro' ? 'lock' : 'check'), state));

async function runWizard() {
  $('#wizard').hidden = false;
  wizStep('scan');
  const list = $('#scan-list');
  list.replaceChildren();
  $('#scan-error').hidden = true;
  $('#scan-actions').hidden = true;
  $('#scan-retry').onclick = runWizard;
  $('#scan-retry').hidden = false;
  $('#scan-skip').hidden = true;
  $('#scan-pawnio').hidden = true;
  try {
    devices = await scanAll((d) => list.append(scanRow(d, d.writable ? 'Listo' : 'Solo lectura', d.writable ? '' : 'ro')));
  } catch (e) {
    devices = [];
    return wizardProblem(errText(e));
  }
  const env = await api.environment().catch(() => ({ elevated: true, pawnio: true }));
  if (!devices.length && !env.elevated) return wizardProblem('No se encontró ningún componente. Fly Hub necesita permisos de administrador para ver la memoria RAM: ciérralo y ábrelo desde su acceso directo.');
  if (!env.pawnio) {
    wizardProblem(devices.length
      ? 'Falta PawnIO, el controlador que permite ver la memoria RAM y algunas placas. Si tu RAM tiene luces, instálalo para que aparezca aquí.'
      : 'No se encontró ningún componente con luces. Falta PawnIO, el controlador que permite ver la memoria RAM y algunas placas: instálalo para buscar de nuevo.');
    $('#scan-pawnio').hidden = false;
    $('#scan-retry').hidden = true;
    $('#scan-skip').hidden = !devices.length;
    $('#scan-skip').onclick = wizardNext;
    return;
  }
  if (!devices.length) return wizardProblem('No se encontró ningún componente con luces compatible. Revisa que el PC tenga RGB y vuelve a buscar.');
  setTimeout(wizardNext, 700);
}
async function wizardNext() {
  const legacy = await api.legacyImport().catch(() => []);
  if (legacy.length) wizardImport(legacy); else wizardStyle();
}
function wizardProblem(text) {
  $('#scan-error').textContent = text;
  $('#scan-error').hidden = false;
  $('#scan-actions').hidden = false;
}
const lookText = (i) => {
  if (!i.supported) return 'Se queda como está';
  if (i.zones && i.zones.length) return `Por zonas · ${i.zones.length} zonas`;
  if (i.native) return `Efecto del fabricante · ${nativeName(i.native.mode)}`;
  const fxName = fx(i.effect).name;
  return i.effect === 'off' ? 'Apagado' : i.effect === 'cycle' ? fxName : `${fxName} ${i.color}`;
};
function wizardImport(legacy) {
  wizStep('import');
  $('#import-list').replaceChildren(...legacy.map((i) => {
    const d = devices.find((x) => x.id === i.deviceId);
    const row = scanRow(d || { kind: 'other', name: i.name }, lookText(i), i.supported ? '' : 'keep');
    if (i.supported && !(i.zones && i.zones.length) && i.effect !== 'cycle' && i.effect !== 'off') row.querySelector('.state').prepend(el('i', { class: 'swatch-dot', style: `--c:${i.color}` }));
    return row;
  }));
  $('#import-skip').onclick = () => wizardStyle();
  $('#import-apply').onclick = async () => {
    settings.global = { ...THEMES[0].look };
    // Lo que no venga de Fly Hub 3 queda como está: solo se cambia lo importado.
    for (const d of devices.filter((x) => x.writable)) settings.devices[d.id] = { follow: false, untouched: true, ...settings.global };
    for (const i of legacy.filter((x) => !x.supported)) settings.devices[i.deviceId] = { follow: false, untouched: true, note: i.note, ...settings.global };
    applyLegacy(legacy);
    await finishWizard();
  };
  $('#wiz-finish').onclick = () => { $('#wizard').hidden = true; showMain({ intro: true }); checkUpdates(); watchUpdates(); };
}
async function finishWizard() {
  settings.firstRunDone = true;
  const prev = await api.legacyAppSettings().catch(() => null);
  if (prev) settings.app = { ...settings.app, ...Object.fromEntries(Object.entries(prev).filter(([, v]) => v != null)) };
  try { await api.apply(buildPlan()); } catch (e) { toast(errText(e)); return; }
  api.setTrayMode(settings.app.trayMode);
  await api.saveSettings(settings).catch(() => {});
  wizStep('done');
}
function wizardStyle() {
  wizStep('style');
  let chosen = THEMES[0];
  const themes = $('#themes');
  const draw = () => themes.replaceChildren(...THEMES.map((t) => el('button', {
    class: 'theme', role: 'radio', 'aria-checked': String(chosen.id === t.id),
    onclick: () => { chosen = t; settings.global = { ...t.look }; draw(); api.apply(buildPlan()).catch(() => {}); },
  }, el('span', { class: 'theme-bar', style: `--g:${t.g}` }), el('strong', {}, t.name), el('span', {}, t.desc))));
  draw();
  $('#apply-theme').onclick = async () => { settings.global = { ...chosen.look }; await finishWizard(); };
  $('#wiz-finish').onclick = () => { $('#wizard').hidden = true; showMain({ intro: true }); checkUpdates(); watchUpdates(); };
}
async function scan(onDevice) {
  try { return await scanAll(onDevice); }
  catch (e) { toast(errText(e)); return []; }
}

// La animación de entrada solo se ve al terminar la primera configuración;
// las siguientes veces Fly Hub abre directo con lo último que dejaste.
function showMain({ intro = false } = {}) {
  const app = $('#app');
  app.hidden = false;
  renderAll();
  if (intro && !reduceMotion) {
    app.classList.remove('intro'); void app.offsetWidth; app.classList.add('intro');
    // Se quita al terminar: si quedara puesta, cada vez que la lista se redibuja
    // las filas repetirían su entrada y parpadearían.
    setTimeout(() => app.classList.remove('intro'), 2500);
  }
  showEnvironment();
  findKeyboard();
  offerZoneImport();
}
async function showEnvironment() {
  const note = $('#foot-note');
  const env = await api.environment().catch(() => null);
  if (!env) return;
  const problems = [];
  if (!env.elevated) problems.push('Fly Hub no tiene permisos de administrador, así que la memoria RAM puede no aparecer. Ábrelo desde su acceso directo.');
  if (!env.pawnio) problems.push('Falta PawnIO, el controlador que permite ver la RAM y algunas placas.');
  note.textContent = problems.length ? problems.join(' ') : `Fly Hub ${env.version}`;
  note.dataset.tone = problems.length ? 'warn' : '';
  if (!env.pawnio) note.append(el('button', { class: 'ghost small', onclick: openPawnio }, 'Instalar PawnIO'));
}
// Quien importó antes de que existieran las zonas: ofrece traer ahora los efectos por zona.
async function offerZoneImport() {
  await offerNativeImport();
  if (settings.zoneImportOffered) return;
  const waiting = devices.filter((d) => d.zoneStudio && devCfg(d.id).untouched);
  if (!waiting.length) return;
  const items = (await api.legacyImport().catch(() => [])).filter((i) => i.supported && i.zones && i.zones.length && waiting.some((d) => d.id === i.deviceId));
  settings.zoneImportOffered = true;
  saveSettings();
  if (!items.length) return;
  toast(`Fly Hub ya puede traer los efectos por zona de ${items[0].name} desde Fly Hub 3.`, 'Importar', () => {
    change(() => applyLegacy(items));
    selectPart(items[0].deviceId, null);
  });
}
// Quien importó antes de los efectos propios (4.1.1): ofrece traer el de la RAM Corsair ("Rain").
// Efectos del fabricante que tenía Fly Hub 3 en componentes que Fly Hub 4 aún no controla.
let legacyNative = [];
async function offerNativeImport() {
  const waiting = devices.filter((d) => (d.nativeModes || []).length && devCfg(d.id).untouched);
  if (!waiting.length) return;
  const items = (await api.legacyImport().catch(() => [])).filter((i) => i.supported && i.native && waiting.some((d) => d.id === i.deviceId));
  legacyNative = items;
  if (!items.length) return;
  renderDevices();
  if (settings.nativeImportOffered) return;
  settings.nativeImportOffered = true;
  saveSettings();
  toast(`Fly Hub ya puede usar el efecto ${nativeName(items[0].native.mode)} de ${items[0].name}, como en Fly Hub 3.`, 'Importar', () => {
    change(() => applyLegacy(items));
    selectPart(items[0].deviceId, null);
  });
}
// ---------- Componentes en prueba ----------
// Advertencia, tres colores con una pregunta cada uno, resultado e informe. El informe se muestra
// completo y la persona decide si lo copia: Fly Hub nunca lo envía.
const TRIAL_COLORS = [['rojo', '#FF0000'], ['verde', '#00FF00'], ['azul', '#0000FF']];
let trial = null;
async function setTrial(d, on) {
  const before = settings.experimental || {};
  const next = { ...before };
  if (on) next[d.id] = true; else delete next[d.id];
  settings.experimental = next;
  try { await sendTrials(); } catch (e) { settings.experimental = before; toast(errText(e)); return false; }
  markTrials(devices);
  commit({ clearScene: false });
  if (!on) toast(`Fly Hub ya no controla ${d.name}. Puede conservar el último color hasta reiniciar el PC.`);
  return true;
}
function trialView(title, body, actions) {
  $('#trial-title').textContent = title;
  $('#trial-body').replaceChildren(...body);
  $('#trial-error').hidden = true;
  $('#trial-actions').replaceChildren(...actions);
  // El foco va al título para que un lector de pantalla anuncie cada paso.
  requestAnimationFrame(() => $('#trial-title').focus());
}
const trialBtn = (label, onclick, main = false) => el('button', { class: main ? 'primary' : 'ghost', onclick }, label);
const trialError = (e) => { $('#trial-error').textContent = errText(e); $('#trial-error').hidden = false; };
function openTrial(d, onlyReport = false) {
  trial = { d, answers: [], from: document.activeElement, touched: false };
  ['#trial-card', '#trial-scrim'].forEach((q) => { $(q).classList.remove('closing'); $(q).hidden = false; });
  if (onlyReport) return trialReport();
  trialView(`Probar ${d.name}`, [
    el('p', {}, 'Este componente no está validado. Fly Hub le enviará rojo, verde y azul, y te preguntará qué ves.'),
    el('p', {}, 'Solo usa el modo directo y no pide guardar nada en su memoria. Aun así hay un riesgo: puede no responder o quedar con un color raro hasta que reinicies el PC.'),
    el('p', {}, 'Antes de seguir, cierra el programa de luces de su marca.'),
  ], [trialBtn('Ahora no', closeTrial), trialBtn('Entiendo, probar', () => trialStep(0), true)]);
}
async function trialStep(i) {
  const run = trial;
  const [name, color] = TRIAL_COLORS[i];
  for (const b of $('#trial-actions').children) b.disabled = true;
  run.touched = true;
  try { await api.testExperimental(run.d.id, color); }
  catch (e) {
    if (trial !== run) return;
    trialView('No se pudo hacer la prueba', [el('p', {}, 'El componente sigue como estaba en Fly Hub.')], [trialBtn('Cerrar', closeTrial), trialBtn('Reintentar', () => trialStep(i), true)]);
    return trialError(e);
  }
  if (trial !== run) return;
  const answer = (a) => { run.answers[i] = a; if (i < 2) trialStep(i + 1); else trialResult(); };
  trialView(`¿Se ve ${name}?`, [
    el('p', { class: 'trial-count' }, `Color ${i + 1} de 3 · ${run.d.name}`),
    el('div', { class: 'trial-color', style: `--c:${color}`, 'aria-hidden': 'true' }),
    el('p', {}, `Mira el componente: todas sus luces deberían estar en ${name}.`),
  ], [trialBtn('No cambió', () => answer('none')), trialBtn('Otro color', () => answer('other')), trialBtn(`Sí, ${name}`, () => answer('ok'), true)]);
}
function trialResult() {
  const { d, answers } = trial;
  if (answers.every((a) => a === 'ok')) {
    return trialView('Responde bien', [
      el('p', {}, 'Puedes controlarlo con un color fijo. Mientras esté en prueba, Fly Hub debe quedar en los iconos ocultos para mantener el color.'),
      el('p', {}, 'Tu informe nos ayuda a validarlo para todos.'),
    ], [trialBtn('Ver informe', trialReport), trialBtn(d.writable ? 'Seguir usándolo' : 'Activar', async () => { if (d.writable || await setTrial(d, true)) closeTrial(); }, true)]);
  }
  if (d.writable) setTrial(d, false);
  trialView('Todavía no es compatible', [
    el('p', {}, 'Fly Hub lo deja en solo lectura. Si quedó con un color de prueba, reinicia el PC o usa el programa de su marca.'),
    el('p', {}, 'Con tu informe podemos revisar qué falta.'),
  ], [trialBtn('Cerrar', closeTrial), trialBtn('Ver informe', trialReport, true)]);
}
async function trialReport() {
  const run = trial;
  const passed = run.answers.length === 3 && run.answers.every((a) => a === 'ok');
  let text;
  try { text = await api.compatReport(run.d.id, run.answers); }
  catch (e) { if (trial === run) { trialView('No se pudo crear el informe', [], [trialBtn('Cerrar', closeTrial, true)]); trialError(e); } return; }
  if (trial !== run) return;
  const box = el('textarea', { class: 'trial-report', readonly: true, rows: 10, spellcheck: 'false', 'aria-label': 'Informe de compatibilidad' });
  box.value = text;
  const copy = trialBtn('Copiar informe', () => { box.select(); copy.textContent = document.execCommand('copy') ? 'Copiado' : 'Usa Ctrl+C para copiar'; }, !passed || run.d.writable);
  trialView('Informe de compatibilidad', [
    el('p', {}, 'No incluye tu nombre ni números de serie, y Fly Hub no lo envía. Si quieres compartirlo, cópialo y pégalo en «Informe de compatibilidad» de GitHub. Ahí será público.'),
    box,
  ], [copy, trialBtn('Abrir GitHub', () => api.openReportPage().catch(trialError)),
    passed && !run.d.writable ? trialBtn('Activar', async () => { if (await setTrial(run.d, true)) closeTrial(); }, true) : null].filter(Boolean));
}
// ---------- LED por canal ----------
// Muchos controladores ARGB no saben cuántos LED tienen conectados y llegan con 0.
const hasChannels = (d) => !!(d.channels && d.channels.length);
const channelName = (c) => c.name.replace(/^channel\b/i, 'Canal');
const channelsButton = (d) => hasChannels(d) ? el('button', { class: 'ghost small', onclick: () => openChannels(d) }, d.experimental ? 'LED por canal' : 'Indicar LED por canal') : null;
function openChannels(d) {
  trial = { d, answers: [], from: document.activeElement, touched: false };
  ['#trial-card', '#trial-scrim'].forEach((q) => { $(q).classList.remove('closing'); $(q).hidden = false; });
  const run = trial;
  const rows = d.channels.map((ch, i) => ({ ch, input: el('input', { id: `ch-${i}`, type: 'number', inputmode: 'numeric', min: ch.min, max: ch.max, step: 1, value: ch.leds,
    'aria-describedby': `ch-${i}-range trial-error`, oninput: (e) => { e.target.removeAttribute('aria-invalid'); $('#trial-error').hidden = true; } }) }));
  const save = trialBtn('Guardar', async () => {
    const bad = rows.find(({ ch, input }) => {
      const n = Number(input.value);
      return input.value.trim() === '' || !Number.isInteger(n) || (n !== ch.leds && (n < ch.min || n > ch.max));
    });
    if (bad) {
      bad.input.setAttribute('aria-invalid', 'true');
      trialError(`${channelName(bad.ch)}: escribe un número entero entre ${bad.ch.min} y ${bad.ch.max}.`);
      return bad.input.focus();
    }
    const sizes = rows.map(({ ch, input }) => ({ zone: ch.zone, leds: Number(input.value) }));
    save.disabled = true;
    $('#trial-error').hidden = true;
    let res;
    try { res = await api.setChannelLeds(d.id, sizes); }
    catch (e) { save.disabled = false; if (trial === run) trialError(e); else toast(errText(e)); return; }
    devices = markTrials(res.devices);
    const now = devices.find((x) => x.id === d.id);
    // Se guarda lo que quedó de verdad en el controlador, no lo que se pidió.
    if (now) (settings.channels ||= {})[d.id] = Object.fromEntries(now.channels.map((c) => [c.zone, c.leds]));
    saveSettings();
    // En prueba y activo: los LED nuevos reciben su color.
    if (now && now.writable) commit({ clearScene: false }); else renderAll();
    if (trial !== run) return;
    if (res.rejected.length) {
      if (now) openChannels(now);
      trial.from = run.from;
      return trialError(`El controlador no aceptó todo: ${res.rejected.join(', ')}.`);
    }
    if (now && now.experimental && !now.writable) {
      trial.d = now;
      return trialView('LED guardados', [el('p', {}, `Ya puedes probar ${now.name} con tres colores para saber si responde bien.`)],
        [trialBtn('Ahora no', closeTrial), trialBtn('Probar ahora', () => { const { from } = run; openTrial(now); trial.from = from; }, true)]);
    }
    closeTrial();
    toast('LED por canal guardados.');
  }, true);
  trialView('LED por canal', [
    el('p', {}, `Indica cuántos LED hay conectados en cada canal de ${d.name}. Si un canal tiene varios ventiladores o tiras en cadena, suma todos. Deja en 0 los que no uses.`),
    el('div', { class: 'ch-list' }, rows.map(({ ch, input }, i) => el('div', { class: 'ch-row' },
      el('label', { for: `ch-${i}` }, channelName(ch)), el('span', { class: 'ch-range', id: `ch-${i}-range` }, `de ${ch.min} a ${ch.max}`), input))),
    el('p', {}, 'El número aparece en la caja o en la web del fabricante. Se guarda en este PC, y algunos controladores también lo guardan en su memoria.'),
  ], [trialBtn('Cancelar', closeTrial), save]);
}
function closeTrial() {
  const run = trial;
  if (!run) return;
  trial = null;
  closeAnimated($('#trial-card'), $('#trial-scrim'));
  // Si ya estaba activado, la prueba le cambió el color: se vuelve a poner el suyo.
  if (run.touched && run.d.writable) commit({ clearScene: false });
  const row = document.querySelector(`.device[data-id="${CSS.escape(run.d.id)}"] .dev-row`);
  if (run.from && run.from.isConnected) run.from.focus(); else if (row) row.focus();
}
function wireTrial() {
  ['#trial-close', '#trial-scrim'].forEach((q) => $(q).addEventListener('click', closeTrial));
  document.addEventListener('keydown', (e) => { if (e.key === 'Escape' && trial) { e.stopImmediatePropagation(); closeTrial(); } });
}
// ---------- PawnIO ----------
// Solo se descarga cuando la persona lo pide. El instalador es el oficial del autor, con sus avisos.
const PAW_TITLES = { ready: 'Instalar PawnIO', download: 'Descargando PawnIO', install: 'Termina en el instalador de PawnIO', error: 'PawnIO no quedó instalado' };
let pawnioFrom = null;
function pawStage(stage, status = '') {
  $('#pawnio-card').dataset.stage = stage;
  $('#paw-title').textContent = PAW_TITLES[stage];
  $('#paw-status').textContent = status;
}
function openPawnio() {
  pawnioFrom = document.activeElement;
  pawStage('ready');
  $('#paw-go').textContent = 'Descargar e instalar';
  ['#pawnio-card', '#pawnio-scrim'].forEach((q) => { $(q).classList.remove('closing'); $(q).hidden = false; });
  requestAnimationFrame(() => $('#paw-go').focus());
}
function closePawnio() {
  if (['download', 'install'].includes($('#pawnio-card').dataset.stage)) return;
  closeAnimated($('#pawnio-card'), $('#pawnio-scrim'));
  if (pawnioFrom && pawnioFrom.isConnected) pawnioFrom.focus();
}
async function runPawnio() {
  $('#paw-fill').style.transform = 'scaleX(0)';
  pawStage('download', 'Preparando la descarga…');
  let result;
  try { result = await api.installPawnio(); }
  catch (e) {
    $('#paw-go').textContent = 'Reintentar';
    return pawStage('error', errText(e));
  }
  if (!result.installed) {
    $('#paw-go').textContent = 'Intentar de nuevo';
    return pawStage('error', 'Se cerró el instalador sin terminar. Puedes intentarlo cuando quieras.');
  }
  $('#pawnio-card').dataset.stage = 'done';
  closePawnio();
  toast(result.restart ? 'PawnIO quedó instalado. Reinicia el PC para terminar.' : 'PawnIO quedó instalado. Buscando componentes…');
  if (!$('#wizard').hidden) return runWizard();
  // El motor se abre de nuevo, ya con PawnIO, y se retoma lo que estaba puesto.
  try {
    devices = await scanAll(() => {});
    renderAll();
    const plan = buildPlan();
    if (plan.items.length) await api.apply(plan);
    if (!result.restart) toast(`PawnIO quedó instalado. ${devices.length} componentes encontrados.`);
  } catch (e) { toast(errText(e)); }
  showEnvironment();
  if (!$('#settings').hidden) renderSettings();
}
function wirePawnio() {
  $('#paw-go').addEventListener('click', runPawnio);
  ['#paw-later', '#paw-close', '#pawnio-scrim'].forEach((q) => $(q).addEventListener('click', closePawnio));
  ['#set-pawnio', '#scan-pawnio'].forEach((q) => $(q).addEventListener('click', openPawnio));
  // Va antes que el Escape de Ajustes: si esta ventana está encima, solo se cierra ella.
  document.addEventListener('keydown', (e) => { if (e.key === 'Escape' && !$('#pawnio-card').hidden) { e.stopImmediatePropagation(); closePawnio(); } });
  api.onPawnioProgress((p) => {
    if (p.stage === 'download') {
      $('#paw-fill').style.transform = `scaleX(${p.downloaded / p.total})`;
      pawStage('download', `Descargando… ${mb(p.downloaded)} de ${mb(p.total)} MB`);
    } else if (p.stage === 'install') {
      pawStage('install', 'Pulsa instalar en la ventana de PawnIO y acepta sus condiciones. Fly Hub sigue solo cuando la cierres.');
    }
  });
}
// ---------- Teclado MADLIONS ----------
// Va aparte de las luces del PC: no sigue estilos ni escenas. Los cambios se preparan en `draft`
// y solo llegan al teclado con «Guardar», porque cada escritura gasta su memoria.
// Cada tecla: [columna de la matriz, nombre, ancho]. La posición en el teclado es fila × 15 + columna.
const KBD_ROWS = [
  [[0, 'Esc'], ...[...'1234567890-='].map((k, i) => [i + 1, k]), [13, 'Borrar', 2], [14, 'Ins']],
  [[0, 'Tab', 1.5], ...[...'QWERTYUIOP[]'].map((k, i) => [i + 1, k]), [13, '\\', 1.5], [14, 'Supr']],
  [[0, 'Bloq', 1.75], ...[..."ASDFGHJKL;'"].map((k, i) => [i + 1, k]), [13, 'Enter', 2.25], [14, 'RePág']],
  [[0, 'Shift', 2.25], ...[...'ZXCVBNM,./'].map((k, i) => [i + 2, k]), [12, 'Shift', 1.75], [13, '↑'], [14, 'AvPág']],
  [[0, 'Ctrl', 1.25], [1, 'Win', 1.25], [2, 'Alt', 1.25], [6, 'Espacio', 6.25], [9, 'Alt'], [10, 'Fn'], [11, 'Ctrl'], [12, '←'], [13, '↓'], [14, '→']],
];
const KBD_NAME = Object.fromEntries(KBD_ROWS.flatMap((row, r) => row.map(([c, name]) => [r * 15 + c, name])));
const KBD_ALL = KBD_ROWS.flatMap((row, r) => row.map(([c]) => r * 15 + c));
const KBD_WASD = [17, 31, 32, 33];
// [número del teclado, nombre, usa color, usa velocidad]
const KBD_FX = [
  [0, 'Apagado'], [1, 'Por tecla', true], [2, 'Color fijo', true], [3, 'Foco', true],
  [4, 'Degradado vertical', true], [5, 'Degradado horizontal', true], [6, 'Respiración', true, true],
  [7, 'Cinta 1', true, true], [8, 'Cinta 2', true, true], [9, 'Giro 1', true, true], [11, 'Giro 2', true, true],
  [13, 'Ciclo de colores', false, true], [19, 'Remolino 1', false, true], [23, 'Remolino 2', false, true], [25, 'Navidad'],
  [26, 'Respiración multicolor', true, true], [28, 'Flotación multicolor', true, true], [30, 'Lluvia digital'],
  [31, 'Al pulsar', true, true], [36, 'Cruz al pulsar', true, true], [39, 'Arcoíris al pulsar', false, true],
];
const KBD_PAINT = 1;
const KBD_BRIGHT = 210;
const KBD_TABS = [['keys', 'Teclas'], ['light', 'Luces'], ['more', 'Zonas muertas']];
// Puntos de partida: [nombre, para qué sirve, valores]. Después se puede afinar cada control.
const KBD_PRESETS = [
  ['Escribir', 'Recorrido largo, menos errores', { actuation: 200, rapid: 0 }],
  ['Equilibrado', 'Para todo', { actuation: 150, rapid: 1, press: 50, release: 50 }],
  ['Jugar', 'Respuesta rápida', { actuation: 80, rapid: 1, press: 20, release: 20 }],
];
const mm = (v) => (v / 100).toLocaleString('es-CL', { minimumFractionDigits: 2, maximumFractionDigits: 2 }) + ' mm';
// Efecto doble: lo dibuja Fly Hub, porque el teclado solo guarda un efecto. [valor, nombre, usa color]
const KBD_IDLE = [['keys', 'Tus colores'], ['solid', 'Color fijo', true], ['breathing', 'Respiración', true], ['wave', 'Ola', true],
  ['aurora', 'Aurora', true], ['stars', 'Estrellas', true], ['scanner', 'Escáner', true], ['heartbeat', 'Latido', true],
  ['fire', 'Fuego'], ['rainbow', 'Arcoíris'], ['vortex', 'Remolino'], ['off', 'Apagado']];
const KBD_PRESS = [['fade', 'Encender'], ['ripple', 'Onda'], ['cross', 'Cruz'], ['prism', 'Onda arcoíris'], ['depth', 'Según la presión'], ['heat', 'Calor']];
const KBD_PRESS_HELP = {
  fade: 'La tecla se enciende y se apaga poco a poco.', ripple: 'Sale una onda desde la tecla.', cross: 'La luz recorre la fila y la columna de la tecla.',
  prism: 'Una onda con los colores del arcoíris.', depth: 'Más color cuanto más bajas la tecla.', heat: 'Las teclas que más usas toman color y se enfrían en unos segundos.',
};
// Combinaciones listas: [nombre, en reposo, color, al pulsar, color].
const KBD_COMBOS = [
  ['Hielo y fuego', 'breathing', '#0080FF', 'ripple', '#FF2000'], ['Volcán', 'fire', '#FF2000', 'fade', '#FFFFFF'], ['Aurora', 'aurora', '#00FF60', 'ripple', '#8000FF'],
  ['Galaxia', 'stars', '#8000FF', 'prism', '#FF00FF'], ['Radar', 'scanner', '#00FF00', 'cross', '#FFFFFF'], ['Latido', 'heartbeat', '#FF0000', 'fade', '#FFFFFF'],
  ['Fiesta', 'vortex', '#FF00FF', 'cross', '#FFFFFF'], ['Mapa de calor', 'solid', '#0000FF', 'heat', '#FF0000'],
];
// Lo que se ajusta de cada efecto. Son independientes: cambiar uno no toca el otro.
const KBD_PART = {
  idle: ['idle', 'idleColor', 'idleSpeed', 'idleBright'],
  press: ['press', 'pressColor', 'pressRandom', 'pressSpeed', 'pressBright', 'pressReach'],
};
const kbdFx = () => {
  const f = (settings.keyboardFx ||= { on: false, idle: 'breathing', idleColor: '#0080FF', press: 'ripple', pressColor: '#FF2000' });
  // Antes había una velocidad y un brillo para los dos.
  const speed = f.speed ?? 50, bright = Math.round((f.brightness ?? 120) / KBD_BRIGHT * 100);
  f.idleSpeed ??= speed; f.pressSpeed ??= speed; f.idleBright ??= bright; f.pressBright ??= bright;
  f.pressReach ??= 100; f.pressRandom ??= false;
  f.own ||= {}; // posición → solo lo que esa tecla tiene distinto; lo demás sigue al general
  return f;
};
const kbdLook = (at) => {
  const f = kbdFx(), all = { ...f, ...f.own[at] };
  return Object.fromEntries([...KBD_PART.idle, ...KBD_PART.press].map((k) => [k, all[k]]));
};
const kbdOwn = (at, part) => KBD_PART[part].some((k) => kbdFx().own[at]?.[k] !== undefined);
const kbdFxSpec = () => {
  if (!kbdFx().on) return null;
  const all = Array.from({ length: 75 }, (_, at) => kbdLook(at));
  // El teclado tiene un solo brillo: se pone el más alto y cada efecto baja desde ahí.
  const top = Math.max(1, ...all.flatMap((l) => [l.idleBright, l.pressBright]));
  const looks = all.map(({ idleBright, pressBright, ...l }) => ({ ...l, idleColor: ledRgb(l.idleColor, kbdWarm()), pressColor: ledRgb(l.pressColor, kbdWarm()),
    idleLevel: Math.round(idleBright / top * 100), pressLevel: Math.round(pressBright / top * 100) }));
  return { looks, white: whiteLed(kbdWarm()), brightness: Math.round(top * KBD_BRIGHT / 100) };
};
// Lo más parecido a «En reposo» que el teclado puede mostrar solo: guarda un único efecto suyo o un color por tecla.
// [efecto del teclado, usa color]. Los demás no los tiene y quedan con su color fijo.
const KBD_ALONE = { breathing: [6, true], rainbow: [13], vortex: [19] };
function kbdAlone() {
  const now = kbd.state.config, looks = KBD_ALL.map(kbdLook), l = looks[0];
  const own = KBD_ALONE[l.idle], same = looks.every((x) => KBD_PART.idle.every((k) => x[k] === l[k]));
  const top = Math.max(...looks.map((x) => (x.idle === 'off' ? 0 : x.idleBright)));
  const light = { ...now.light, effect: top ? KBD_PAINT : 0, brightness: top ? Math.round(top * KBD_BRIGHT / 100) : now.light.brightness };
  if (top && own && same) {
    Object.assign(light, { effect: own[0], speed: Math.max(1, Math.round(l.idleSpeed * 2.55)) });
    if (own[1]) light.color = ledRgb(l.idleColor, kbdWarm());
    return { light, colors: now.colors, exact: true };
  }
  const colors = now.colors.map((old, at) => {
    if (!top || !KBD_ALL.includes(at)) return old;
    const x = kbdLook(at);
    // Los colores ya guardados se dejan igual: si no, bajarían un poco cada vez que se guarda.
    if (x.idle === 'keys') return old;
    return x.idle === 'off' ? [0, 0, 0] : ledRgb(/^#/.test(kbdLed(at)) ? kbdLed(at) : l.idleColor, kbdWarm()).map((v) => Math.round(v * x.idleBright / top));
  });
  return { light, colors, exact: looks.every((x) => ['solid', 'keys', 'off'].includes(x.idle)) };
}
// El teclado devuelve los colores un poco redondeados.
function kbdAloneSaved({ light, colors }) {
  const now = kbd.state.config, near = (a, b) => a.every((v, i) => Math.abs(v - b[i]) <= 14);
  if (light.effect !== now.light.effect) return false;
  if (!light.effect) return true;
  return light.brightness === now.light.brightness && (light.effect === KBD_PAINT ? KBD_ALL.every((at) => near(colors[at], now.colors[at]))
    : light.speed === now.light.speed && near(light.color, now.light.color));
}
// Se rehace al soltar cualquier control: compara lo elegido con lo que ya tiene el teclado.
function kbdAloneCard() {
  const plan = kbdAlone(), saved = kbdAloneSaved(plan), dirty = kbdDirty();
  return el('section', { class: 'kbd-card kbd-wide', id: 'kbd-alone' }, el('h3', {}, 'Sin Fly Hub'),
    el('p', { class: 'ro-note' }, `Guarda las luces de «En reposo» en la memoria del teclado: saldrán al encender el PC, antes de que abra Fly Hub, y en otros PC. El efecto al pulsar necesita Fly Hub abierto.${plan.exact ? '' : ' Este efecto en reposo no cabe en el teclado: se guardan sus colores, sin movimiento.'}`),
    el('button', { class: 'ghost', disabled: saved || dirty || kbd.busy, onclick: () => {
      const { light, colors } = kbdAlone();
      kbdRun('Guardando las luces en el teclado…', 'Listo: el teclado mostrará estas luces aunque Fly Hub esté cerrado.', () => api.keyboardSave({ ...kbd.state.config, light, colors }));
    } }, saved ? 'Ya están en el teclado' : 'Guardar en la memoria del teclado'),
    dirty ? el('p', { class: 'kbd-warn' }, 'Antes guarda o descarta los otros cambios.') : null);
}
// Cambia los efectos de las teclas elegidas o, sin elegir, los generales.
function setKbdLook(patch, wait = 0) {
  const f = kbdFx();
  if (kbd.sel.size) for (const at of kbd.sel) f.own[at] = { ...f.own[at], ...patch };
  setKbdFx(kbd.sel.size ? {} : patch, wait);
}
let kbdFxTimer = 0;
// El brillo sí se escribe en el teclado: se espera a que sueltes el control.
function setKbdFx(patch, wait = 0) {
  Object.assign(kbdFx(), patch);
  clearTimeout(kbdFxTimer);
  kbdFxTimer = setTimeout(async () => {
    saveSettings();
    if (kbd && !kbd.busy) $('#kbd-alone')?.replaceWith(kbdAloneCard());
    try { await api.keyboardFx(kbdFxSpec()); if (kbd && !kbd.busy) kbdStatus(''); } catch (e) { if (kbd) kbdStatus(errText(e), 'error'); else toast(errText(e)); }
  }, wait);
}
const resumeKbdFx = () => (settings.keyboardFx?.on ? api.keyboardFx(kbdFxSpec()).catch(() => {}) : null);
let kbd = null; // { state, draft, sel, tab, busy, asked }
const kbdDirty = () => !!kbd && JSON.stringify(kbd.draft) !== JSON.stringify(kbd.state.config);

async function findKeyboard() {
  const found = await api.keyboardRead().catch(() => null);
  // Si se quitó mientras su ventana está abierta, el aviso llega al guardar.
  if ($('#keyboard-card').hidden) $('#kbd-open').hidden = !found;
}
async function openKeyboard() {
  const btn = $('#kbd-open');
  btn.disabled = true;
  try {
    const state = await api.keyboardRead();
    if (!state) { btn.hidden = true; toast('El teclado ya no está conectado.'); return; }
    kbd = { state, draft: clone(state.config), sel: new Set(), tab: 'keys', busy: false, asked: null };
  } catch (e) { toast(errText(e)); return; } finally { btn.disabled = false; }
  ['#keyboard-card', '#kbd-scrim'].forEach((q) => { $(q).classList.remove('closing'); $(q).hidden = false; });
  renderKeyboard();
  watchKeyboard();
  kbdStatus(kbd.state.writable ? '' : 'Esta versión del teclado todavía no está probada: aquí solo puedes ver su configuración.', 'warn');
  requestAnimationFrame(() => $('#kbd-title').focus());
}
function closeKeyboard() {
  if (!kbd || kbd.busy) return;
  if (kbdDirty() && kbd.state.writable && kbd.asked !== 'close') {
    kbd.asked = 'close';
    kbdStatus('Tienes cambios sin guardar. Guárdalos, o cierra otra vez para descartarlos.', 'warn');
    return;
  }
  kbd = null;
  closeAnimated($('#keyboard-card'), $('#kbd-scrim'));
  $('#kbd-open').focus();
}
function kbdStatus(text, tone = '') {
  const s = $('#kbd-status');
  s.textContent = text; s.dataset.tone = tone;
}
function kbdFoot() {
  $('#kbd-save').disabled = kbd.busy || !kbd.state.writable || !kbdDirty();
  $('#kbd-restore').hidden = !kbd.state.backup || !kbd.state.writable;
  $('#kbd-restore').disabled = kbd.busy;
  $('#kbd-undo').hidden = !kbd.state.writable || !kbdDirty();
  $('#kbd-undo').disabled = kbd.busy;
  $('#kbd-restore').textContent = kbd.asked === 'restore' ? 'Sí, restaurar' : 'Restaurar copia';
}
function kbdEdit(fn) {
  fn(kbd.draft);
  kbd.asked = null;
  kbdStatus('');
  paintKeys();
  kbdFoot();
}
async function kbdRun(text, done, action) {
  kbd.busy = true; kbd.asked = null;
  $('#kbd-body').inert = true;
  kbdFoot(); kbdStatus(text);
  let result = [done, 'ok'];
  try {
    kbd.state = await action();
    kbd.draft = clone(kbd.state.config);
  } catch (e) {
    result = [errText(e), 'error'];
    // Pudo quedar a medias, y ya con copia: se lee lo que hay de verdad sin perder lo elegido.
    kbd.state = (await api.keyboardRead().catch(() => null)) || kbd.state;
  }
  kbd.busy = false;
  $('#kbd-body').inert = false;
  renderKeyboard();
  kbdStatus(...result);
}
// Control de distancia con botones para ajustar de a poco. Con teclas distintas entre sí muestra
// «varios» hasta que lo mueves.
function mmSlider(name, help, values, min, max, onInput) {
  const mixed = new Set(values).size > 1, value = values[0] ?? min;
  const fill = (v) => `${Math.max(0, Math.min(100, (v - min) / (max - min) * 100))}%`;
  const out = el('output', {}, mixed ? 'varios' : mm(value));
  const r = el('input', { type: 'range', min, max, step: 2, value, 'aria-label': name, 'aria-valuetext': mixed ? 'varios' : mm(value), style: `--p:${fill(value)}` });
  r.addEventListener('input', () => {
    const v = +r.value;
    r.style.setProperty('--p', fill(v)); out.textContent = mm(v); r.setAttribute('aria-valuetext', mm(v));
    onInput(v);
  });
  const step = (sign, text, label) => el('button', { class: 'kbd-step', 'aria-label': `${label} ${name.toLowerCase()}`, onclick: () => {
    r.value = +r.value + sign * 2; r.dispatchEvent(new Event('input'));
  } }, text);
  return el('div', { class: 'kbd-mm' },
    el('div', { class: 'kbd-mm-head' }, el('strong', {}, name), el('div', { class: 'kbd-stepper' }, step(-1, '−', 'Bajar'), out, step(1, '+', 'Subir'))),
    el('p', {}, help), r);
}
function kbdSelect(list) { kbd.sel = new Set(list); kbdPicked(); }
// Después de elegir teclas. En Luces, elegirlas pasa al efecto «Por tecla», el único que las distingue.
function kbdPicked() {
  if (kbd.tab !== 'light') { renderKeyPanel(); return; }
  if (kbdFx().on) { renderDuoPanel(); paintKeys(); return; }
  if (kbd.sel.size && kbd.draft.light.effect !== KBD_PAINT) {
    kbdEdit((d) => { d.light.effect = KBD_PAINT; });
    kbdStatus('Cambiaste al efecto «Por tecla»: así cada tecla puede tener su color.');
  }
  renderLightPanel(); paintKeys();
}
// Sin teclas elegidas, los controles valen para todo el teclado.
const kbdTarget = () => (kbd.sel.size ? [...kbd.sel] : KBD_ALL);
// Color aproximado de una tecla con lo que hay elegido: el mismo en todas las pestañas.
function kbdLed(at) {
  const rainbow = `hsl(${at % 15 * 24} 95% 55%)`, f = kbdFx();
  if (f.on) {
    const l = kbdLook(at);
    return { off: '', keys: kbdToScreen(kbd.state.config.colors[at]), rainbow, vortex: rainbow, fire: ['#FFB000', '#FF8000', '#FF5000', '#FF3000', '#FF1000'][4 - Math.floor(at / 15)] }[l.idle] ?? l.idleColor;
  }
  const l = kbd.draft.light, fx = KBD_FX.find(([id]) => id === l.effect);
  return l.effect === 0 ? '' : l.effect === KBD_PAINT ? kbdToScreen(kbd.draft.colors[at]) : !fx || fx[2] ? kbdToScreen(l.color) : rainbow;
}
function paintKeys() {
  const short = (v) => (v / 100).toLocaleString('es-CL', { minimumFractionDigits: 2 });
  const grid = $('#kbd-body .kbd-grid'), f = kbdFx();
  if (!grid) return;
  document.querySelectorAll('.kbd-preset').forEach((b, i) => {
    const values = Object.entries(KBD_PRESETS[i][2]);
    b.setAttribute('aria-checked', String(kbdTarget().every((at) => values.every(([k, v]) => kbd.draft.keys[at][k] === v))));
  });
  for (const b of grid.querySelectorAll('.kbd-key')) {
    const at = +b.dataset.at, k = kbd.draft.keys[at], old = kbd.state.config.keys[at], numbers = kbd.tab === 'keys';
    b.setAttribute('aria-pressed', String(kbd.sel.has(at)));
    if (!f.on || !kbd.colors) {
      b.style.setProperty('--k', kbdLed(at) || 'transparent');
      b.style.setProperty('--power', `${Math.round(35 + (f.on ? kbdLook(at).idleBright / 100 : kbd.draft.light.brightness / KBD_BRIGHT) * 65)}%`);
    }
    b.classList.toggle('own', kbd.tab === 'light' && f.on && kbdOwn(at, 'press'));
    b.style.setProperty('--p', kbdLook(at).pressColor);
    b.querySelectorAll('small').forEach((n) => {
      const v = n.dataset.v, on = numbers && (v === 'actuation' || k.rapid);
      n.textContent = !on ? '' : v === 'rapid' ? '' : short(k[v]);
      n.classList.toggle('on', on);
      n.classList.toggle('changed', on && k[v] !== old[v]);
    });
  }
}
// Mientras la ventana está abierta, muestra cómo baja cada tecla y, con el efecto doble, sus luces.
async function watchKeyboard() {
  const mine = kbd;
  while (kbd === mine) {
    const live = kbd.busy || paused() ? null : await api.keyboardLive(true).catch(() => null);
    if (kbd !== mine) break;
    if (live) showLive(live);
    await pause(live ? 40 : 400);
  }
  if (!kbd) api.keyboardLive(false).catch(() => {});
}
function showLive({ depth, colors }) {
  kbd.colors = kbdFx().on && colors;
  let deep = -1;
  for (const b of document.querySelectorAll('#kbd-body .kbd-key')) {
    const at = +b.dataset.at, d = depth[at] || 0;
    if (d > 15 && d > (depth[deep] || 0)) deep = at;
    if (b.live !== d) { b.live = d; b.style.setProperty('--d', Math.min(1, d / 350)); b.classList.toggle('down', d > 15); }
    if (kbd.colors) {
      // Una luz tenue se ve como un borde más suave, no más oscuro.
      const top = Math.max(1, ...colors[at]);
      b.style.setProperty('--k', kbdToScreen(colors[at].map((v) => Math.round(v / top * 255))));
      b.style.setProperty('--power', `${Math.round(top / 255 * 100)}%`);
    }
  }
  const sw = $('#kbd-body .kbd-switch');
  if (!sw || (deep < 0 && !sw.live)) return;
  sw.live = deep >= 0;
  const key = kbd.draft.keys[deep];
  sw.classList.toggle('live', sw.live);
  sw.style.setProperty('--now', sw.live ? Math.min(1, depth[deep] / 350) : 'var(--d)');
  sw.classList.toggle('hit', sw.live && depth[deep] >= key.actuation);
  $('#kbd-live').textContent = sw.live ? `${KBD_NAME[deep]}: ${mm(depth[deep])}` : 'Pulsa una tecla para verla aquí';
}
// Interruptor magnético: vástago blanco, tapa transparente y base menta. `--now` (0 a 1) baja el vástago.
const KBD_SWITCH = `<svg viewBox="0 0 146 130">
  <g class="sw-stem">
    <path class="sw-c" d="M41 40V72Q54 82 72 77V44Z"/><path class="sw-a" d="M35 17L58 11L92 20L69 26Z"/>
    <path class="sw-d" d="M46 19.9L69 13.9L81 17L58 23Z"/><path class="sw-a" d="M52 18.4L62 15.8L75 19.2L65 21.8Z"/>
    <path class="sw-b" d="M35 17L46 19.9V56L35 52Z"/><path class="sw-d" d="M46 19.9L58 23V58L46 54Z"/><path class="sw-a" d="M50 19.4L55 20.6V57L50 55Z"/>
    <path class="sw-b" d="M58 23L69 26V64L58 60Z"/><path class="sw-c" d="M69 26L92 20V56L69 64Z"/>
  </g>
  <ellipse class="sw-led" cx="63" cy="74" rx="44" ry="18"/>
  <path class="sw-glass" d="M27 40L70 52L64 93L8 71L13 63L20 61Z"/><path class="sw-glass right" d="M70 52L104 41Q109 42 110 47L112 61L119 64L121 70L64 93Z"/>
  <path class="sw-line" d="M27 40L37 37.500M92 38L104 41M70 52L68 78M20 61L65 79L112 61M42 47V67M58 51V74"/><path class="sw-shine" d="M29 43L38 45.500L29 66L20 62.500Z"/>
  <path class="sw-e" d="M8 79L62 100L58 119L49 113L38 108L17 105L12 101Z"/><path class="sw-f" d="M18 97L36 101L17 105Z"/>
  <path class="sw-f" d="M69 101L118 79L113 100L104 101L75 116L68 111Z"/><path class="sw-smoke" d="M104 88L116 82L112 98L104 99Z"/>
  <path class="sw-e" d="M2 71L62 93L70 94V101L62 101L2 78Z"/><path class="sw-e right" d="M70 94L122 70V77L70 101Z"/>
  <path class="sw-e" d="M53 98L68 101L64 124L58 126L53 122Z"/><path class="sw-f" d="M60 101L68 101L64 124L58 126Z"/><path class="sw-f" d="M79 113L89 109V121L85 126L81 122Z"/>
  <path class="sw-e right" d="M80 61Q81 58 84 57L92 55Q95 56 95.500 59L99 101L82 109L78 90Z"/><path class="sw-line dark" d="M80 85L97 79M84 100L97 95V101L84 106Z"/>
  <path class="sw-scale" d="M136 17V39M132 17H140M132 39H140"/><path class="sw-mark" d="M128 17H144"/>
</svg>`;
function renderKeyPanel() {
  const at = kbdTarget(), keys = at.map((i) => kbd.draft.keys[i]);
  const patch = (values) => kbdEdit((d) => at.forEach((i) => Object.assign(d.keys[i], values)));
  const set = (field) => (v) => patch({ [field]: v });
  const on = keys.every((k) => k.rapid), some = !on && keys.some((k) => k.rapid);
  const n = kbd.sel.size;
  const depth = el('div', { class: 'kbd-switch', 'aria-hidden': 'true', style: `--d:${keys[0].actuation / 350}` });
  depth.innerHTML = KBD_SWITCH;
  const live = el('p', { id: 'kbd-live', 'aria-hidden': 'true' }, 'Pulsa una tecla para verla aquí');
  const box = el('div', { id: 'kbd-keys', class: 'kbd-stack' },
    el('div', { class: 'kbd-target with-presets' },
      el('div', {}, el('h3', {}, n ? (n === 1 ? '1 tecla elegida' : `${n} teclas elegidas`) : 'Todo el teclado'),
      el('p', {}, n ? 'Los cambios solo se aplican a esas teclas.' : 'Los cambios se aplican a todas. Pulsa o arrastra sobre las teclas para elegir algunas.')),
      el('div', { class: 'kbd-presets', role: 'radiogroup', 'aria-label': 'Ajustes rápidos' }, KBD_PRESETS.map(([name, use, values], i) =>
      el('button', { class: 'kbd-preset', role: 'radio', 'aria-checked': 'false',
        onclick: () => { patch(values); renderKeyPanel(); document.querySelectorAll('.kbd-preset')[i].focus(); } }, el('strong', {}, name), el('span', {}, use))))),
    el('div', { class: 'kbd-cols' },
      el('section', { class: 'kbd-card kbd-act' }, el('div', { class: 'kbd-sw' }, depth, live),
        mmSlider('Punto de actuación', 'Más corto responde antes, pero es más fácil pulsar sin querer.', keys.map((k) => k.actuation), 10, 350, (v) => { depth.style.setProperty('--d', v / 350); set('actuation')(v); })),
      el('section', { class: 'kbd-card' },
        el('div', { class: 'set-row' }, el('div', {}, el('strong', {}, 'Rapid Trigger'), el('span', {}, some ? 'Activo solo en algunas de estas teclas.' : 'La tecla se suelta y se repite según el movimiento, sin volver arriba.')),
          el('button', { class: 'switch', role: 'switch', 'aria-checked': String(on), 'aria-label': 'Rapid Trigger', onclick: () => {
            set('rapid')(on ? 0 : 1); renderKeyPanel(); $('#kbd-keys .switch').focus();
          } })),
        on ? el('div', { class: 'field two' }, mmSlider('Volver a pulsar', 'Cuánto bajar para repetir.', keys.map((k) => k.press), 2, 350, set('press')),
          mmSlider('Soltar', 'Cuánto subir para soltar.', keys.map((k) => k.release), 2, 350, set('release'))) : null)));
  box.inert = !kbd.state.writable;
  $('#kbd-keys').replaceWith(box);
  paintKeys();
}
function renderDuoPanel() {
  const f = kbdFx(), at = [...kbd.sel], look = at.length ? kbdLook(at[0]) : f;
  const again = (focus) => { renderDuoPanel(); paintKeys(); $(focus)?.focus(); };
  const same = (field) => at.every((i) => kbdLook(i)[field] === look[field]);
  const choose = (id, label, list, field) => el('div', { class: 'kbd-modes', id, role: 'radiogroup', 'aria-label': label }, list.map(([value, name]) =>
    el('button', { class: 'seg', role: 'radio', 'aria-checked': String(look[field] === value && same(field)), onclick: () => { setKbdLook({ [field]: value }); again(`#${id} [aria-checked=true]`); } }, name)));
  const color = (field) => colorField(look[field], (hex, moving) => { setKbdLook({ [field]: hex }, moving ? 80 : 0); paintKeys(); if (!moving) renderDuoPanel(); }, { favorite: false });
  const warn = el('p', { class: 'kbd-warn' }, 'El fabricante avisa que con más de 60 % de brillo el teclado puede desconectarse.');
  const check = () => { warn.hidden = Math.max(...Array.from({ length: 75 }, (_, i) => kbdLook(i)).flatMap((l) => [l.idleBright, l.pressBright])) <= 60; };
  check();
  const range = (label, field, wait) => slider(label, look[field], (v) => { setKbdLook({ [field]: Math.round(v) }, wait); check(); if (field === 'idleBright') paintKeys(); });
  // Quita lo propio de una parte: en las teclas elegidas o, sin elegir, en todas.
  const reset = (part) => {
    const keys = (at.length ? at : Object.keys(f.own)).filter((i) => kbdOwn(i, part));
    return keys.length ? el('button', { class: 'ghost', onclick: () => {
      for (const i of keys) { for (const k of KBD_PART[part]) delete f.own[i][k]; if (!Object.keys(f.own[i]).length) delete f.own[i]; }
      setKbdFx({}); again(`#kbd-${part} [aria-checked=true]`);
    } }, at.length ? 'Usar el general' : `Quitar el de ${keys.length === 1 ? '1 tecla' : `${keys.length} teclas`}`) : null;
  };
  const head = (title, part) => el('div', { class: 'kbd-part' }, el('h3', {}, title), reset(part));
  const own = Object.keys(f.own).length;
  $('#kbd-light').replaceWith(el('div', { id: 'kbd-light', class: 'kbd-stack' },
    el('div', { class: 'kbd-target' },
      el('h3', {}, at.length ? (at.length === 1 ? `Efectos de la tecla ${KBD_NAME[at[0]]}` : `Efectos de ${at.length} teclas`) : own ? 'Efectos del resto del teclado' : 'Efectos de todo el teclado'),
      el('p', {}, at.length ? 'Lo que cambies aquí es solo para esas teclas; lo demás sigue al resto del teclado.' : 'Elige teclas para darles su propio color o efecto. El punto de una tecla es su color al pulsar.')),
    el('div', { class: 'kbd-combos', role: 'group', 'aria-label': 'Combinaciones listas' }, KBD_COMBOS.map(([name, idle, idleColor, press, pressColor], i) => {
      const values = { idle, idleColor, press, pressColor, pressRandom: false };
      return el('button', { class: 'kbd-combo', 'aria-pressed': String(Object.keys(values).every((k) => look[k] === values[k] && same(k))), style: `--a:${idleColor};--b:${pressColor}`,
        onclick: () => { setKbdLook(values); again(`.kbd-combo:nth-child(${i + 1})`); } }, name);
    })),
    el('div', { class: 'kbd-cols' },
      el('section', { class: 'kbd-card' }, head('En reposo', 'idle'), choose('kbd-idle', 'Efecto en reposo', KBD_IDLE, 'idle'),
        KBD_IDLE.find(([v]) => v === look.idle)[2] ? color('idleColor')
          : el('p', { class: 'ro-note' }, look.idle === 'keys' ? 'Usa los colores guardados en el teclado. Para cambiarlos, vuelve a «Un efecto», pinta las teclas y guarda.' : look.idle === 'off' ? 'Sin luz hasta que pulses.' : 'Este efecto usa sus propios colores.'),
        look.idle === 'off' ? null : range('Brillo', 'idleBright', 250),
        ['off', 'keys', 'solid'].includes(look.idle) ? null : range('Velocidad', 'idleSpeed', 80)),
      el('section', { class: 'kbd-card' }, head('Al pulsar', 'press'), choose('kbd-press', 'Efecto al pulsar', KBD_PRESS, 'press'),
        el('p', { class: 'ro-note' }, KBD_PRESS_HELP[look.press]),
        look.press === 'prism' ? null : el('div', { class: 'kbd-modes two', id: 'kbd-tint', role: 'radiogroup', 'aria-label': 'Color al pulsar' }, [[false, 'Un color'], [true, 'Uno distinto cada vez']].map(([value, name]) =>
          el('button', { class: 'seg', role: 'radio', 'aria-checked': String(look.pressRandom === value && same('pressRandom')), onclick: () => { setKbdLook({ pressRandom: value }); again('#kbd-tint [aria-checked=true]'); } }, name))),
        look.press === 'prism' || look.pressRandom ? null : color('pressColor'),
        range('Brillo', 'pressBright', 250),
        look.press === 'depth' ? null : range('Velocidad', 'pressSpeed', 80),
        ['ripple', 'cross', 'prism'].includes(look.press) ? range('Alcance', 'pressReach', 80) : null)),
    warn, kbdAloneCard(), kbdWhite(),
    el('p', { class: 'ro-note' }, 'Los cambios se ven al momento, sin pulsar Guardar. Fly Hub tiene que seguir abierto, aunque sea en la bandeja: al salir, vuelven las luces guardadas en el teclado. Para reaccionar solo mira cuánto baja cada tecla, y no guarda lo que escribes.')));
}
// Cada teclado da un blanco algo distinto: se afina a ojo.
function kbdWhite() {
  const duo = kbdFx().on;
  return el('section', { class: 'kbd-card kbd-wide' }, el('h3', {}, 'Blanco'),
    slider('Tono', kbdWarm(), (v) => {
      settings.keyboardWarm = v;
      if (duo) { setKbdFx({}, 80); return; }
      kbdEdit((d) => {
        d.colors = d.colors.map((c) => (isLedWhite(c) ? whiteLed(v) : c));
        if (isLedWhite(d.light.color)) d.light.color = whiteLed(v);
      });
    }, duo ? null : saveSettings),
    el('p', { class: 'ro-note' }, `Si el blanco se ve celeste, súbelo. Si se ve amarillento, bájalo.${duo ? '' : ' Cambia todas las teclas blancas; pulsa Guardar para verlo en el teclado.'}`));
}
function renderLightPanel() {
  if (kbdFx().on) { renderDuoPanel(); return; }
  const l = kbd.draft.light, [, , color, speed] = KBD_FX.find(([id]) => id === l.effect) || [];
  const set = (patch) => kbdEdit((d) => Object.assign(d.light, patch));
  const pct = (v, max) => Math.round(v / max * 100);
  const known = KBD_FX.some(([id]) => id === l.effect);
  const modes = el('div', { class: 'kbd-modes', role: 'radiogroup', 'aria-label': 'Efecto' }, (known ? KBD_FX : [[l.effect, `Efecto ${l.effect}`], ...KBD_FX]).map(([id, name]) =>
    el('button', { class: 'seg', role: 'radio', 'aria-checked': String(id === l.effect), onclick: () => { set({ effect: id }); if (id !== KBD_PAINT) kbd.sel.clear(); paintKeys(); renderLightPanel(); $('#kbd-light [aria-checked=true]').focus(); } }, name)));
  const warn = el('p', { class: 'kbd-warn' }, 'El fabricante avisa que con más de 60 % de brillo el teclado puede desconectarse.');
  const bright = (v) => { warn.hidden = v <= 60; };
  bright(pct(l.brightness, KBD_BRIGHT));
  const at = [...kbd.sel], paint = l.effect === KBD_PAINT;
  const look = el('section', { class: 'kbd-card' }, el('h3', {}, !paint || !at.length ? 'Color y brillo' : at.length === 1 ? 'Color de 1 tecla' : `Color de ${at.length} teclas`));
  if (l.effect === 0) look.append(el('p', { class: 'ro-note' }, 'Las luces están apagadas. Elige un efecto para encenderlas.'));
  else {
    if (paint) look.append(at.length
      ? colorField(kbdToScreen(kbd.draft.colors[at[0]]), (hex, moving) => { kbdEdit((d) => at.forEach((i) => { d.colors[i] = kbdToLed(hex); })); if (!moving) renderLightPanel(); }, { favorite: false })
      : el('p', { class: 'ro-note' }, 'Elige en el teclado las teclas que quieres pintar y después su color. Repite con otras teclas para usar otro color.'));
    else if (color) look.append(colorField(kbdToScreen(l.color), (hex, moving) => { set({ color: kbdToLed(hex) }); if (!moving) renderLightPanel(); }, { favorite: false }));
    else look.append(el('p', { class: 'ro-note' }, 'Este efecto usa sus propios colores.'));
    const row = el('div', { class: 'field two' }, slider('Brillo', pct(l.brightness, KBD_BRIGHT), (v) => { set({ brightness: Math.round(v * KBD_BRIGHT / 100) }); bright(v); }));
    if (speed) row.append(slider('Velocidad', pct(l.speed, 255), (v) => set({ speed: Math.max(1, Math.round(v * 255 / 100)) })));
    look.append(row, warn);
  }
  const box = el('div', { id: 'kbd-light', class: 'kbd-cols' },
    el('section', { class: 'kbd-card' }, el('h3', {}, 'Efecto'), modes), look, kbdWhite());
  box.inert = !kbd.state.writable;
  $('#kbd-light').replaceWith(box);
}
function kbdGrid() {
  const light = kbd.tab === 'light';
  // Al pulsar y arrastrar, todas las teclas quedan como la primera: elegidas o sin elegir.
  let paint = null, last = null;
  const mark = (at, on) => { if (kbd.sel.has(at) === on) return; if (on) kbd.sel.add(at); else kbd.sel.delete(at); kbdPicked(); };
  // Un movimiento rápido llega a saltos: se recorre el trozo intermedio para no dejar teclas sin elegir.
  const drag = (e) => {
    if (paint === null || !(e.buttons & 1)) { paint = null; return; }
    const [x, y] = last, dx = e.clientX - x, dy = e.clientY - y, steps = Math.ceil(Math.hypot(dx, dy) / 12);
    for (let i = 1; i <= steps; i++) {
      const key = document.elementFromPoint(x + dx * i / steps, y + dy * i / steps)?.closest('.kbd-key');
      if (key) mark(+key.dataset.at, paint);
    }
    last = [e.clientX, e.clientY];
  };
  return el('div', { class: 'kbd-case' }, el('div', { class: 'kbd-grid', role: 'group', 'aria-label': light ? 'Teclas para pintar' : 'Teclas', inert: !kbd.state.writable || kbd.tab === 'more', onpointerup: () => { paint = null; }, onpointermove: drag }, KBD_ROWS.map((row, r) => el('div', { class: 'kbd-line' }, row.map(([c, name, w = 1]) => {
    const at = r * 15 + c;
    return el('button', { class: 'kbd-key', 'data-at': at, style: `--w:${w}`,
      onpointerdown: (e) => { if (e.button) return; e.currentTarget.releasePointerCapture?.(e.pointerId); paint = !kbd.sel.has(at); last = [e.clientX, e.clientY]; mark(at, paint); },
      // El ratón ya se atendió arriba; `detail` es 0 cuando se pulsa con el teclado.
      onclick: (e) => { if (e.detail === 0) mark(at, !kbd.sel.has(at)); },
    }, el('span', {}, name), ['actuation', 'rapid', 'press', 'release'].map((v) => el('small', { 'data-v': v })));
  })))), el('div', { class: 'kbd-lip', 'aria-hidden': 'true' }, 'MADLIONS'));
}
function renderKeyboard() {
  const { state, draft } = kbd;
  $('#kbd-sub').textContent = `Versión ${state.version}${state.writable ? ' · los cambios se guardan en el propio teclado' : ''}`;
  $('#kbd-tabs').replaceChildren(...KBD_TABS.map(([id, name]) => el('button', { role: 'tab', id: `kbd-tab-${id}`, 'aria-selected': String(kbd.tab === id), 'aria-controls': 'kbd-body', onclick: () => {
    kbd.tab = id; if (id === 'light' && !kbdFx().on && kbd.draft.light.effect !== KBD_PAINT) kbd.sel.clear(); renderKeyboard(); $('#kbd-body').scrollTop = 0; $(`#kbd-tab-${id}`).focus();
  } }, name)));
  $('#kbd-body').setAttribute('aria-labelledby', `kbd-tab-${kbd.tab}`);
  const dead = (field) => (v) => kbdEdit((d) => { d[field] = v; });
  const quick = [['Todas', () => KBD_ALL], ['WASD', () => KBD_WASD], ['Invertir', () => KBD_ALL.filter((i) => !kbd.sel.has(i))], ['Ninguna', () => []]];
  const tools = el('div', { class: 'segmented dense', role: 'group', 'aria-label': 'Elegir teclas', inert: !state.writable }, quick.map(([name, list]) => el('button', { class: 'seg', onclick: () => kbdSelect(list()) }, name)));
  if (kbd.tab === 'keys') {
    $('#kbd-body').replaceChildren(
      el('div', { class: 'kbd-tools' }, tools,
        el('p', { class: 'kbd-legend' }, el('i', { 'data-v': 'actuation' }, 'Actuación'), el('i', { 'data-v': 'press' }, 'Volver a pulsar'), el('i', { 'data-v': 'release' }, 'Soltar'), el('i', { 'data-v': 'rapid' }, 'Rapid Trigger'), 'en mm')),
      kbdGrid(), el('div', { id: 'kbd-keys' }));
    renderKeyPanel();
  } else if (kbd.tab === 'light') {
    $('#kbd-body').replaceChildren(
      el('div', { class: 'kbd-tools' },
        el('div', { class: 'segmented dense', id: 'kbd-source', role: 'radiogroup', 'aria-label': 'Quién mueve las luces', inert: !state.writable }, [[false, 'Un efecto'], [true, 'Efecto doble']].map(([on, name]) =>
          el('button', { class: 'seg', role: 'radio', 'aria-checked': String(kbdFx().on === on), onclick: () => { if (kbdFx().on === on) return; kbd.sel.clear(); kbd.colors = null; setKbdFx({ on }); renderKeyboard(); $('#kbd-source [aria-checked=true]').focus(); } }, name))),
        tools,
        el('p', { class: 'kbd-legend' }, kbdFx().on ? 'Un efecto en reposo y otro al pulsar.' : 'Pulsa o arrastra para pintar teclas.')),
      kbdGrid(), el('div', { id: 'kbd-light' }));
    renderLightPanel();
  } else {
    $('#kbd-body').replaceChildren(
      el('div', { class: 'kbd-tools' }, el('p', { class: 'kbd-legend' }, 'Pulsa teclas en tu teclado para ver cuánto bajan.')), kbdGrid(),
      el('div', { class: 'kbd-stack', inert: !state.writable },
      el('div', { class: 'kbd-target' }, el('h3', {}, 'Zonas muertas de todo el teclado'), el('p', {}, 'Movimientos tan pequeños que el teclado no los cuenta. Con 0 mm, un temblor del dedo puede tomarse como pulsación.')),
      el('div', { class: 'kbd-cols' },
        el('section', { class: 'kbd-card' }, mmSlider('Al pulsar', 'Súbela si se pulsan teclas sin querer.', [draft.deadPress], 0, 100, dead('deadPress'))),
        el('section', { class: 'kbd-card' }, mmSlider('Al soltar', 'Súbela si una tecla se suelta sola mientras la mantienes.', [draft.deadRelease], 0, 100, dead('deadRelease'))))));
  }
  paintKeys(); kbdFoot();
}
function wireKeyboard() {
  $('#kbd-open').addEventListener('click', openKeyboard);
  $('#kbd-close').addEventListener('click', closeKeyboard);
  $('#kbd-scrim').addEventListener('click', closeKeyboard);
  document.addEventListener('keydown', (e) => { if (e.key === 'Escape' && !$('#keyboard-card').hidden) closeKeyboard(); });
  $('#kbd-save').addEventListener('click', () => kbdRun('Guardando en el teclado… no lo desconectes.', 'Guardado y comprobado en el teclado.', () => api.keyboardSave(kbd.draft)));
  $('#kbd-undo').addEventListener('click', () => { kbd.draft = clone(kbd.state.config); kbd.asked = null; renderKeyboard(); kbdStatus('Cambios descartados.'); $('#kbd-title').focus(); });
  $('#kbd-restore').addEventListener('click', () => {
    if (kbd.asked !== 'restore') {
      kbd.asked = 'restore'; kbdFoot();
      kbdStatus('Vuelve a la configuración que tenía antes de tu primer cambio con Fly Hub.', 'warn');
      return;
    }
    kbdRun('Restaurando la copia… no desconectes el teclado.', 'El teclado volvió a su configuración original.', api.keyboardRestore);
  });
}

// ---------- Actualizaciones ----------
// El botón de la barra abre una ventana con la versión nueva y sus notas. Al actualizar se ve
// la descarga real, luego la instalación (Fly Hub se cierra y vuelve a abrirse solo).
let pendingUpdate = null;
let lastCheck = 0;
const CHECK_EVERY = 15 * 60e3;
const pause = (ms) => new Promise((r) => setTimeout(r, ms));
const updating = () => !$('#update-card').hidden || !$('#keyboard-card').hidden || !$('#pawnio-card').hidden || !!trial;
// Busca una versión nueva y muestra el botón. Devuelve false si no se pudo revisar (sin conexión).
async function checkUpdates({ hidden = false } = {}) {
  if (updating()) return true;
  lastCheck = Date.now();
  try {
    const u = await Promise.race([api.checkUpdate(hidden), pause(20e3).then(() => { throw new Error('sin respuesta'); })]);
    if (updating()) return true;
    pendingUpdate = u || null;
    const pill = $('#update-pill');
    pill.hidden = !u;
    if (u) { pill.title = `Fly Hub ${u.version} está disponible`; pill.onclick = openUpdate; }
    return true;
  } catch { return false; }
}
// Con Fly Hub abierto solo se avisa con el botón: cada 15 minutos, o al volver a la ventana.
function watchUpdates() {
  setInterval(checkUpdates, CHECK_EVERY);
  window.addEventListener('focus', () => { if (Date.now() - lastCheck > 2 * 60e3) checkUpdates(); });
}
// Al encender el PC o abrir Fly Hub, la versión nueva se instala sola. Como máximo dos intentos
// por versión al día: si algo falla no queda reiniciándose, y el botón sigue disponible.
async function autoUpdate({ hidden = false, tries = 1 } = {}) {
  let ok = await checkUpdates({ hidden });
  for (let i = 1; !ok && i < tries; i++) { await pause(15e3); ok = await checkUpdates({ hidden }); }
  if (!pendingUpdate || !settings.app.autoUpdate || updating()) return;
  const { version } = pendingUpdate;
  const prev = settings.app.updateTry;
  const count = prev && prev.version === version && Date.now() - prev.at < 24 * 3600e3 ? prev.count : 0;
  if (count >= 2) return;
  settings.app.updateTry = { version, count: count + 1, at: Date.now() };
  // Sin poder anotar el intento no hay límite: mejor dejarlo en manos del botón.
  try { await api.saveSettings(settings); } catch { return; }
  await openUpdate();
  if (await runUpdate()) return;
  closeUpdate();
  await pause(400); // termina la animación de cierre
  toast('No se pudo actualizar ahora. Puedes intentarlo con el botón de arriba.');
  if (hidden) await checkUpdates(); // si lo intenta la persona, que vuelva con la ventana abierta
}
const mb = (b) => (b / 1048576).toLocaleString('es-CL', { minimumFractionDigits: 1, maximumFractionDigits: 1 });
const UPD_TITLES = { ready: (v) => `Fly Hub ${v} está lista`, download: (v) => `Descargando Fly Hub ${v}`, install: (v) => `Instalando Fly Hub ${v}`, error: () => 'No se pudo actualizar' };
function updStage(stage, status = '') {
  const card = $('#update-card');
  if (card.dataset.stage !== stage && pendingUpdate) $('#upd-title').textContent = UPD_TITLES[stage](pendingUpdate.version);
  card.dataset.stage = stage;
  $('#upd-status').textContent = status;
}
async function openUpdate() {
  const u = pendingUpdate;
  if (!u) return;
  const env = await api.environment().catch(() => null);
  const v = $('#upd-versions');
  v.replaceChildren(...(env && env.version ? ['Tienes la ', el('span', {}, env.version), ' · nueva: ', el('b', {}, u.version)] : ['Versión nueva: ', el('b', {}, u.version)]));
  $('#upd-notes').textContent = (u.notes || '').trim() || 'Mejoras y correcciones.';
  $('#upd-notes').hidden = !(u.notes || '').trim();
  $('#update-card').dataset.stage = '';
  updStage('ready');
  $('#upd-go').textContent = 'Actualizar ahora';
  ['#update-card', '#update-scrim'].forEach((q) => $(q).classList.remove('closing'));
  $('#update-card').hidden = false; $('#update-scrim').hidden = false;
  requestAnimationFrame(() => $('#upd-go').focus());
}
function closeUpdate() {
  if (['download', 'install'].includes($('#update-card').dataset.stage)) return;
  closeAnimated($('#update-card'), $('#update-scrim'));
  $('#update-pill').focus();
}
async function runUpdate() {
  const fill = $('#upd-fill');
  fill.style.transform = 'scaleX(0)';
  updStage('download', 'Preparando la descarga…');
  try {
    await api.installUpdate();
    // En Windows el instalador cierra Fly Hub antes de llegar aquí; si no, queda el aviso.
    updStage('install', 'Instalando… Fly Hub se cerrará y volverá a abrirse solo.');
    return true;
  } catch (e) {
    updStage('error', errText(e));
    $('#upd-go').textContent = 'Reintentar';
    return false;
  }
}
// Con una ventana abierta (Ajustes o Actualización), Tab recorre solo sus controles.
function trapFocus(e) {
  if (e.key !== 'Tab') return;
  const box = ['#keyboard-card', '#trial-card', '#pawnio-card', '#update-card', '#settings'].map((q) => $(q)).find((n) => !n.hidden && !n.classList.contains('closing'));
  if (!box) return;
  const items = [...box.querySelectorAll('button,[href],input,select,textarea,[tabindex]:not([tabindex="-1"])')]
    .filter((n) => !n.disabled && n.offsetParent !== null);
  if (!items.length) return;
  const first = items[0], last = items[items.length - 1];
  if (!box.contains(document.activeElement)) { e.preventDefault(); first.focus(); }
  else if (e.shiftKey && document.activeElement === first) { e.preventDefault(); last.focus(); }
  else if (!e.shiftKey && document.activeElement === last) { e.preventDefault(); first.focus(); }
}
function wireUpdates() {
  document.addEventListener('keydown', trapFocus);
  $('#upd-go').addEventListener('click', runUpdate);
  $('#upd-later').addEventListener('click', closeUpdate);
  $('#upd-close').addEventListener('click', closeUpdate);
  $('#update-scrim').addEventListener('click', closeUpdate);
  document.addEventListener('keydown', (e) => { if (e.key === 'Escape' && !$('#update-card').hidden) closeUpdate(); });
  api.onUpdateProgress((p) => {
    if (p.stage === 'download') {
      const pct = p.total ? Math.min(100, Math.round((p.downloaded / p.total) * 100)) : null;
      $('#upd-fill').style.transform = `scaleX(${(pct ?? 50) / 100})`;
      updStage('download', p.total ? `Descargando… ${mb(p.downloaded)} de ${mb(p.total)} MB · ${pct} %` : `Descargando… ${mb(p.downloaded)} MB`);
    } else if (p.stage === 'install') {
      updStage('install', 'Instalando… Fly Hub se cerrará y volverá a abrirse solo.');
    }
  });
}

// ---------- Inicio ----------
function wire() {
  $('#undo-btn').addEventListener('click', undo);
  $('#power-btn').addEventListener('click', () => { snapshot(); settings.power = !settings.power; commit({ clearScene: false }); });
  $('#save-scene').addEventListener('click', saveScene);
  $('#win-min').addEventListener('click', () => { setShown(false); api.minimize(); });
  $('#win-close').addEventListener('click', () => { setShown(false); api.hide(); });
  document.addEventListener('keydown', (e) => {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'z' && $('#keyboard-card').hidden && !(e.target instanceof HTMLInputElement && e.target.type === 'text')) { e.preventDefault(); undo(); }
  });
  api.onEngine(({ state, text }) => {
    $('#engine-status').textContent = text;
    $('#loader-text').textContent = text;
    $('.title-chip').dataset.state = state;
  });
  wireTrial();
  wirePawnio();
  wireKeyboard();
  wireSettings();
  wireUpdates();
  api.onVisible(setShown);
  api.isVisible().then(setShown, () => setShown(true));
  window.addEventListener('focus', () => setShown(true));
}

// Ajustes guardados por versiones anteriores de Fly Hub 4.
async function migrate() {
  settings.favorites ||= [];
  if (!settings.app) {
    settings.app = defaultApp();
    const prev = await api.legacyAppSettings().catch(() => null);
    if (prev) for (const [k, v] of Object.entries(prev)) if (v != null && k in settings.app) settings.app[k] = v;
  }
  settings.app.autoUpdate ??= true;
  settings.version = 2;
}

// Arranque con Windows: aplica el último estilo sin mostrar la ventana. Fly Hub se cierra
// salvo que haya animaciones o que el usuario quiera ver la ventana.
async function bootApply() {
  if (!settings.firstRunDone) return api.bootFinish(false);
  // Aunque la búsqueda falle se revisa si hay versión nueva: puede ser justo la que lo arregla.
  devices = await scanAll(() => {}).catch(() => []);
  await resumeKbdFx();
  const plan = buildPlan();
  if (plan.items.length) await api.apply(plan).catch(() => {});
  const show = settings.app.showOnStartup && devices.length > 0;
  showMain();
  if (show) api.show();
  // Primero las luces; después la actualización. La red puede tardar en estar lista.
  await autoUpdate({ hidden: true, tries: 3 });
  const stay = plan.needsBackground || settings.keyboardFx?.on || show || await api.isVisible().catch(() => false);
  if (stay) watchUpdates();
  return api.bootFinish(stay);
}

(async function start() {
  wire();
  if (api.demo) $('#demo-badge').hidden = false;
  settings = (await api.loadSettings().catch(() => null)) || freshSettings();
  await migrate();
  api.setTrayMode(settings.app.trayMode);
  await sendTrials().catch(() => {});
  updateCloseLabel();
  if (await api.bootMode().catch(() => false)) return bootApply();
  if (!settings.firstRunDone) return runWizard();
  // Mientras el motor abre y lee los componentes: pantalla de carga; después,
  // la ventana entra con su animación.
  const loader = $('#loader');
  loader.hidden = false;
  const t0 = performance.now();
  devices = await scan(() => {});
  const wait = 700 - (performance.now() - t0);
  if (wait > 0) await new Promise((r) => setTimeout(r, wait));
  if (!reduceMotion) { loader.classList.add('leaving'); await new Promise((r) => setTimeout(r, 300)); }
  loader.hidden = true;
  showMain({ intro: true });
  await resumeKbdFx();
  await resumeAnimations();
  await autoUpdate();
  watchUpdates();
})();
