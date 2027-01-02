// Baut den Resource-Preparer aus diesem Checkout und legt ihn in resources/ ab.
//
// Warum: ein Installer, der eine irgendwo gebaute horizon-prepare.exe mitliefert (eine alte
// Kopie, oder ein x86_64-pc-windows-gnu-Build mit zu altem GNU ld), startet auf dem PC eines
// Spielers nicht: Windows beendet ihn mit 0xC0000005 (Zugriffsverletzung) und ohne jede Ausgabe.
// Rust 1.101 nutzt auf windows-gnu natives TLS; GNU ld vor 2.44 schreibt eine falsche
// HIGHLOW-Relokation in die TLS-Zugriffsinstruktion, deren Adresse unter ASLR ins Leere zeigt.
// Deshalb wird für windows-gnu mit Rusts gebündeltem LLD gelinkt und mit denselben Prüfungen
// wie die übrigen Windows-Binaries dieses Repositories (tools/check_imports.py, --version).
import { spawnSync } from 'node:child_process';
import { copyFileSync, existsSync, mkdirSync, statSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const repo = join(root, '..');
const windows = process.platform === 'win32';
const target = process.env.KING_CLIENT_TARGET ?? (windows ? 'x86_64-pc-windows-msvc' : 'x86_64-pc-windows-gnu');

function rustcOutput(args) {
  const result = spawnSync('rustc', args, { encoding: 'utf8' });
  if (result.error) {
    console.error(`king-client: cannot run rustc: ${result.error.message}`);
    process.exit(1);
  }
  if (result.status !== 0) {
    console.error(`king-client: rustc ${args.join(' ')} failed:\n${result.stderr ?? ''}`);
    process.exit(1);
  }
  return result.stdout ?? '';
}

function targetRustFlags(existing) {
  const flags = [];
  if (target.endsWith('-windows-msvc') && !existing.includes('+crt-static')) {
    // Statisch gelinkte CRT: kein VC++-Redistributable auf dem Spieler-PC nötig.
    flags.push('-C', 'target-feature=+crt-static');
  }
  if (target.endsWith('-windows-gnu')) {
    const sysroot = rustcOutput(['--print', 'sysroot']).trim();
    const host = /^host:\s*(.+)$/m.exec(rustcOutput(['-vV']))?.[1]?.trim();
    const gccLd = host ? join(sysroot, 'lib', 'rustlib', host, 'bin', 'gcc-ld') : '';
    if (!gccLd || !existsSync(join(gccLd, 'ld.lld'))) {
      console.error(
        'king-client: Rusts gebündeltes LLD fehlt; ein windows-gnu-Build mit GNU ld < 2.44 ' +
          'stürzt auf Windows mit 0xC0000005 ab. Installiere die rust-lld-Komponente oder baue auf Windows (MSVC).',
      );
      process.exit(1);
    }
    flags.push('-C', 'link-arg=-fuse-ld=lld', '-C', `link-arg=-B${gccLd}`);
  }
  return flags;
}

function run(command, args, env = process.env) {
  const result = spawnSync(command, args, { cwd: repo, stdio: 'inherit', env });
  if (result.error) {
    console.error(`king-client: cannot run ${command}: ${result.error.message}`);
    process.exit(1);
  }
  if (result.status !== 0) process.exit(result.status ?? 1);
}

const existingFlags = (process.env.RUSTFLAGS ?? '').trim();
const rustFlags = [...(existingFlags ? existingFlags.split(/\s+/) : []), ...targetRustFlags(existingFlags)];
const buildEnv = { ...process.env, CARGO_ENCODED_RUSTFLAGS: rustFlags.join('\x1f') };
delete buildEnv.RUSTFLAGS;

console.log(`king-client: building the resource preparer for ${target}`);
run('cargo', ['build', '--locked', '--profile', 'fast', '-p', 'horizon-prepare', '--bin', 'horizon-prepare', '--target', target], buildEnv);
const built = join(repo, 'target', target, 'fast', 'horizon-prepare.exe');
if (!existsSync(built)) {
  console.error(`king-client: cargo wrote no ${built}`);
  process.exit(1);
}

// Die DLL-Prüfung, die auch CI für jede Windows-Binary fährt: keine Bibliothek, die Windows
// nicht selbst mitbringt.
if (existsSync(join(repo, 'tools', 'check_imports.py'))) {
  const python = process.env.PYTHON ?? (windows ? 'python' : 'python3');
  run(python, [join('tools', 'check_imports.py'), built]);
}

// Ein gebautes Binary, das hier nicht läuft, wird nicht mitgeliefert: --version startet kein Java
// und öffnet keine Datei.
if (windows) {
  const checked = spawnSync(built, ['--version'], { encoding: 'utf8', timeout: 30_000 });
  if (checked.status !== 0 || !`${checked.stdout ?? ''}`.includes('horizon-prepare')) {
    console.error(
      `king-client: the built preparer does not run (exit ${checked.status ?? 'null'}): ` +
        `${(checked.stderr ?? '').trim() || 'no output'}`,
    );
    process.exit(1);
  }
}

const resources = join(root, 'resources');
mkdirSync(resources, { recursive: true });
const staged = join(resources, 'horizon-prepare.exe');
copyFileSync(built, staged);
console.log(`king-client: staged ${staged} (${statSync(staged).size} bytes)`);
