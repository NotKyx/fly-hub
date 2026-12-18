// Copia OpenRGB (portátil, sin modificar) a src-tauri/engine/OpenRGB para que el instalador lo
// incluya. Esa carpeta está en .gitignore: los binarios de terceros nunca van al repositorio.
//
// Uso: node scripts/prepare-engine.mjs [carpeta_de_OpenRGB]
//      (por defecto usa la variable RGBHUB_OPENRGB_PATH)
import { cpSync, existsSync, mkdirSync, readdirSync, rmSync, statSync } from 'node:fs';
import { join, resolve, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const source = process.argv[2] || process.env.RGBHUB_OPENRGB_PATH;
if (!source) {
  console.error('Indica la carpeta de OpenRGB o define RGBHUB_OPENRGB_PATH.');
  process.exit(1);
}
const src = statSync(source).isDirectory() ? source : dirname(source);
if (!existsSync(join(src, 'OpenRGB.exe'))) {
  console.error(`No está OpenRGB.exe en ${src}`);
  process.exit(1);
}

// Solo binarios del programa: nunca la configuración ni los registros del usuario.
const allowed = /\.(exe|dll|bin)$/i;
// Qt 6 los usa solo para dibujar ventanas con Direct3D 12; aquí el motor corre sin ventana.
const skipped = new Set(['dxcompiler.dll', 'dxil.dll']);
const allowedDirs = new Set(['platforms', 'styles', 'imageformats']);
const dest = join(root, 'src-tauri', 'engine', 'OpenRGB');
rmSync(dest, { recursive: true, force: true });
mkdirSync(dest, { recursive: true });

let count = 0;
for (const name of readdirSync(src)) {
  const from = join(src, name);
  if (statSync(from).isDirectory()) {
    if (!allowedDirs.has(name.toLowerCase())) continue;
    cpSync(from, join(dest, name), { recursive: true, filter: (p) => statSync(p).isDirectory() || allowed.test(p) });
    count += readdirSync(from).length;
  } else if (allowed.test(name) && !skipped.has(name.toLowerCase())) {
    cpSync(from, join(dest, name));
    count += 1;
  }
}
console.log(`Motor listo: ${count} archivos copiados a ${dest}`);
