use rokivisual::{kernix::matrix, nodix::prelude::Graph, prelude::*};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let signal = curve(0.0..=10.0, |t| (2.0 * t).sin() * (-0.2 * t).exp())
        .label("Модель")
        .scatter(
            [0.6, 2.2, 4.0, 5.3, 7.2, 8.6],
            [0.8, -0.65, 0.39, -0.25, 0.25, -0.19],
        )
        .label("Измерения")
        .x_label("Время, с")
        .title("Затухающие колебания");

    let changes = bars(
        ["Янв", "Фев", "Мар", "Апр", "Май", "Июн"],
        [12, 19, -4, 17, 26, 22],
    )
    .color("#008474")
    .title("Изменение спроса, %");

    let a =
        matrix![1.0, 0.7, 0.3, 0.1; 0.7, 1.0, 0.4, 0.2; 0.3, 0.4, 1.0, 0.8; 0.1, 0.2, 0.8, 1.0]?;
    let graph = Graph::from_edges(6, [(0, 1), (1, 2), (2, 3), (3, 4), (4, 5), (5, 0), (1, 4)])?;

    let figure = grid(2)
        .panel(signal)
        .panel(changes)
        .panel(heatmap(&a).title("Корреляции"))
        .panel(network(&graph).title("Связи узлов"))
        .size(1080, 740);
    figure.save("gallery.svg")?;
    figure.save("gallery.html")?;
    Ok(())
}
