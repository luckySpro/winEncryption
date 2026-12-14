"""汇总发布产物，生成 latest.json、latest-keygen.json 与 policy.json。

用法：python3 scripts/release-manifest.py <版本> <产物目录> <下载地址前缀> <最低版本>
产物目录中的文件名由 release.yml 统一命名，updater 签名文件为同名 .sig。"""
import datetime, json, pathlib, sys
sys.stdout.reconfigure(encoding='utf-8')

ver, d, base, minimum = sys.argv[1], pathlib.Path(sys.argv[2]), sys.argv[3].rstrip('/'), sys.argv[4]
now = datetime.datetime.now(datetime.timezone.utc).strftime('%Y-%m-%dT%H:%M:%SZ')
notes = (d / 'notes.txt').read_text(encoding='utf-8').strip() if (d / 'notes.txt').exists() else f'云图SealBox {ver}'

def sig(name):
    p = d / (name + '.sig')
    return p.read_text().strip() if p.exists() else None

def manifest(prefix):
    plats = {}
    for key, name in [
        ('windows-x86_64', f'{prefix}_{ver}_windows_x64-setup.exe'),
        ('darwin-aarch64', f'{prefix}_{ver}_macos_universal.app.tar.gz'),
        ('darwin-x86_64', f'{prefix}_{ver}_macos_universal.app.tar.gz'),
        ('linux-x86_64', f'{prefix}_{ver}_linux_amd64.AppImage'),
    ]:
        s = sig(name)
        if s and (d / name).exists():
            plats[key] = {'signature': s, 'url': f'{base}/{name}'}
    return {'version': ver, 'notes': notes, 'pub_date': now, 'platforms': plats}

for prefix, out in [('YuntuSealBox', 'latest.json'), ('YuntuSealBox-Keygen', 'latest-keygen.json')]:
    m = manifest(prefix)
    (d / out).write_text(json.dumps(m, ensure_ascii=False, indent=2), encoding='utf-8')
    print(out, sorted(m['platforms']))
policy = {'version': ver, 'minimum': minimum, 'notes': notes, 'pub_date': now}
(d / 'policy.json').write_text(json.dumps(policy, ensure_ascii=False), encoding='utf-8')
print('policy.json', policy)
