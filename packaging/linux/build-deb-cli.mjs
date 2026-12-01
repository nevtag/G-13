import { buildDeb } from './build-deb.mjs';
import { fileURLToPath } from 'node:url';
import path from 'node:path';
const root = fileURLToPath(new URL('../../',import.meta.url));
const binary = process.argv[2] || path.join(process.env.CARGO_TARGET_DIR || path.join(root,'target'),'x86_64-unknown-linux-gnu/release/g13-driver');
const output = process.argv[3] || path.join(root,'dist');
console.log(JSON.stringify(await buildDeb(root,binary,output,process.env.SOURCE_DATE_EPOCH ? Number(process.env.SOURCE_DATE_EPOCH) : undefined),null,2));
