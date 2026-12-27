mod convert;
mod plot;
use super::*;
use hexaforge_editor::calculator::{Formula, Number};

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    #[default]
    Programmer,
    Standard,
    Scientific,
    Engineering,
    Curve,
    Block,
    Convert,
}
use Page::*;

impl Page {
    fn label(self) -> &'static str {
        tr(match self {
            Programmer => "Programmeur",
            Standard => "Standard",
            Scientific => "Scientifique",
            Engineering => "Ingénieur",
            Curve => "Tracé",
            Block => "Bloc C",
            Convert => "Conversion",
        })
    }
}

fn display(value: Number, page: Page, digits: usize) -> String {
    if !matches!(page, Scientific | Engineering) {
        return match value {
            Number::Int(i) => i.to_string(),
            Number::Real(x) if (x != 0. && x.abs() < 1e-10) || x.abs() >= 1e16 => format!("{x:e}"),
            Number::Real(x) => x.to_string(),
        };
    }
    let x = value.real();
    if x == 0. {
        return "0e+0".into();
    }
    let s = format!("{:.*e}", digits - 1, x.abs());
    let (mantissa, exponent) = s.split_once('e').unwrap();
    let mut exp = exponent.parse::<i32>().unwrap();
    let places = if page == Engineering {
        exp.rem_euclid(3)
    } else {
        0
    };
    exp -= places;
    let mut m = mantissa.replace('.', "");
    let pos = 1 + places as usize;
    while m.len() < pos {
        m.push('0');
    }
    if pos < m.len() {
        m.insert(pos, '.');
    }
    let sign = if x < 0. { "-" } else { "" };
    format!("{sign}{m}e{exp:+}")
}

#[derive(Default)]
struct Scratch {
    text: String,
    seed: Option<Number>,
    history: VecDeque<(String, Number)>,
}

impl Scratch {
    fn changed(&mut self) {
        self.seed = self.history.front().map(|(_, n)| *n);
    }
    fn save(&mut self, value: Number) {
        self.history.retain(|(s, n)| *s != self.text || *n != value);
        self.history.push_front((self.text.clone(), value));
        self.history.truncate(32);
    }
    fn recent(&mut self, ui: &mut Ui, page: Page, digits: usize) -> bool {
        ui.horizontal(|ui| {
            ui.strong(tr("Calculs récents"));
            if !self.history.is_empty() && ui.small_button(tr("Effacer")).clicked() {
                self.history.clear();
                self.seed = None;
            }
        });
        let mut recall = None;
        ScrollArea::vertical()
            .id_salt("formula-history")
            .max_height(122.)
            .show(ui, |ui| {
                for (expr, value) in &self.history {
                    ui.horizontal(|ui| {
                        let computed = display(*value, page, digits);
                        if ui.small_button(tr("Copier")).clicked() {
                            ui.ctx().copy_text(computed.clone());
                        }
                        if ui.button(mono(computed, colors().accent)).clicked() {
                            recall = Some(display(*value, Standard, digits));
                        }
                        if ui
                            .add(
                                Button::new(mono(expr.replace('\n', " "), colors().text))
                                    .frame(false)
                                    .truncate(),
                            )
                            .on_hover_text(expr)
                            .clicked()
                        {
                            recall = Some(expr.clone());
                        }
                    });
                }
            });
        if let Some(text) = recall {
            self.text = text;
            self.changed();
            true
        } else {
            false
        }
    }
}

#[derive(Default)]
pub(crate) struct Calculator {
    open: bool,
    focus: bool,
    page: Page,
    line: Line,
    real: Scratch,
    block: Scratch,
    curve: plot::Plot,
    convert: convert::Panel,
    precision: Option<usize>,
    x: f64,
}

impl Calculator {
    /// Open with a calculation already typed.
    pub(crate) fn propose(&mut self, query: &str) {
        self.open = true;
        self.page = Programmer;
        self.line.query = query.into();
    }
    pub fn toggle(&mut self) {
        self.open = !self.open;
        self.focus = self.open;
    }
    pub(super) fn show(&mut self, ctx: &Context, t: &Tab, enabled: bool, integers: &mut Integers) {
        if !self.open {
            return;
        }
        let mut open = true;
        crate::secondary::tool(
            ctx,
            Id::unique("calculator"),
            "Calculatrice",
            &mut open,
            enabled,
            |w| w.default_size([770., 520.]).resizable(true),
            |ui| {
                ui.set_min_size(vec2(684., 470.));
                ui.horizontal_wrapped(|ui| {
                    for page in [
                        Programmer,
                        Standard,
                        Scientific,
                        Engineering,
                        Curve,
                        Block,
                        Convert,
                    ] {
                        if ui
                            .selectable_label(self.page == page, page.label())
                            .clicked()
                        {
                            self.page = page;
                            self.focus = true;
                            if page == Curve && self.real.text.trim().is_empty() {
                                self.real.text = plot::EXAMPLE.into();
                                self.real.changed();
                            }
                        }
                    }
                });
                ui.separator();
                ui.push_id(self.page.label(), |ui| match self.page {
                    Programmer => {
                        let input = ui.add(
                            TextEdit::singleline(&mut self.line.query)
                                .font(TextStyle::Monospace)
                                .char_limit(4096)
                                .desired_width(f32::INFINITY)
                                .hint_text(Mode::Calculate.hint()),
                        );
                        if std::mem::take(&mut self.focus) || std::mem::take(&mut self.line.focus) {
                            input.request_focus();
                        }
                        if input.changed() {
                            integers.changed(&mut self.line);
                        }
                        let enter = input.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                        integers.calculate(&mut self.line, ui, t, enter);
                    }
                    Convert => self.convert.ui(ui),
                    _ => self.science(ui, t),
                });
            },
        );
        self.open = open;
    }

