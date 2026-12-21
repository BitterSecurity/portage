"""Package the installed binary, then smoke-test an isolated fresh extraction."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import tomllib
import zipfile


def qualify(exe, version):
    result = subprocess.run([exe, 'doctor'], check=True, capture_output=True,
                            env={**os.environ, 'PATH': str(exe.parent)})
    report = json.loads(result.stdout)
    if (report['status'] != 'pass' or report['version'] != version or
            report['package'] != 'portage' or not report['checks'] or
            any(check['status'] != 'pass' for check in report['checks'])):
        raise SystemExit('Installed executable failed diagnostics')
    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--output', required=True, type=Path)
    parser.add_argument('--offline', action='store_true')
    args = parser.parse_args()
    version = tomllib.loads(Path('Cargo.toml').read_text())['package']['version']
    name = 'portage.exe' if os.name == 'nt' else 'portage'
    args.output.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix='portage install ') as tmp:
        root = Path(tmp)
        cmd = ['cargo', 'install', '--locked', '--path', '.', '--root', tmp]
        if args.offline:
            cmd.append('--offline')
        subprocess.run(cmd, check=True)
        exe = root / 'bin' / name
        report = qualify(exe, version)
        archive = args.output / f"portage-{version}-{report['os']}-{report['architecture']}.zip"
        with zipfile.ZipFile(archive, 'x', compression=zipfile.ZIP_DEFLATED) as package:
            for path in (exe, Path('LICENSE-APACHE'), Path('LICENSE-MIT'), Path('README.md')):
                package.write(path, path.name)
        subprocess.run(['cargo', 'uninstall', '--root', tmp, 'portage'], check=True)
        if exe.exists():
            raise SystemExit('Uninstall left a binary behind')
        restored = root / 'unpacked' / name
        with zipfile.ZipFile(archive) as package:
            if package.testzip() is not None:
                raise SystemExit('Corrupt archive')
            restored.parent.mkdir()
            with package.open(name) as source, restored.open('xb') as target:
                shutil.copyfileobj(source, target)
        restored.chmod(0o755)
        if qualify(restored, version) != report:
            raise SystemExit('Extracted executable differs from installation')
        with archive.open('rb') as source:
            print(hashlib.file_digest(source, 'sha256').hexdigest(), archive.name)


if __name__ == '__main__':
    main()
