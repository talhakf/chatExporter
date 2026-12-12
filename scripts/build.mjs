// Builds the plugin and the file writer it loads into dist/.
//
//   node scripts/build.mjs                 both, for this computer
//   node scripts/build.mjs --try <home>    also puts the file writer where Sunbird looks for it,
//                                          so a build that was never released can save files
//   node scripts/build.mjs --writers <dir> the plugin alone, for file writers built elsewhere
//
// Needs `plugin-pack` from Sunbird's repository and `wasm-opt` from binaryen. Both can be named
// through PLUGIN_PACK and WASM_OPT when they aren't on PATH.
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { copyFileSync, existsSync, mkdirSync, readFileSync, readdirSync } from 'node:fs';
import { join, resolve } from 'node:path';

const root = resolve(import.meta.dirname, '..');
const dist = join(root, 'dist');
const option = name => {
  const at = process.argv.indexOf(name);
  return at < 0 ? undefined : process.argv[at + 1] ?? fail(`${name} needs a folder`);
};
const fail = text => { console.error(text); process.exit(1); };
const run = (program, args, env = {}) =>
  execFileSync(program, args, { cwd: root, stdio: 'inherit', env: { ...process.env, ...env } });

mkdirSync(dist, { recursive: true });
let writers = option('--writers');
if (!writers) {
  run('cargo', ['build', '--release', '-p', 'file-writer']);
  const arch = { x64: 'x86_64', arm64: 'aarch64' }[process.arch];
  const [built, name] = {
    win32: ['file_writer.dll', `file-writer-windows-${arch}.dll`],
    linux: ['libfile_writer.so', `file-writer-linux-${arch}.so`],
    darwin: ['libfile_writer.dylib', 'file-writer-macos.dylib'],
  }[process.platform] ?? fail(`no file writer for ${process.platform}`);
  copyFileSync(join(root, 'target/release', built), join(dist, name));
  writers = dist;
}

// The plugin names the exact files it may load: FILE_WRITER_WINDOWS_X86_64=<sha256>
const hashes = {};
for (const file of readdirSync(writers).filter(file => /^file-writer-.+\.(dll|so|dylib)$/.test(file))) {
  const sha256 = createHash('sha256').update(readFileSync(join(writers, file))).digest('hex');
  hashes[file.replace(/\.\w+$/, '').replaceAll('-', '_').toUpperCase()] = sha256;
  const home = option('--try');
  if (home) {
    const folder = join(home, 'native');
    const to = join(folder, sha256 + file.slice(file.lastIndexOf('.')));
    mkdirSync(folder, { recursive: true });
    if (!existsSync(to)) copyFileSync(join(writers, file), to);
  }
  console.log(`${sha256}  ${file}`);
}
run(process.env.PLUGIN_PACK ?? 'plugin-pack', [join(root, 'chat-exporter'), '--out', dist], hashes);
