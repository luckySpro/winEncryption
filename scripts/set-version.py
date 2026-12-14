"""统一设置版本号：python3 scripts/set-version.py 0.2.0（Cargo 工作区、两个 tauri.conf.json、前端 package.json）。"""
import json, pathlib, re, sys
sys.stdout.reconfigure(encoding='utf-8')

v = sys.argv[1].lstrip('v')
if not re.fullmatch(r'\d+\.\d+\.\d+', v):
    sys.exit(f'版本号格式应为 X.Y.Z：{v}')
root = pathlib.Path(__file__).resolve().parent.parent
cargo = root / 'Cargo.toml'
s = cargo.read_text(encoding='utf-8')
s, n = re.subn(r'(\[workspace\.package\]\s*\nversion = )"[^"]+"', rf'\g<1>"{v}"', s)
assert n == 1, '找不到 workspace.package.version'
cargo.write_text(s, encoding='utf-8')
for p in ['apps/sealbox/src-tauri/tauri.conf.json', 'apps/keygen/src-tauri/tauri.conf.json', 'apps/sealbox/package.json']:
    f = root / p
    d = json.loads(f.read_text(encoding='utf-8'))
    d['version'] = v
    f.write_text(json.dumps(d, ensure_ascii=False, indent=2) + '\n', encoding='utf-8')
print('版本号已设为', v)
