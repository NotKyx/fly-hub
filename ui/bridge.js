// Puente único entre la interfaz y el núcleo en Rust.
// Dentro de Tauri usa invoke(); abierto en un navegador usa datos de demostración
// y nunca toca hardware.
(function () {
  const tauri = window.__TAURI__;
  const isTauri = !!(tauri && tauri.core);

  const invoke = (cmd, args) => tauri.core.invoke(cmd, args);
  const listen = (evt, cb) => tauri.event.listen(evt, (e) => cb(e.payload));

  const real = {
    demo: false,
    scan: async (onDevice) => {
      const un = await listen('device-found', onDevice);
      try { return await invoke('scan_devices'); } finally { un(); }
    },
    loadSettings: () => invoke('load_settings'),
    saveSettings: (settings) => invoke('save_settings', { settings }),
    apply: (plan) => invoke('apply_plan', { plan }),
    setExperimental: (ids) => invoke('set_experimental', { ids }),
    testExperimental: (deviceId, color) => invoke('test_experimental', { deviceId, color }),
    setChannelLeds: (deviceId, sizes) => invoke('set_channel_leds', { deviceId, sizes }),
    compatReport: (deviceId, answers) => invoke('compat_report', { deviceId, answers }),
    openReportPage: () => invoke('open_report_page'),
    onEngine: (cb) => listen('engine-status', cb),
    checkUpdate: (hidden = false) => invoke('check_update', { hidden }),
    installUpdate: () => invoke('install_update'),
    onUpdateProgress: (cb) => listen('update-progress', cb),
    installPawnio: () => invoke('install_pawnio'),
    onPawnioProgress: (cb) => listen('pawnio-progress', cb),
    legacyImport: () => invoke('legacy_import'),
    environment: () => invoke('environment_info'),
    bootMode: () => invoke('boot_mode'),
    bootFinish: (keepRunning) => invoke('boot_finish', { keepRunning }),
    minimize: () => invoke('window_minimize'),
    hide: () => invoke('window_hide'),
    show: () => invoke('window_show'),
    isVisible: () => invoke('window_visible'),
    onVisible: (cb) => listen('window-visible', cb),
    setTrayMode: (enabled) => invoke('set_tray_mode', { enabled }),
    startWithWindows: () => invoke('start_with_windows'),
    setStartWithWindows: (enabled) => invoke('set_start_with_windows', { enabled }),
    legacyAppSettings: () => invoke('legacy_app_settings'),
    keyboardRead: () => invoke('keyboard_read'),
    keyboardSave: (config) => invoke('keyboard_save', { config }),
    keyboardRestore: () => invoke('keyboard_restore'),
    keyboardFx: (spec) => invoke('keyboard_fx', { spec }),
    keyboardLive: (on) => invoke('keyboard_live', { on }),
  };

  // ---------- Demostración (solo navegador) ----------
  const demoDevices = [
    { id: 'demo:corsair', name: 'Memoria Corsair', vendor: 'Corsair', kind: 'ram', writable: true, zones: ['Corsair DRAM'], zoneStudio: false, animatable: false, nativeModes: ['Color Shift', 'Color Pulse', 'Rainbow Wave', 'Color Wave', 'Visor', 'Rain', 'Marquee', 'Rainbow', 'Sequential'].map((name) => ({ name, colors: ['Rainbow Wave', 'Rainbow'].includes(name) ? 0 : 2, speed: true, brightness: true, direction: ['Rainbow Wave', 'Color Wave', 'Visor', 'Rain', 'Sequential'].includes(name) })) },
    { id: 'demo:xpg1', name: 'Memoria XPG (ENE) · 1', vendor: 'XPG / ENE', kind: 'ram', writable: true, zones: ['DRAM'], zoneStudio: false, animatable: true },
    { id: 'demo:xpg2', name: 'Memoria XPG (ENE) · 2', vendor: 'XPG / ENE', kind: 'ram', writable: true, zones: ['DRAM'], zoneStudio: false, animatable: true },
    { id: 'demo:gpu', name: 'Tarjeta gráfica Gigabyte', vendor: 'Gigabyte', kind: 'gpu', writable: true, zones: ['GPU Zone'], zoneStudio: false, animatable: true },
    { id: 'demo:fans', name: 'Controlador de ventiladores', vendor: 'Otra marca', kind: 'other', writable: false, experimental: true, zones: ['Canal 1', 'Canal 2'], zoneStudio: false, animatable: false },
    { id: 'demo:argb', name: 'Controlador ARGB', vendor: 'Otra marca', kind: 'other', writable: false, experimental: false, zones: [], zoneStudio: false, animatable: false,
      channels: [1, 2, 3].map((n) => ({ zone: n - 1, name: `Channel ${n}`, leds: 0, min: 0, max: 120 })) },
    { id: 'demo:other', name: 'Teclado RGB', vendor: 'Otra marca', kind: 'other', writable: false, zones: ['Teclas'], zoneStudio: false, animatable: false },
    { id: 'demo:asrock', name: 'Placa base ASRock', vendor: 'ASRock', kind: 'board', writable: true,
      zones: ['RGB LED 1 Header', 'RGB LED 2 Header', 'Addressable Header 1', 'Addressable Header 2', 'PCH', 'IO Cover', 'PCB'], zoneStudio: true, animatable: true, hardwareZones: true,
      nativeModes: ['Breathing', 'Strobe', 'Spectrum Cycle', 'Random', 'Music', 'Wave', 'Spring', 'Stack', 'Cram', 'Scan', 'Neon', 'Water', 'Rainbow']
        .map((name) => ({ name, colors: ['Breathing', 'Strobe'].includes(name) ? 1 : 0, speed: name !== 'Music' && name !== 'Neon', brightness: name === 'Music', direction: false })) },
  ];
  const wait = (ms) => new Promise((r) => setTimeout(r, ms));
  let demoSettings = null;
  try { demoSettings = JSON.parse(localStorage.getItem('flyhub-demo-settings') || 'null'); } catch { /* sin almacenamiento */ }
  let engineCb = () => {};
  let updateCb = null;
  let demoStart = true;
  // ?pawnio=falta, ?pawnio=cancela o ?pawnio=error: para revisar la instalación de PawnIO.
  const demoPawnio = new URLSearchParams(location.search).get('pawnio');
  let pawnioReady = !demoPawnio;
  let pawnioCb = () => {};

  // ?teclado=no, ?teclado=version o ?teclado=error: para revisar esos casos.
  const demoKeyboard = new URLSearchParams(location.search).get('teclado');
  const keyboardOriginal = {
    keys: Array.from({ length: 75 }, () => ({ actuation: 150, rapid: 1, press: 50, release: 50 })),
    colors: Array.from({ length: 75 }, (_, i) => (i % 15 < 7 ? [21, 219, 255] : [255, 255, 255])),
    deadPress: 16, deadRelease: 16, light: { effect: 3, speed: 90, color: [0, 224, 200], brightness: 210 },
  };
  const keyboard = { version: demoKeyboard === 'version' ? '1.07' : '1.06', writable: demoKeyboard !== 'version', backup: false, config: keyboardOriginal };

  const demo = {
    demo: true,
    scan: async (onDevice) => {
      engineCb({ state: 'busy', text: 'Leyendo componentes' });
      for (const d of demoDevices) { await wait(380); onDevice(d); }
      engineCb({ state: 'idle', text: 'Motor en reposo' });
      return demoDevices;
    },
    loadSettings: async () => demoSettings,
    saveSettings: async (s) => {
      demoSettings = s;
      try { localStorage.setItem('flyhub-demo-settings', JSON.stringify(s)); } catch { /* sin almacenamiento */ }
    },
    apply: async (plan) => {
      engineCb({ state: 'busy', text: 'Aplicando' });
      await wait(160);
      engineCb({ state: 'idle', text: plan.needsBackground ? 'Animación activa' : 'Motor en reposo' });
      return { applied: plan.items.length, failures: [] };
    },
    setExperimental: async () => {},
    // Como en la app: con algún LED indicado, el componente pasa a poder probarse.
    setChannelLeds: async (id, sizes) => {
      await wait(160);
      const d = demoDevices.find((x) => x.id === id);
      for (const s of sizes) d.channels.find((c) => c.zone === s.zone).leds = s.leds;
      d.experimental = d.channels.some((c) => c.leds > 0);
      d.writable = false;
      d.zones = d.channels.filter((c) => c.leds > 0).map((c) => c.name);
      return { devices: demoDevices, rejected: [] };
    },
    testExperimental: async () => { await wait(160); },
    compatReport: async (id, answers) => {
      const d = demoDevices.find((x) => x.id === id);
      const seen = { ok: 'se vio bien', other: 'se vio otro color', none: 'no cambió' };
      return ['Informe de compatibilidad de Fly Hub (demostración)', `Componente: ${d.name}`, `Marca: ${d.vendor}`, `Se puede probar: ${d.experimental ? 'sí' : 'no'}`,
        ...(answers.length ? answers.map((a, i) => `${['Rojo', 'Verde', 'Azul'][i]}: ${seen[a]}`) : ['Prueba: no realizada'])].join('\n');
    },
    openReportPage: async () => {},
    onEngine: async (cb) => { engineCb = cb; return () => {}; },
    checkUpdate: async () => ({ version: '4.6.0', notes: 'Pantalla de actualización con progreso.\nColores puros y selector de color completo.\nLluvia en dos colores para la RAM.' }),
    // Demo: simula la descarga de 12 MB y la instalación.
    installUpdate: async () => {
      const total = 12_400_000;
      for (let d = 0; d <= total; d += 620_000) { updateCb && updateCb({ stage: 'download', downloaded: Math.min(d, total), total }); await wait(120); }
      updateCb && updateCb({ stage: 'install' });
      await wait(2500);
    },
    onUpdateProgress: async (cb) => { updateCb = cb; return () => {}; },
    legacyImport: async () => [
      { deviceId: 'demo:xpg1', name: 'Memoria XPG', supported: true, effect: 'static', color: '#FF0000', brightness: 100, speed: 50, note: '' },
      { deviceId: 'demo:gpu', name: 'Tarjeta gráfica Gigabyte', supported: true, effect: 'static', color: '#FFFFFF', brightness: 100, speed: 50, note: '' },
      { deviceId: 'demo:asrock', name: 'Placa base ASRock', supported: true, effect: 'static', color: '#FFFFFF', brightness: 100, speed: 50, note: '',
        zones: [
          { name: 'PCH', effect: 'neon', color: '#FFFFFF', brightness: 100, speed: 14 },
          { name: 'IO Cover', effect: 'solid', color: '#FFFFFF', brightness: 100, speed: 0 },
          { name: 'PCB', effect: 'stack', color: '#FFFFFF', brightness: 100, speed: 53 },
          { name: 'Addressable Header 1', effect: 'solid', color: '#FFFFFF', brightness: 100, speed: 50 },
        ] },
      { deviceId: 'demo:corsair', name: 'Memoria Corsair', supported: true, effect: 'native', color: '#FFFFFF', brightness: 100, speed: 100, note: '', native: { mode: 'Rain', colors: ['#FFFFFF', '#FF0000'], direction: 3 } },
    ],
    environment: async () => ({ elevated: true, pawnio: pawnioReady, pawnioVersion: pawnioReady ? '2.2.0' : null, version: '4.5.1' }),
    installPawnio: async () => {
      const total = 3_410_960;
      for (let i = 1; i <= 10; i++) { pawnioCb({ stage: 'download', downloaded: total * i / 10, total }); await wait(120); }
      if (demoPawnio === 'error') throw 'No se pudo descargar PawnIO. Revisa tu conexión a internet y vuelve a intentarlo.';
      pawnioCb({ stage: 'install' });
      await wait(2000);
      pawnioReady = demoPawnio !== 'cancela';
      return { installed: pawnioReady, restart: false };
    },
    onPawnioProgress: async (cb) => { pawnioCb = cb; return () => {}; },
    bootMode: async () => false,
    bootFinish: async () => {},
    minimize: async () => {},
    hide: async () => {},
    show: async () => {},
    isVisible: async () => true,
    onVisible: async () => () => {},
    setTrayMode: async () => {},
    startWithWindows: async () => demoStart,
    setStartWithWindows: async (on) => { await wait(200); demoStart = on; },
    keyboardRead: async () => (demoKeyboard === 'no' ? null : structuredClone(keyboard)),
    keyboardSave: async (config) => {
      await wait(900);
      if (demoKeyboard === 'error') { keyboard.backup = true; throw 'El teclado no guardó todos los cambios. Usa «Restaurar copia» para volver a tu configuración original.'; }
      Object.assign(keyboard, { config: structuredClone(config), backup: true });
      return structuredClone(keyboard);
    },
    keyboardFx: async (spec) => { window.demoKeyboardFx = spec; if (demoKeyboard === 'error') throw 'El teclado se desconectó.'; },
    // La demo «pulsa» una tecla con ?teclado=vivo.
    keyboardLive: async () => ({ depth: Array.from({ length: 75 }, (_, i) => (demoKeyboard === 'vivo' && i === 32 ? 231 : 0)), colors: null }),
    keyboardRestore: async () => { await wait(900); keyboard.config = structuredClone(keyboardOriginal); return structuredClone(keyboard); },
    legacyAppSettings: async () => ({ startWithWindows: true, showOnStartup: true, trayMode: true }),
  };

  window.FlyHub = isTauri ? real : demo;
})();
