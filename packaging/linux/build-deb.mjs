// Dependency-free Debian 2.0 package writer, also usable on a Windows build host.
// Payload paths/modes are shared with the native dpkg-deb build script.
import fs from 'node:fs/promises';
import path from 'node:path';
import { createHash } from 'node:crypto';
import { gzipSync } from 'node:zlib';

function tar(entries, epoch) {
  const chunks = [];
  for (const { name, bytes = Buffer.alloc(0), mode, directory = false } of entries) {
    if (Buffer.byteLength(name) > 99 || name.startsWith('/') || name.split('/').includes('..')) {
      throw new Error(`Unsafe or too long archive path: ${name}`);
    }
    const header = Buffer.alloc(512);
    header.write(name, 0, 100, 'utf8');
    const octal = (value, offset, length) => header.write(value.toString(8).padStart(length - 1, '0') + '\0', offset, length, 'ascii');
    octal(mode,100,8); octal(0,108,8); octal(0,116,8);
    octal(bytes.length,124,12); octal(epoch,136,12);
    header.fill(32,148,156);
    header[156] = directory ? 53 : 48;
    header.write('ustar\0',257,6,'ascii'); header.write('00',263,2,'ascii');
    header.write('root',265,32,'ascii'); header.write('root',297,32,'ascii');
    const sum = header.reduce((a,b)=>a+b,0);
    header.write(sum.toString(8).padStart(6,'0')+'\0 ',148,8,'ascii');
    chunks.push(header,bytes,Buffer.alloc((512-bytes.length%512)%512));
  }
  chunks.push(Buffer.alloc(1024));
  return gzipSync(Buffer.concat(chunks),{level:9});
}
function ar(name, bytes, epoch) {
  const header = (name+'/').padEnd(16) + String(epoch).padEnd(12) + '0'.padEnd(6) +
    '0'.padEnd(6) + '100644'.padEnd(8) + String(bytes.length).padEnd(10) + '`\n';
  if (header.length !== 60) throw new Error('Invalid ar header');
  return Buffer.concat([Buffer.from(header,'ascii'),bytes,bytes.length%2 ? Buffer.from('\n') : Buffer.alloc(0)]);
}

export async function buildDeb(root, binary, outputDirectory, epoch = Math.floor(Date.now()/1000)) {
  const version = (await fs.readFile(path.join(root,'version.txt'),'utf8')).trim();
  if (!/^\d+\.\d+\.\d+$/.test(version)) throw new Error('Invalid package version');
  const executable = await fs.readFile(binary);
  if (executable.subarray(0,4).toString('hex') !== '7f454c46' || executable[4] !== 2 || executable.readUInt16LE(18) !== 62) {
    throw new Error('Expected an ELF64 x86-64 Linux executable');
  }
  const manifest = JSON.parse(await fs.readFile(path.join(root,'packaging/linux/files.json'),'utf8'));
  const files = [];
  for (const [source,name,mode] of manifest) {
    files.push({name, mode:parseInt(mode,8), bytes:source === '@BINARY@' ? executable : await fs.readFile(path.join(root,source))});
  }
  const dirs = new Set();
  for (const file of files) {
    let dir = path.posix.dirname(file.name);
    while (dir !== '.') { dirs.add(dir+'/'); dir=path.posix.dirname(dir); }
  }
  const data = tar([...Array.from(dirs).sort().map(name=>({name,mode:0o755,directory:true})),...files],epoch);
  const control = (await fs.readFile(path.join(root,'packaging/linux/control.in'),'utf8'))
    .replaceAll('@VERSION@',version).replaceAll('@SIZE@',String(Math.ceil(files.reduce((n,f)=>n+f.bytes.length,0)/1024)));
  const md5sums = files.map(f=>`${createHash('md5').update(f.bytes).digest('hex')}  ${f.name}\n`).join('');
  const metadata = [{name:'control',bytes:Buffer.from(control),mode:0o644},{name:'md5sums',bytes:Buffer.from(md5sums),mode:0o644}];
  for (const name of ['postinst','postrm']) {
    const content = (await fs.readFile(path.join(root,'packaging/linux',name),'utf8')).replaceAll('\r\n','\n');
    metadata.push({name,bytes:Buffer.from(content),mode:0o755});
  }
  const deb = Buffer.concat([Buffer.from('!<arch>\n'),ar('debian-binary',Buffer.from('2.0\n'),epoch),ar('control.tar.gz',tar(metadata,epoch),epoch),ar('data.tar.gz',data,epoch)]);
  await fs.mkdir(outputDirectory,{recursive:true});
  const file = path.join(outputDirectory,`g13-control_${version}-1_amd64.deb`);
  await fs.writeFile(file,deb);
  const sha256 = createHash('sha256').update(deb).digest('hex');
  await fs.writeFile(file+'.sha256',`${sha256}  ${path.basename(file)}\n`);
  return {file,version,bytes:deb.length,sha256,executableSha256:createHash('sha256').update(executable).digest('hex'),control};
}
