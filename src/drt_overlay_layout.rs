//! Text segments and alignment from DRT 1.2.2 OverlayLayouts and OverlayColumnRows (MIT).
use super::{HudAction, Preset, money, time};
use mod_api::{DrawContext, GuiDraw, Text, client::hud_layout::PoseOp};

const TITLE: u32 = 0xff7a7a8a;
const BRACKET: u32 = 0xff555555;
const LABEL: u32 = 0xffaaaaaa;
const VALUE: u32 = 0xffffffff;
const DIM: u32 = 0xff888888;
const RATE: u32 = 0xff55ffff;
const ROW_H: f32 = 11.0;

pub(super) struct Stats<'a> {
    pub floor: &'a str,
    pub runs: u64,
    pub session_runs: u64,
    pub avg: u64,
    pub rate: f64,
    pub profit: Option<i64>,
    pub session: Option<i64>,
    pub per_run: Option<i64>,
    pub lifetime_per_run: Option<i64>,
    pub per_hour: Option<i64>,
}

type Cell = (String, u32);
type Column = Vec<Cell>;
type Row = Vec<(f32, Cell)>;
type Hit = ([f32; 4], HudAction);

pub(super) struct Layout {
    rows: Vec<(Row, Option<HudAction>)>,
    pub width: f32,
    pub height: f32,
}

fn cell(value: impl Into<String>, color: u32) -> Cell {
    (value.into(), color)
}

fn profit(value: Option<i64>, signed: bool) -> Cell {
    let Some(value) = value else {
        return cell("—", DIM);
    };
    let gradient = [
        0xff0000u32,
        0xf70909,
        0xef1212,
        0xe71b1b,
        0xdf2424,
        0xd72d2d,
        0xcf3636,
        0xc73f3f,
        0xbf4848,
        0xb75151,
        0xaf5a5a,
        0xa76363,
        0x9f6c6c,
        0x977575,
        0x8f7e7e,
        0x888888,
        0x7e8f7e,
        0x759775,
        0x6c9f6c,
        0x63a763,
        0x5aaf5a,
        0x51b751,
        0x48bf48,
        0x3fc73f,
        0x36cf36,
        0x2dd72d,
        0x24df24,
        0x1be71b,
        0x12ef12,
        0x09f709,
        0x00ff00,
    ];
    let index = ((value as f64 / 100_000_000.0).clamp(-1.0, 1.0) as f32 + 1.0) * 15.0;
    let lo = index as usize;
    let hi = (lo + 1).min(30);
    let t = index - lo as f32;
    let mut color = 0xff00_0000;
    for shift in [0, 8, 16] {
        let a = ((gradient[lo] >> shift) & 0xff) as f32;
        let b = ((gradient[hi] >> shift) & 0xff) as f32;
        color |= ((a * (1.0 - t) + b * t) as u32) << shift;
    }
    cell(money(value, signed), color)
}

fn measure(draw: &dyn DrawContext, cells: &Column) -> f32 {
    cells.iter().map(|(text, _)| draw.text_width(text)).sum()
}

fn aligned(
    draw: &dyn DrawContext,
    rows: Vec<(Vec<Column>, Option<HudAction>)>,
    output: &mut Vec<(Row, Option<HudAction>)>,
) {
    let count = rows
        .iter()
        .map(|(columns, _)| columns.len())
        .max()
        .unwrap_or(0);
    let mut widths = vec![0.0f32; count];
    for (columns, _) in &rows {
        for (i, column) in columns.iter().enumerate() {
            widths[i] = widths[i].max(measure(draw, column));
        }
    }
    let sep = draw.text_width(" | ");
    for (columns, action) in rows {
        let length = columns.len();
        let mut row = vec![];
        let mut x = 0.0;
        for (index, column) in columns.into_iter().enumerate() {
            let mut cursor = x;
            for entry in column {
                let width = draw.text_width(&entry.0);
                row.push((cursor, entry));
                cursor += width;
            }
            if index + 1 < length {
                row.push((x + widths[index], cell(" | ", BRACKET)));
            }
            x += widths[index] + sep;
        }
        output.push((row, action));
    }
}

