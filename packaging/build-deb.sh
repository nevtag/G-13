#!/bin/sh
# Native Debian/Ubuntu amd64 build. Does not install or start the application.
set -eu
root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
cd "$root"
[ "$(dpkg --print-architecture)" = amd64 ] || { echo 'This package targets amd64.' >&2; exit 1; }
cargo build --release --locked
version=$(tr -d '\r\n' < version.txt)
stage=$(mktemp -d "$root/target/deb-stage.XXXXXX")
trap 'case "$stage" in "$root"/target/deb-stage.*) rm -rf -- "$stage" ;; esac' EXIT HUP INT TERM
python3 - "$root" "$root/target/release/g13-driver" "$stage" <<'PY'
import hashlib, json, pathlib, shutil, sys
root, binary, stage = map(pathlib.Path, sys.argv[1:])
version = (root / 'version.txt').read_text().strip()
md5, size = [], 0
for source, destination, mode in json.loads((root / 'packaging/linux/files.json').read_text()):
    src = binary if source == '@BINARY@' else root / source
    dest = stage / destination
    dest.parent.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(src, dest)
    dest.chmod(int(mode, 8))
    contents = dest.read_bytes()
    size += len(contents)
    md5.append(hashlib.md5(contents).hexdigest() + '  ' + destination + '\n')
meta = stage / 'DEBIAN'
meta.mkdir()
control = (root / 'packaging/linux/control.in').read_text().replace('@VERSION@', version).replace('@SIZE@', str((size + 1023) // 1024))
(meta / 'control').write_text(control)
(meta / 'md5sums').write_text(''.join(md5))
for name in ('postinst', 'postrm'):
    (meta / name).write_text((root / 'packaging/linux' / name).read_text())
    (meta / name).chmod(0o755)
PY
mkdir -p "$root/dist"
package="$root/dist/g13-control_${version}-1_amd64.deb"
dpkg-deb --root-owner-group -Zgzip --build "$stage" "$package"
(cd "$root/dist" && sha256sum "$(basename "$package")" > "$(basename "$package").sha256")
printf 'Paket erstellt: %s\n' "$package"
