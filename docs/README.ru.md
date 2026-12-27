<p align="center">
  <img src="https://raw.githubusercontent.com/moderubias/rokivisual/main/docs/assets/rokivisual.svg" alt="Rokivisual — Data visualization for Rust" width="100%">
</p>

<p align="center">
  <a href="https://crates.io/crates/rokivisual"><img alt="crates.io" src="https://img.shields.io/crates/v/rokivisual?color=087f76&amp;label=crates.io"></a>
  <a href="https://docs.rs/rokivisual"><img alt="API documentation" src="https://docs.rs/rokivisual/badge.svg"></a>
  <a href="https://github.com/moderubias/rokivisual/actions/workflows/ci.yml"><img alt="Rust CI" src="https://github.com/moderubias/rokivisual/actions/workflows/ci.yml/badge.svg?branch=main"></a>
  <a href="https://github.com/moderubias/rokivisual/blob/main/Cargo.toml"><img alt="Rust edition 2024" src="https://img.shields.io/badge/Rust-2024-345269"></a>
  <a href="https://github.com/moderubias/rokivisual/blob/main/docs/README-LICENSING.md"><img alt="Kiyoshima Open License profile" src="https://img.shields.io/badge/Kiyoshima-Open%20License-087f76"></a>
  <a href="https://github.com/moderubias/rokivisual/blob/main/LICENSE"><img alt="MIT or Apache 2.0" src="https://img.shields.io/badge/SPDX-MIT%20or%20Apache--2.0-345269"></a>
</p>

<p align="center">
  <a href="https://docs.rs/rokivisual"><strong>Справочник API</strong></a> ·
  <a href="https://github.com/moderubias/rokivisual/releases/latest/download/rokivisual-gallery.html">Галерея</a> ·
  <a href="https://github.com/moderubias/rokivisual/tree/main/examples">Примеры</a> ·
  <a href="https://github.com/moderubias/rokivisual/blob/main/docs/benchmarks.md">Замеры</a> ·
  <a href="https://github.com/moderubias/rokivisual/releases/latest">Последний выпуск</a> ·
  <a href="https://github.com/moderubias/rokivisual/blob/main/README.md">English</a>
</p>

**Rokivisual** — библиотека графиков на Rust. Начните с массива или итератора, добавьте слои и выберите формат вывода. Каждый график владеет данными. Глобального состояния фигуры нет.

```rust,no_run
use rokivisual::prelude::*;

fn main() -> rokivisual::Result<()> {
    plot([3, 1, 4, 1, 5]).show()
}
```

