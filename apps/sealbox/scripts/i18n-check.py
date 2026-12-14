"""检查界面文案的翻译是否齐全：python3 scripts/i18n-check.py（CI 中运行，缺失即失败）。

简体中文原文就是键。扫描 src 中 t('…') 的调用和类型名，确认繁中、英文、日文三个语言包都有对应条目，
并检查 {占位符} 一致。"""
import json, pathlib, re, sys

src = pathlib.Path(__file__).resolve().parent.parent / 'src'
keys = set()
for p in [*src.rglob('*.vue'), *src.rglob('*.ts')]:
    for m in re.finditer(r"(?<![\w.])t\('((?:[^'\\]|\\.)*)'", p.read_text(encoding='utf-8')):
        keys.add(m.group(1))
fmt = (src / 'lib/format.ts').read_text(encoding='utf-8')
keys |= set(re.findall(r"'([^']*)'", re.search(r'KIND_LABEL[^{]*\{(.*?)\n\}', fmt, re.S).group(1)))
for p in src.rglob('*.vue'):  # 模板里 t(变量) 用到的静态表
    for m in re.finditer(r"\[\d+, '([^']+)'\]", p.read_text(encoding='utf-8')):
        keys.add(m.group(1))
keys = {k for k in keys if re.search('[一-鿿]', k)}
bad = 0
for loc in ['zh-TW', 'en', 'ja']:
    table = json.loads((src / 'locales' / f'{loc}.json').read_text(encoding='utf-8'))
    for k in sorted(keys):
        if k not in table:
            print(f'{loc}: 缺少翻译「{k}」'); bad += 1
        elif set(re.findall(r'\{\w+\}', k)) != set(re.findall(r'\{\w+\}', table[k])):
            print(f'{loc}: 占位符不一致「{k}」'); bad += 1
print(f'{len(keys)} 条文案，{bad} 处问题')
sys.exit(1 if bad else 0)
