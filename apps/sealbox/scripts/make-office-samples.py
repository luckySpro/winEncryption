"""生成演示用 Office/TIFF 样例（截图与预览测试用）：python3 make-office-samples.py <输出目录>"""
import sys, pathlib
from docx import Document
from docx.shared import Pt, RGBColor
from pptx import Presentation
from pptx.util import Inches, Pt as PPt
from pptx.dml.color import RGBColor as PRGB
from openpyxl import Workbook
from openpyxl.styles import Font, PatternFill, Alignment
from PIL import Image, ImageDraw

out = pathlib.Path(sys.argv[1]); out.mkdir(parents=True, exist_ok=True)

d = Document()
d.add_heading('华东二期 3# 泵站 施工说明', 0)
d.add_paragraph('本说明适用于二期工程 3# 泵站土建与安装部分，与施工图配套使用。')
d.add_heading('1. 工程概况', 1)
p = d.add_paragraph('设计规模 '); r = p.add_run('12 万 m³/d'); r.bold = True; p.add_run('，近期 8 万 m³/d。')
d.add_heading('2. 主要材料', 1)
t = d.add_table(rows=1, cols=3); t.style = 'Light Grid Accent 1'
for i, h in enumerate(['名称', '规格', '数量']): t.rows[0].cells[i].text = h
for row in [('潜水泵', 'Q=1500 m³/h', '4 台'), ('闸门', 'DN1200', '6 套'), ('电缆', 'YJV-0.6/1kV 3×185', '1200 m')]:
    c = t.add_row().cells
    for i, v in enumerate(row): c[i].text = v
d.add_heading('3. 注意事项', 1)
for s in ['基坑开挖前完成降水，水位降至坑底以下 0.5 m。', '混凝土强度达到设计值 75% 后方可拆模。', '所有预埋件须经监理验收。']:
    d.add_paragraph(s, style='List Bullet')
d.save(out / '施工说明.docx')

wb = Workbook(); ws = wb.active; ws.title = '工程量清单'
ws.merge_cells('A1:E1'); ws['A1'] = '华东二期 · 工程量清单'; ws['A1'].font = Font(bold=True, size=14); ws['A1'].alignment = Alignment(horizontal='center')
hdr = ['序号', '项目', '单位', '数量', '合价（万元）']
for i, h in enumerate(hdr, 1):
    c = ws.cell(row=2, column=i, value=h); c.font = Font(bold=True, color='FFFFFF'); c.fill = PatternFill('solid', fgColor='2E5D4A')
rows = [('土方开挖', 'm³', 18500, 92.5), ('C30 混凝土', 'm³', 4200, 268.8), ('钢筋', 't', 520, 249.6), ('潜水泵安装', '台', 4, 36.0), ('电缆敷设', 'm', 1200, 18.2)]
for n, (a, b, q, v) in enumerate(rows, 1):
    ws.append([n, a, b, q, v])
ws.append(['', '合计', '', '', '=SUM(E3:E7)'])
ws['E8'].font = Font(bold=True)
for col, w in zip('ABCDE', [6, 18, 8, 10, 14]): ws.column_dimensions[col].width = w
ws2 = wb.create_sheet('进度'); ws2.append(['月份', '计划 %', '实际 %'])
for m, a, b in [('10 月', 20, 18), ('11 月', 45, 41), ('12 月', 70, 66)]: ws2.append([m, a, b])
wb.save(out / '工程量清单.xlsx')

pr = Presentation(); pr.slide_width = Inches(13.333); pr.slide_height = Inches(7.5)
s = pr.slides.add_slide(pr.slide_layouts[0]); s.shapes.title.text = '华东二期 交付汇报'; s.placeholders[1].text = '设计院 · 2026 年 12 月'
s = pr.slides.add_slide(pr.slide_layouts[1]); s.shapes.title.text = '进展概况'
tf = s.placeholders[1].text_frame; tf.text = '土建完成 66%'
for x in ['设备采购：潜水泵 4 台已到场', '电气安装：12 月下旬开始', '计划 2027 年 3 月通水']:
    tf.add_paragraph().text = x
s = pr.slides.add_slide(pr.slide_layouts[5]); s.shapes.title.text = '关键指标'
for i, (k, v) in enumerate([('设计规模', '12 万 m³/d'), ('总投资', '6.65 亿元'), ('工期', '18 个月')]):
    b = s.shapes.add_shape(1, Inches(0.8 + i * 4.1), Inches(2.4), Inches(3.6), Inches(2.4))
    b.fill.solid(); b.fill.fore_color.rgb = PRGB(0x2E, 0x5D, 0x4A); b.line.fill.background()
    tf = b.text_frame; tf.text = v; tf.paragraphs[0].runs[0].font.size = PPt(32); tf.paragraphs[0].runs[0].font.bold = True
    p = tf.add_paragraph(); p.text = k; p.runs[0].font.size = PPt(16)
pr.save(out / '交付汇报.pptx')

frames = []
for i, col in enumerate([(46, 93, 74), (42, 71, 95)]):
    im = Image.new('RGB', (800, 560), (248, 244, 237)); dr = ImageDraw.Draw(im)
    dr.rectangle([40, 40, 760, 520], outline=col, width=6)
    for k in range(8): dr.line([80, 100 + k * 50, 720, 100 + k * 50], fill=col, width=2)
    dr.rectangle([300, 200, 500, 360], fill=col)
    frames.append(im)
frames[0].save(out / '扫描图纸.tif', save_all=True, append_images=frames[1:], compression='tiff_lzw')

(out / '设备清单.csv').write_text('编号,名称,规格,数量,备注\nP-01,潜水泵,"Q=1500 m³/h, H=18 m",4,一用一备×2\nV-01,闸门,DN1200,6,\nC-01,电缆,YJV 3×185,1200 m,"含 ""接头"""\n', encoding='utf-8')
print('ok', sorted(x.name for x in out.iterdir()))