[Автономная галерея с кодом](https://github.com/moderubias/rokivisual/releases/latest/download/rokivisual-gallery.html) · [Рецепты](guide.md) · [Возможности и ограничения](coverage.md) · [Измерения](benchmarks.md) · [Примеры](../examples/)

Откройте скачанный файл `docs/gallery.html` в браузере. Внутри 10 примеров. Код, SVG, измерение диапазона, управление масштабом и анимация работают без сети.

![Четыре графика, построенные одним вызовом grid](../gallery.svg)

## Подключение

Выполните `cargo add rokivisual` в своём проекте или добавьте зависимость в `Cargo.toml`.

```toml
[dependencies]
rokivisual = "0.1.0"
```

По умолчанию включены статистика, финансы, научная визуализация, растровые изображения, PNG и PDF. Для облегчённой сборки с SVG, HTML, Kernix и Nodix укажите `default-features = false`. Для формул и GIF добавьте `features = ["math", "gif"]`.

## Одна система координат, несколько слоёв

```rust
use rokivisual::prelude::*;

let x = [0., 1., 2., 3., 4.];
let y = [0.02, 0.79, 0.96, 0.10, -0.69];

let chart = curve(0.0..=4.0, f64::sin)
    .label("Модель")
    .errorbar(x, y, [0.08; 5])
    .label("Датчик").marker(Marker::Diamond)
    .hline(0.).color("#718395").dash(Dash::Dotted)
    .title("Сигнал")
    .x_label("Время, с").y_label("Напряжение, В")
    .theme(Theme::paper()).size(880, 480);

let svg = chart.svg()?;
let interactive = chart.html()?;
# assert!(svg.contains("Сигнал") && interactive.contains("Датчик"));
# Ok::<(), rokivisual::Error>(())
```

`.label()`, `.color()`, `.dash()` и `.opacity()` меняют последнюю серию. Подписи осей, заголовок и тема относятся ко всему графику. Для длинных линий используется допуск 0.1 логического пикселя. Вызовите `.simplify(0.)`, чтобы сохранить каждую вершину. Методы вывода заимствуют `&self`, поэтому одну фигуру можно сохранить в нескольких форматах.

| Данные или задача | Вызов |
| --- | --- |
| Значения Y с индексами от нуля | `plot([4, 2, 7])` |
| Пары точек | `plot([(1, 4), (3, 2)])` |
| Две колонки | `line(&x, &y)` или `plot((&x, &y))` |
| Линии из столбцов матрицы | `plot_columns(&matrix).labels(["A", "B"])` |
| Доли и категории | `bars`, `stacked_bars`, `barh`, `waterfall`, `donut`, `radar` |
| Группы и панели | `records(&rows).x(…).y(…).hue(…).facet(2, …).scatter()` |
| Выборки и зависимости | `hist`, `kde`, `ecdf`, `regplot`, `boxplot`, `pairplot`, `clustermap` |
| Котировки | `market(&candles).ema(12).volume().rsi(14).build()` |
| Поля и поверхности | `contourf(&field, 12)`, `streamplot`, `surface`, `scatter3d` |
| Матрицы и сети | `heatmap(&tensor)`, `imshow(&tensor)`, `network(&graph)` |
| Своя геометрия | `chart().custom(bounds, paint)`, `Chart::new(my_drawing)` |

## Несколько графиков

```rust
use rokivisual::{kernix::{matrix, tensor}, nodix::prelude::Graph, prelude::*};

let y = tensor![2.0, 1.0, 4.0]?;
let a = matrix![1.0, 0.3; 0.3, 1.0]?;
let g = Graph::from_edges(3, [(0, 1), (1, 2)])?;

let fig = grid(2)
    .panel(plot(&y).title("Вектор"))
    .panel(scatter([10, 20, 40], &y).title("Измерения"))
    .panel(heatmap(&a).title("Матрица").square(true))
    .panel(network(&g).title("Граф"))
    .gap(12.).size(1080, 720);

let svg = fig.svg()?;
# assert!(svg.contains("Вектор"));
# Ok::<(), Box<dyn std::error::Error>>(())
```

Kernix и Nodix реэкспортированы через `rokivisual::kernix` и `rokivisual::nodix`. Это даёт единый источник типов для построения данных и графиков.

## Вывод

- `.show()?` открывает временный SVG в системной программе. `.explore()?` открывает интерактивный HTML. Оба метода оставляют файл во временной папке.
- `.save("figure.svg")?` выбирает формат по расширению. Также поддерживаются `.html`, `.png` и `.pdf`.
- `.scene()?`, `.svg()?`, `.html()?`, `.png()?`, `.pdf()?` возвращают результат в память. На сервере не требуется графическая сессия.
- `.inches(6., 4.).dpi(300.)` задаёт физический размер и плотность PNG. Размер PDF определяется векторным холстом.
- `raster` добавляет JPEG, TIFF, BMP и WebP. Для PS и EPS включите `postscript` и установите `pdftops`. Для MP4 и WebM нужны `video` и FFmpeg.
- `animation(36, frame).fps(18.).save("wave.html")?` создаёт автономный проигрыватель. Для `.gif` нужна функция Cargo `gif`.

Ошибки данных возвращаются при выводе. Колонки разной длины дают `Error::Length` с индексом первой непарной координаты. Ошибка построения не перезаписывает существующий файл.

## Разработка

```sh
cargo run --example research
cargo run --example market
cargo run --all-features --example wave
just ci
just features
just gallery
just package
```

Проект состоит из семи пакетов. Порядок зависимостей, команды проверки и границы пакетов описаны в [документации разработчика](workspace.md).

## Лицензия

Профиль [Kiyoshima Open License](README-LICENSING.md). Выбор между MIT и Apache-2.0 закреплён в [LICENSE](../LICENSE). В каждый пакет входят собственный `KIYOSHIMA.json` и оба текста лицензий.