impl Layout {
    pub fn new(draw: &dyn DrawContext, preset: Preset, stats: &Stats<'_>, controls: bool) -> Self {
        let floor = match stats.floor.as_bytes().first() {
            Some(b'F') => 0xff55cc66,
            Some(b'M') => 0xffff5555,
            Some(b'K') => 0xffaa0000,
            _ => 0xffffaa00,
        };
        let mut title = vec![
            cell("DRT ", TITLE),
            cell("[", BRACKET),
            cell(stats.floor, floor),
            cell("]", BRACKET),
        ];
        if preset == Preset::Session {
            title.push(cell(" • Session", TITLE));
        }
        if preset == Preset::Classic {
            title.insert(0, cell("=== ", DIM));
            title.push(cell(" ===", DIM));
        }
        let mut rows = vec![];
        aligned(draw, vec![(vec![title], Some(HudAction::Floor))], &mut rows);
        let avg = time(stats.avg);
        let rate = if stats.rate >= 100.0 {
            format!("{:.1}", stats.rate)
        } else {
            format!("{:.2}", stats.rate)
        };
        let rate_col = || vec![cell(&rate, RATE), cell("/hr", DIM)];
        let avg_col = || vec![cell(format!("{avg} avg"), VALUE)];
        let run_count = || cell(stats.session_runs.to_string(), VALUE);
        let session_profit = || profit(stats.session, true);
        let run_profit = || vec![profit(stats.per_run, true), cell("/run", DIM)];
        let hour_profit = || vec![profit(stats.per_hour, true), cell("/hr", DIM)];
        let profit_row = Some(HudAction::Loot);
        let body = match preset {
            Preset::Legacy => vec![
                (
                    vec![
                        vec![cell("Runs ", LABEL), cell(stats.runs.to_string(), VALUE)],
                        vec![run_count()],
                        vec![cell(&avg, VALUE)],
                        rate_col(),
                    ],
                    None,
                ),
                (
                    vec![
                        vec![cell("Profit ", LABEL), profit(stats.profit, false)],
                        vec![profit(stats.session, false)],
                        vec![profit(stats.per_run, false), cell("/run", DIM)],
                        vec![profit(stats.per_hour, false), cell("/hr", DIM)],
                    ],
                    profit_row,
                ),
            ],
            Preset::Modern | Preset::Custom => {
                let mut runs = vec![vec![
                    cell("Session: ", LABEL),
                    cell(format!("{} runs", stats.session_runs), VALUE),
                ]];
                let mut profits = vec![vec![cell("Profit: ", LABEL), session_profit()]];
                if stats.session_runs > 0 || preset == Preset::Custom {
                    runs.extend([avg_col(), rate_col()]);
                    profits.extend([run_profit(), hour_profit()]);
                }
                vec![(runs, None), (profits, profit_row)]
            }
            Preset::Session if stats.session_runs == 0 => vec![(
                vec![vec![cell("No dungeon runs in this session yet", DIM)]],
                None,
            )],
            Preset::Session => vec![
                (
                    vec![
                        vec![cell(format!("{} runs", stats.session_runs), VALUE)],
                        avg_col(),
                        rate_col(),
                    ],
                    None,
                ),
                (
                    vec![vec![session_profit()], run_profit(), hour_profit()],
                    profit_row,
                ),
            ],
            Preset::Detailed => vec![
                (
                    vec![
                        vec![cell("Runs: ", LABEL), cell(stats.runs.to_string(), VALUE)],
                        vec![cell("Session: ", LABEL), run_count()],
                    ],
                    None,
                ),
                (
                    vec![
                        vec![cell("Avg: ", LABEL), cell(&avg, VALUE)],
                        vec![cell("Rate: ", LABEL), cell(format!("{rate}/hr"), RATE)],
                    ],
                    None,
                ),
                (
                    vec![
                        vec![cell("Profit: ", LABEL), profit(stats.profit, false)],
                        vec![cell("Session: ", LABEL), session_profit()],
                    ],
                    profit_row,
                ),
                (
                    vec![
                        vec![
                            cell("Per run: ", LABEL),
                            profit(stats.lifetime_per_run, false),
                        ],
                        vec![cell("Per hour: ", LABEL), profit(stats.per_hour, true)],
                    ],
                    profit_row,
                ),
            ],
            Preset::Classic => {
                let mut columns = vec![vec![
                    cell("Profit: ", LABEL),
                    profit(stats.profit, false),
                    cell(" Tot", DIM),
                ]];
                if stats.session_runs > 0 || stats.session.is_some_and(|value| value != 0) {
                    columns.push(vec![session_profit(), cell(" Sess", DIM)]);
                }
                let mut body = vec![
                    (
                        vec![
                            vec![
                                cell("Runs: ", LABEL),
                                cell(stats.runs.to_string(), VALUE),
                                cell(" Tot", DIM),
                            ],
                            vec![run_count(), cell(" Sess", DIM)],
                        ],
                        None,
                    ),
                    (
                        vec![
                            vec![cell("Pace: ", LABEL), cell(&avg, VALUE), cell(" Avg", DIM)],
                            rate_col(),
                        ],
                        None,
                    ),
                    (columns, profit_row),
                ];
                if stats.runs > 0 {
                    body.push((
                        vec![
                            vec![
                                cell("Yield: ", LABEL),
                                profit(stats.lifetime_per_run, false),
                                cell("/run", DIM),
                            ],
                            hour_profit(),
                        ],
                        profit_row,
                    ));
                }
                body
            }
        };
        if preset == Preset::Legacy {
            for row in body {
                aligned(draw, vec![row], &mut rows);
            }
        } else {
            aligned(draw, body, &mut rows);
        }
        let mut width = rows
            .iter()
            .flat_map(|(row, _)| row)
            .map(|(x, (text, _))| x + draw.text_width(text))
            .fold(0.0, f32::max);
        if controls {
            let reset = format!("Reset {}", stats.floor);
            let hide = draw.text_width("Hide UI");
            width = width.max(draw.text_width(&reset) + 12.0 + hide);
            rows.push((
                vec![
                    (0.0, cell(reset, 0xffff5555)),
                    (width - hide, cell("Hide UI", LABEL)),
                ],
                Some(HudAction::Reset),
            ));
        }
        let height = rows.len() as f32 * ROW_H - 2.0;
        Self {
            rows,
            width,
            height,
        }
    }

