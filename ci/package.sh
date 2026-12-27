#!/usr/bin/env bash
# Build the packaged sources using Cargo's local workspace registry.
set -euo pipefail
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-2}"
export CARGO_PROFILE_DEV_DEBUG="${CARGO_PROFILE_DEV_DEBUG:-0}"
cd "$(dirname "$0")/.."
target_dir=$(cargo metadata --locked --no-deps --format-version 1 | python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')
python3 - "$target_dir" <<'PY'
from pathlib import Path
import json
import sys
import shutil
import tempfile
import subprocess
import tarfile
import tomllib

# Cargo caches the sources of a local registry by its path, name and version.
# A fresh registry prevents an earlier build of the same version from leaking in.
target = Path(sys.argv[1])
target.mkdir(parents=True, exist_ok=True)
tmp = tempfile.TemporaryDirectory(prefix='package-check-', dir=target)
build = Path(tmp.name)
subprocess.run(['cargo', 'package', '--locked', '--workspace', '--allow-dirty',
                '--target-dir', str(build)], check=True)
workspace = tomllib.loads(Path('Cargo.toml').read_text())['workspace']
for directory in [Path('.'), *sorted(Path('crates').glob('*/Cargo.toml'))]:
    if directory.is_file():
        directory = directory.parent
    manifest = tomllib.loads((directory / 'Cargo.toml').read_text())
    name = manifest['package']['name']
    stem = f"{name}-{workspace['package']['version']}"
    with tarfile.open(build / 'package' / (stem + '.crate')) as archive:
        paths = {str(Path(p).relative_to(stem)) for p in archive.getnames()}
        expected = {'README.md', 'LICENSE', 'LICENSES/MIT.txt', 'LICENSES/Apache-2.0.txt', 'KIYOSHIMA.json', 'src/lib.rs'}
        if name == 'rokivisual':
            expected.update({'docs/README-LICENSING.md', 'docs/README.ru.md', 'docs/guide.md'})
            expected.update('docs/assets/' + file for file in (
                'rokivisual.svg', 'signal.svg', 'market.png', 'fields.png', 'statistics.png', 'custom.png'
            ))
        if name == 'rokivisual-render':
            expected.update({'src/animation.js', 'src/viewer.js', 'src/viewer.css'})
        if not paths.issuperset(expected):
            sys.exit(f'{name} missing {expected - paths}')
        if any(Path(p).parts[0] in {'.serena','.git','target','.local'} for p in paths):
            sys.exit(f'{name} contains local metadata')
        passport = json.load(archive.extractfile(f'{stem}/KIYOSHIMA.json'))
        if passport['profile'] != 'open' or passport['project']['name'] != name:
            sys.exit(f'Unexpected license profile for {name}')
        for src in (directory / 'src').rglob('*'):
            if src.is_file():
                relative = src.relative_to(directory)
                if archive.extractfile(f'{stem}/{relative}').read() != src.read_bytes():
                    sys.exit(f'{name} contains outdated {relative}')
        print(f'{name}: {len(paths)} files, Open passport included')
packages = target / 'package'
packages.mkdir(exist_ok=True)
for path in (build / 'package').glob('*.crate'):
    shutil.copy2(path, packages / path.name)
tmp.cleanup()
PY
