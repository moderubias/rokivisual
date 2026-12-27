"""Bundle example code and actual chart output as one offline HTML file."""
from pathlib import Path
import json
import sys
import xml.etree.ElementTree as ET

directory = Path(sys.argv[1])
labels = [
    ('gallery', 'Введение', 'Линии, точки, столбцы, матрица Kernix и граф Nodix.'),
    ('research', 'Исследование', 'Две оси Y, интервалы ошибок, логарифмическая шкала и собственный слой.'),
    ('market', 'Финансовые ряды', 'Свечи, объём и индикаторы на общей временной оси. Данные синтетические.'),
    ('statistics', 'Статистика', 'Плотность, регрессия, распределение выборки и стандартная ошибка.'),
    ('facets', 'Группы и панели', 'Поля Rust-структуры задают координаты, цвет и разбиение на панели.'),
    ('relationships', 'Зависимости', 'Двумерная KDE, шестиугольные ячейки, маргинальные распределения и остатки.'),
    ('fields', 'Поля и 3D', 'Изолинии, линии тока, поверхность и пространственная траектория.'),
    ('matrices', 'Матрицы', 'Иерархическая кластеризация и растровое поле из тензора Kernix.'),
    ('custom', 'Другие диаграммы', 'Полярные координаты, сравнение профилей, доли и изменения итога.'),
    ('wave', 'Анимация', 'Управление кадрами и формулы LaTeX. Включены функции math и gif.'),
]
figures = []
for name, title, caption in labels:
    source = Path('examples', name + '.rs').read_text(encoding='utf-8')
    doc = (directory / (name + '.html')).read_text(encoding='utf-8')
    root = ET.parse(directory / (name + '.svg')).getroot()
    if not root.tag.endswith('svg') or not root.findall('.//{http://www.w3.org/2000/svg}path'):
        raise ValueError(f'Incomplete SVG for {name}')
    figures.append(dict(name=name, title=title, caption=caption, source=source, doc=doc,
                        width=int(root.attrib['width']), height=int(root.attrib['height'])))
data = json.dumps(figures, ensure_ascii=False, separators=(',', ':')).replace('<', r'\u003c')
template = Path('ci/gallery.template.html').read_text(encoding='utf-8')
target = Path('docs/gallery.html')
target.parent.mkdir(exist_ok=True)
target.write_text(template.replace('/*FIGURES*/', data), encoding='utf-8')
print(f'{target} contains {len(figures)} offline examples')
