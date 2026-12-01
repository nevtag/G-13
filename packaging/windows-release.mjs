import { createHash, randomUUID } from 'node:crypto';
import { mkdir, readFile, rename, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('../', import.meta.url));
const dist = join(root, 'dist');
const digest = data => createHash('sha256').update(data).digest('hex');
async function publish(relative, data) {
  const target = join(dist, relative);
  const staged = target + '.' + randomUUID() + '.tmp';
  await writeFile(staged, data, { flag: 'wx' });
  await rename(staged, target);
}
const [exe, setup, versionFile] = await Promise.all([
  readFile(join(process.env.CARGO_TARGET_DIR || join(root, 'target'), 'release/g13-driver.exe')),
  readFile(join(dist, 'Setup.exe')),
  readFile(join(root, 'version.txt'), 'utf8'),
]);
const sha256 = digest(setup);
await mkdir(join(dist, 'windows'), { recursive: true });
await publish('windows/g13-driver.exe', exe);
await publish('Setup.exe.sha256', sha256 + '  Setup.exe\n');
await publish('build-info.json', JSON.stringify({
  application: 'G13 Control',
  version: versionFile.trim(),
  builtAt: new Date().toISOString(),
  file: 'Setup.exe',
  bytes: setup.length,
  sha256,
  executableSha256: digest(exe),
}, null, 2) + '\n');
