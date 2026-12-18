// Compila el instalador firmado de Fly Hub y prepara lo que se sube a GitHub Releases.
//
// Uso: node scripts/release.mjs [carpeta_de_OpenRGB] [--notes "texto"]
// Requiere la llave privada en %USERPROFILE%\.tauri\flyhub.key (nunca en el repositorio).
// Deja en dist: FlyHub-<versión>-Setup.exe, su .sig y latest.json.
import { copyFileSync, existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
import { join, resolve, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';
import { homedir } from 'node:os';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const args = process.argv.slice(2);
const notesAt = args.indexOf('--notes');
const notes = notesAt >= 0 ? args[notesAt + 1] : '';
const engineSource = args.find((a, i) => !a.startsWith('--') && i !== notesAt + 1);

const key = process.env.TAURI_SIGNING_PRIVATE_KEY || join(homedir(), '.tauri', 'flyhub.key');
if (!process.env.TAURI_SIGNING_PRIVATE_KEY && !existsSync(key)) {
  console.error(`Falta la llave de firma: ${key}`);
  process.exit(1);
}
const conf = JSON.parse(readFileSync(join(root, 'src-tauri', 'tauri.conf.json'), 'utf8'));
const version = conf.version;

// Sin esto, el ejecutable llevaría dentro las rutas de la persona que compila (C:\\Users\\...).
const cargoHome = process.env.CARGO_HOME || join(homedir(), '.cargo');
const rustflags = [[homedir(), '~'], [cargoHome, 'cargo'], [root, 'fly-hub']].flatMap(([from, to]) => ['--remap-path-prefix', `${from}=${to}`]);

const run = (cmd, argv, env = {}) => execFileSync(cmd, argv, { cwd: root, stdio: ['ignore', 'inherit', 'inherit'], env: { ...process.env, ...env }, shell: process.platform === 'win32' });

run('node', ['scripts/prepare-engine.mjs', ...(engineSource ? [engineSource] : [])]);
run('npx', ['tauri', 'build'], {
  CARGO_ENCODED_RUSTFLAGS: rustflags.join('\x1f'),
  TAURI_SIGNING_PRIVATE_KEY: process.env.TAURI_SIGNING_PRIVATE_KEY || readFileSync(key, 'utf8').trim(),
  // Se fija aunque esté vacía para que la compilación nunca se quede esperando una contraseña.
  TAURI_SIGNING_PRIVATE_KEY_PASSWORD: process.env.TAURI_SIGNING_PRIVATE_KEY_PASSWORD ?? '',
});

const nsis = join(root, 'src-tauri', 'target', 'release', 'bundle', 'nsis');
const setup = readdirSync(nsis).find((f) => f.includes(version) && f.endsWith('-setup.exe'));
if (!setup || !existsSync(join(nsis, setup + '.sig'))) {
  console.error('No se encontró el instalador firmado.');
  process.exit(1);
}
const out = join(root, 'dist');
mkdirSync(out, { recursive: true });
const name = `FlyHub-${version}-Setup.exe`;
copyFileSync(join(nsis, setup), join(out, name));
copyFileSync(join(nsis, setup + '.sig'), join(out, name + '.sig'));
const latest = {
  version,
  notes,
  pub_date: new Date().toISOString(),
  platforms: {
    'windows-x86_64': {
      signature: readFileSync(join(nsis, setup + '.sig'), 'utf8').trim(),
      url: `https://github.com/NotKyx/fly-hub/releases/download/v${version}/${name}`,
    },
  },
};
writeFileSync(join(out, 'latest.json'), JSON.stringify(latest, null, 2) + '\n');
console.log(`Listo en ${out}: ${name}, ${name}.sig y latest.json`);
console.log(`Publica una release con la etiqueta v${version} y sube esos tres archivos.`);
