# Карта возможностей

Для сопоставления задач использованы [каталог типов графиков Matplotlib](https://matplotlib.org/stable/plot_types/index.html) и [справочник Seaborn](https://seaborn.pydata.org/api.html). В таблице приведены точки входа Rokivisual для знакомых задач. Названия аргументов, статистические настройки и визуальные значения по умолчанию у библиотек различаются.

| Задача | Rokivisual | Пример или проверка |
| --- | --- | --- |
| Линии, точки, пузырьки | `plot`, `line`, `scatter`, `bubble`, `colored_scatter` | [Галерея](../examples/gallery.rs) |
| Ошибки, полосы и ориентиры | `errorbar`, `interval`, `fill_between`, `hline`, `vline`, `hspan`, `vspan` | [Измерения](../examples/research.rs) |
| Ступени, импульсы и события | `step`, `stairs`, `stem`, `eventplot`, `timeline` | [Тесты диаграмм](../tests/special.rs) |
| Категории | `bars`, `barh`, `bar_groups`, `grouped_bars`, `stacked_bars`, `countplot`, `waterfall`, `stackplot`, `area` | [Пример](../examples/custom.rs) |
| Радиальные данные | `polar`, `polar_scatter`, `polar_bars`, `radar`, `pie`, `donut` | [Пример](../examples/custom.rs) |
| Распределения | `hist`, `histogram`, `ecdf`, `kde`, `rug`, `boxplot`, `boxenplot`, `violinplot`, `swarmplot`, `stripplot` | [Статистика](../examples/statistics.rs) |
| Парные наблюдения | `hist2d`, `hexbin`, `kde2d`, `jointplot`, `pairplot`, `corrplot` | [Зависимости](../examples/relationships.rs) |
| Оценки по группам | `barplot`, `pointplot`, `records().estimate()` | [Численные проверки](../crates/stats/tests/numeric.rs) |
| Модели | `regplot`, `residplot`, `fit`, `stats::polyfit`, `regression_band` | [Регрессия по группам](../examples/facets.rs) |
| Разбиение по категориям | `records`, `hue`, `style`, `size`, `facet`, `share_x`, `share_y` | [Группы](../examples/facets.rs) |
| Матрицы и изображения | `heatmap`, `clustermap`, `plot_columns`, `imshow`, `rgba` | [Матрицы](../examples/matrices.rs) |
| Скалярные и векторные поля | `pcolormesh`, `contour`, `contourf`, `quiver`, `barbs`, `streamplot` | [Поля](../examples/fields.rs) |
| Нерегулярная сетка | `Mesh::new`, `Mesh::delaunay`, `triplot`, `tripcolor`, те же `contour`, `contourf` и `surface` | [Геометрия](../crates/science/tests/geometry.rs) |
| Пространственные данные | `plot3d`, `scatter3d`, `fill_between3d`, `stem3d`, `bar3d`, `quiver3d`, `surface`, `wireframe`, `voxels` | [Пространственные сцены](../tests/special.rs) |
| Графы Nodix | `network`, круг, силовая раскладка, свои координаты, цвета и подписи | [Базовая галерея](../examples/gallery.rs) |
| Финансовые ряды | `candlestick`, `ohlc`, `volume`, `market`, `finance` | [Рынок](../examples/market.rs) |
| Большие линии | Отсечение окна X и опциональный LTTB | [Воспроизводимый замер](../examples/large_series.rs) |
| Формулы и анимация | `x_math`, `y_math`, `formula`, `animation`, проигрыватель HTML и GIF | [Волна](../examples/wave.rs) |
| Свои слои и форматы | `Layer`, `PlotArea`, `Draw`, `Canvas`, `Scene`, `Backend` | [Собственный слой и вывод](../tests/composition.rs) |

## Границы текущей реализации

- Высокоуровневые методы используют собственную модель данных Rust. Python-код и конфигурационные файлы Matplotlib напрямую не исполняются.
- Координаты имеют тип `f64`. Пределы на логарифмических осях должны быть положительными. Оценка ширины подписей приближённая. Очень длинные подписи могут потребовать увеличения панели, поворота или собственных делений.
- HTML масштабирует готовую SVG-сцену. Новые данные при приближении не подгружаются. Для подробного просмотра исходных данных повторно отрисуйте фигуру с новым `x_range`.
- Проекция 3D ортографическая. Грани сортируются по средней глубине. У взаимно пересекающихся поверхностей возможны ошибки перекрытия. Поворот задаётся через `view` до рендеринга.
- Графы отображают простую смежность. Параллельные дуги схлопываются. Силовая модель рассчитана на небольшие сети.
- Одномерная и двумерная KDE используют гауссовы ядра. В двумерной модели ширины независимы. Границы вероятностных уровней приближённо вычисляются на сетке. Кластеризация хранит квадратичную матрицу расстояний.
- Формулы обрабатываются [latex-rust](https://docs.rs/latex-rust/) как математические выражения. Полный документ TeX и внешние пакеты TeX не поддерживаются.
- Базовые форматы статической графики — SVG, PNG и PDF. Расширенный вывод в JPEG, TIFF, BMP, WebP, EPS, PS, MP4 и WebM показан в [примере экспорта](../examples/export.rs). [resvg](https://docs.rs/resvg/0.45.1/resvg/) растеризует SVG. [svg2pdf](https://docs.rs/svg2pdf/0.13.0/svg2pdf/) сохраняет векторные элементы и встраивает текст. `imshow` встраивает растр. У GIF ограниченная палитра и шаг времени в сотых долях секунды.
- Отдельного графического окна с нативным циклом событий, GPU-рендерера, подключаемых Python-бэкендов и интеграции с ядром ноутбука пока нет.

## Как сравнивать скорость

Запустите `cargo run --release --no-default-features --example large_series`. Пример строит миллион точек и независимо измеряет полную линию, автоматическое упрощение, LTTB с 2400 вершинами и окно в 1001 точку. Время подготовки данных печатается отдельно. Измеряется построение строки SVG без файловой системы и запуска просмотрщика. [Сравнение с Matplotlib и Seaborn](benchmarks.md) запускается через `just compare`.