    pub fn paint(&self, draw: &mut dyn DrawContext, [x, y, scale]: [f32; 3]) -> Vec<Hit> {
        let mut commands = vec![GuiDraw::Push(vec![
            PoseOp::Translate(x, y),
            PoseOp::Scale(scale, scale),
        ])];
        let mut hits = vec![];
        for (index, (row, action)) in self.rows.iter().enumerate() {
            let ry = index as f32 * ROW_H;
            let mut width = 0.0;
            for (dx, (text, color)) in row {
                let end = dx + draw.text_width(text);
                width = end;
                commands.push(GuiDraw::Text {
                    text: Text::literal(text.clone()),
                    x: *dx as i32,
                    y: ry as i32,
                    color: *color,
                    shadow: true,
                });
                if matches!(action, Some(HudAction::Reset)) {
                    hits.push((
                        [
                            x + dx * scale,
                            y + ry * scale,
                            (end - dx) * scale,
                            10.0 * scale,
                        ],
                        if *dx == 0.0 {
                            HudAction::Reset
                        } else {
                            HudAction::Hide
                        },
                    ));
                }
            }
            if let Some(action) = action.filter(|action| !matches!(action, HudAction::Reset)) {
                hits.push(([x, y + ry * scale, width * scale, 10.0 * scale], action));
            }
        }
        commands.push(GuiDraw::Pop);
        let _ = draw.gui_paint(&commands);
        hits
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Font;

    impl DrawContext for Font {
        fn text_width(&self, label: &str) -> f32 {
            label.chars().count() as f32 * 6.0
        }
    }

    #[test]
    fn modern_overlay_has_reference_spacing_and_keeps_columns_aligned() {
        let stats = Stats {
            floor: "M6",
            runs: 26,
            session_runs: 4,
            avg: 169_000,
            rate: 17.6,
            profit: Some(43_700_000),
            session: Some(6_200_000),
            per_run: Some(1_550_000),
            lifetime_per_run: Some(43_700_000 / 26),
            per_hour: Some(36_500_000),
        };
        let layout = Layout::new(&Font, Preset::Modern, &stats, false);
        assert_eq!(layout.height, 31.0);
        assert_eq!(layout.rows[0].0[2], (30.0, ("M6".to_owned(), 0xffff5555)));
        let [_, (runs, _), (profit, _)] = layout.rows.as_slice() else {
            panic!("expected the three Modern lines")
        };
        let separators = |row: &Row| {
            row.iter()
                .filter(|(_, (text, _))| text == " | ")
                .map(|(x, _)| *x)
                .collect::<Vec<_>>()
        };
        assert_eq!(separators(runs), separators(profit));
        let with_controls = Layout::new(&Font, Preset::Modern, &stats, true);
        assert_eq!(with_controls.height, 42.0);
        assert_eq!(with_controls.rows[3].0[1].1.0, "Hide UI");
    }
}