    fn science(&mut self, ui: &mut Ui, t: &Tab) {
        let page = self.page;
        let block = page == Block;
        let scratch = if block {
            &mut self.block
        } else {
            &mut self.real
        };
        let edit = if block {
            TextEdit::multiline(&mut scratch.text)
                .desired_rows(5)
                .hint_text("int a = 0x24;\nreturn a << 3;")
        } else {
            TextEdit::singleline(&mut scratch.text).hint_text("sin(pi / 6) + 2 ** 3")
        };
        let response = ui.add(
            edit.font(TextStyle::Monospace)
                .desired_width(f32::INFINITY)
                .char_limit(4096),
        );
        if response.changed() {
            scratch.changed();
        }
        if std::mem::take(&mut self.focus) {
            response.request_focus();
        }
        let mut save = if block {
            response.has_focus() && ui.input_mut(|i| i.consume_key(Modifiers::CTRL, Key::Enter))
        } else {
            response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))
        };
        let mut example = None;
        let digits = self.precision.get_or_insert(7);
        ui.horizontal_wrapped(|ui|{
            if block{
                if ui.button(tr("Exemple de bloc")).clicked(){
                    example=Some("int doubler(int n) { return n * 2; }\nint base = 0x120;\nint tailleBloc = doubler(32);\nreturn base + tailleBloc;");
                }
                ui.label(small(tr("Ctrl+Entrée pour mémoriser. Division entière entre entiers.")));
            }else{
                for (symbol,insert) in [("π","pi"),("x²","**2"),("√","sqrt("),("sin","sin("),("cos","cos("),("ln","ln("),("exp","exp("),("ans","ans")] {
                    if ui.small_button(symbol).clicked() && scratch.text.len()+insert.len()<=4096 {
                        scratch.text.push_str(insert);
                        scratch.changed();
                        self.focus=true;
                    }
                }
                if matches!(page,Scientific|Engineering){
                    ui.label(small(tr("Chiffres significatifs")));
                    ui.add(DragValue::new(digits).range(3..=15));
                }
                if ui.small_button(tr("Exemple")).clicked(){
                    example=Some(match page { Curve=>plot::EXAMPLE,Engineering=>"1 / 47000",Scientific=>"sqrt(2) * 1e-8",_=>"sin(pi / 6) + sqrt(81)" });
                }
            }
            if ui.small_button(tr("Effacer la saisie")).clicked(){example=Some("");}
        });
        if let Some(text) = example {
            scratch.text = text.into();
            scratch.changed();
            self.focus = true;
        }
        let vars = Integers::variables(&Line::default(), t);
        let formula = Formula::compile(&scratch.text, vars, scratch.seed, block);
        if scratch.text.trim().is_empty() {
            ui.label(small(tr("Saisissez une expression. Le point sépare les décimales, la virgule sépare les arguments.")));
        } else if let Ok(ref f) = formula {
            if page == Curve {
                self.curve
                    .ui(ui, f, &mut self.x, &scratch.text, vars, scratch.seed);
                return;
            }
            if f.varies() {
                ui.horizontal(|ui| {
                    ui.label("x");
                    ui.add(DragValue::new(&mut self.x).speed(0.05));
                });
            }
            match f.inspect(self.x) {
                Ok((value, locals)) => {
                    let text = display(value, page, *digits);
                    Frame::new()
                        .fill(colors().background)
                        .corner_radius(6.)
                        .inner_margin(10.)
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.set_min_width(ui.available_width());
                                if ui
                                    .add(
                                        Button::new(mono(&text, colors().value).size(20.))
                                            .frame(false),
                                    )
                                    .on_hover_text(tr("Copier"))
                                    .clicked()
                                {
                                    ui.ctx().copy_text(text.clone());
                                }
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    save |= ui.button(tr("Mémoriser")).clicked();
                                    if ui.button(tr("Copier")).clicked() {
                                        ui.ctx().copy_text(text.clone());
                                    }
                                });
                            });
                        });
                    if !locals.is_empty() {
                        ScrollArea::vertical().max_height(90.).show(ui, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                for (name, v) in locals {
                                    ui.label(mono(
                                        format!("{name} = {}", display(v, page, *digits)),
                                        colors().accent,
                                    ));
                                }
                            });
                        });
                    }
                    if save {
                        scratch.save(value);
                        self.focus = true;
                    }
                }
                Err(e) => {
                    ui.colored_label(colors().warning, e.to_string());
                }
            }
        } else if let Err(e) = formula {
            ui.colored_label(colors().warning, e.to_string());
        }
        ui.label(small(tr("Angles en radians · pi, tau, e, x, ans, offset, adresse, taille, selection · ** puissance")));
        ui.separator();
        self.focus |= scratch.recent(ui, page, *digits);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn engineering_exponents_are_multiples_of_three_even_at_rounding_boundaries() {
        for (x, digits, expected) in [
            (0.000012345, 5, "12.345e-6"),
            (-0.2, 3, "-200e-3"),
            (999.99, 3, "1.00e+3"),
            (0., 5, "0e+0"),
            (f64::from_bits(1), 4, "4.941e-324"),
        ] {
            assert_eq!(display(Number::Real(x), Engineering, digits), expected);
        }
        assert_eq!(display(Number::Int(123456789), Scientific, 4), "1.235e+8");
        assert_eq!(
            display(Number::Int(i128::MAX), Standard, 3),
            i128::MAX.to_string()
        );
    }
}
