use eframe::egui::{
    self, Color32, FontData, FontDefinitions, FontFamily, FontId, Rounding, Stroke,
};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Oled,
    Dark,
    Light,
    System,
}

static MODE: AtomicU8 = AtomicU8::new(0);
static SYSTEM_LIGHT: AtomicBool = AtomicBool::new(false);

pub fn set_mode(mode: Mode) {
    if mode == Mode::System {
        SYSTEM_LIGHT.store(system_is_light(), Ordering::Relaxed);
        MODE.store(3, Ordering::Relaxed);
    } else {
        MODE.store(
            match mode {
                Mode::Oled => 0,
                Mode::Dark => 1,
                Mode::Light => 2,
                Mode::System => 3,
            },
            Ordering::Relaxed,
        );
    }
}

pub fn is_light() -> bool {
    match MODE.load(Ordering::Relaxed) {
        2 => true,
        3 => SYSTEM_LIGHT.load(Ordering::Relaxed),
        _ => false,
    }
}

fn is_oled() -> bool {
    match MODE.load(Ordering::Relaxed) {
        0 => true,
        3 => !SYSTEM_LIGHT.load(Ordering::Relaxed),
        _ => false,
    }
}

fn system_is_light() -> bool {
    #[cfg(windows)]
    {
        let mut command = std::process::Command::new("reg");
        command.args([
            "query",
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize",
            "/v",
            "AppsUseLightTheme",
        ]);
        crate::win::hide_console(&mut command);
        if let Ok(output) = command.output() {
            let text = String::from_utf8_lossy(&output.stdout);
            return text.contains("0x1");
        }
        false
    }
    #[cfg(not(windows))]
    {
        false
    }
}

pub fn bg() -> Color32 {
    if is_light() {
        Color32::from_rgb(244, 245, 248)
    } else if is_oled() {
        Color32::from_rgb(0, 0, 0)
    } else {
        Color32::from_rgb(16, 17, 22)
    }
}

pub fn sidebar() -> Color32 {
    if is_light() {
        Color32::from_rgb(235, 236, 241)
    } else if is_oled() {
        Color32::from_rgb(16, 16, 19)
    } else {
        Color32::from_rgb(20, 21, 27)
    }
}

pub fn panel() -> Color32 {
    if is_light() {
        Color32::from_rgb(252, 252, 255)
    } else if is_oled() {
        Color32::from_rgb(16, 16, 19)
    } else {
        Color32::from_rgb(24, 25, 31)
    }
}

pub fn card() -> Color32 {
    if is_light() {
        Color32::from_rgb(247, 247, 251)
    } else if is_oled() {
        Color32::from_rgb(27, 27, 32)
    } else {
        Color32::from_rgb(31, 32, 40)
    }
}

pub fn card_hover() -> Color32 {
    if is_light() {
        Color32::from_rgb(238, 239, 245)
    } else if is_oled() {
        Color32::from_rgb(37, 37, 43)
    } else {
        Color32::from_rgb(40, 41, 50)
    }
}

pub fn card_active() -> Color32 {
    if is_light() {
        Color32::from_rgb(228, 230, 238)
    } else if is_oled() {
        Color32::from_rgb(46, 46, 54)
    } else {
        Color32::from_rgb(49, 50, 61)
    }
}

pub fn border() -> Color32 {
    if is_light() {
        Color32::from_rgb(214, 216, 224)
    } else if is_oled() {
        Color32::from_rgb(38, 38, 47)
    } else {
        Color32::from_rgb(58, 59, 72)
    }
}

pub fn border_soft() -> Color32 {
    if is_light() {
        Color32::from_rgb(228, 230, 236)
    } else if is_oled() {
        Color32::from_rgb(29, 29, 36)
    } else {
        Color32::from_rgb(43, 44, 55)
    }
}

pub fn text() -> Color32 {
    if is_light() {
        Color32::from_rgb(24, 25, 31)
    } else {
        Color32::from_rgb(242, 242, 246)
    }
}

pub fn muted() -> Color32 {
    if is_light() {
        Color32::from_rgb(100, 102, 114)
    } else {
        Color32::from_rgb(139, 139, 151)
    }
}

pub fn dim() -> Color32 {
    if is_light() {
        Color32::from_rgb(145, 147, 158)
    } else {
        Color32::from_rgb(100, 100, 112)
    }
}

pub fn accent() -> Color32 {
    Color32::from_rgb(27, 217, 106)
}

pub fn accent_hover() -> Color32 {
    Color32::from_rgb(54, 236, 130)
}

pub fn accent_dark() -> Color32 {
    Color32::from_rgb(18, 92, 51)
}

pub fn on_accent() -> Color32 {
    Color32::from_rgb(6, 26, 14)
}

pub fn red() -> Color32 {
    if is_light() {
        Color32::from_rgb(210, 48, 48)
    } else {
        Color32::from_rgb(255, 94, 94)
    }
}

pub fn stop() -> Color32 {
    Color32::from_rgb(222, 58, 58)
}

pub fn stop_hover() -> Color32 {
    Color32::from_rgb(240, 82, 82)
}

pub fn yellow() -> Color32 {
    if is_light() {
        Color32::from_rgb(170, 120, 0)
    } else {
        Color32::from_rgb(255, 205, 92)
    }
}

pub fn bold_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}

pub fn semi_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("semibold".into()))
}

pub fn regular_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

pub fn mono_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Monospace)
}

fn load_font(
    defs: &mut FontDefinitions,
    family: FontFamily,
    key: &str,
    path: &str,
    fallback: bool,
) -> bool {
    if let Ok(bytes) = std::fs::read(path) {
        defs.font_data
            .insert(key.to_owned(), FontData::from_owned(bytes));
        if fallback {
            defs.families
                .entry(family)
                .or_default()
                .insert(0, key.to_owned());
        } else {
            defs.families
                .entry(family)
                .or_default()
                .push(key.to_owned());
        }
        true
    } else {
        false
    }
}

fn load_first_font(
    defs: &mut FontDefinitions,
    family: FontFamily,
    key: &str,
    paths: &[&str],
    fallback: bool,
) -> bool {
    for path in paths {
        if load_font(defs, family.clone(), key, path, fallback) {
            return true;
        }
    }
    false
}

fn load_embedded_font(
    defs: &mut FontDefinitions,
    family: FontFamily,
    key: &str,
    bytes: &'static [u8],
    front: bool,
) {
    defs.font_data
        .insert(key.to_owned(), FontData::from_static(bytes));
    if front {
        defs.families
            .entry(family)
            .or_default()
            .insert(0, key.to_owned());
    } else {
        defs.families
            .entry(family)
            .or_default()
            .push(key.to_owned());
    }
}

pub fn install_fonts(ctx: &egui::Context) {
    let mut defs = FontDefinitions::default();

    load_embedded_font(
        &mut defs,
        FontFamily::Proportional,
        "inter-regular",
        include_bytes!("assets/fonts/Inter-Regular.ttf"),
        true,
    );
    load_embedded_font(
        &mut defs,
        FontFamily::Monospace,
        "jetbrains-mono",
        include_bytes!("assets/fonts/JetBrainsMono-Regular.ttf"),
        true,
    );

    #[cfg(target_os = "windows")]
    {
        load_first_font(
            &mut defs,
            FontFamily::Proportional,
            "segoe-ui",
            &["C:/Windows/Fonts/segoeui.ttf"],
            false,
        );
        load_first_font(
            &mut defs,
            FontFamily::Monospace,
            "consolas",
            &["C:/Windows/Fonts/consola.ttf"],
            false,
        );
    }
    #[cfg(target_os = "linux")]
    {
        load_first_font(
            &mut defs,
            FontFamily::Proportional,
            "linux-ui",
            &[
                "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
                "/usr/share/fonts/TTF/DejaVuSans.ttf",
                "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
                "/usr/share/fonts/noto/NotoSans-Regular.ttf",
            ],
            false,
        );
        load_first_font(
            &mut defs,
            FontFamily::Monospace,
            "linux-mono",
            &[
                "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
                "/usr/share/fonts/TTF/DejaVuSansMono.ttf",
                "/usr/share/fonts/truetype/liberation/LiberationMono-Regular.ttf",
            ],
            false,
        );
    }

    // Named families must contain their own fallbacks, so pull the default
    // proportional list in as a fallback for our bold/semibold faces.
    let proportional_fallbacks = defs
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();

    let bold_family = FontFamily::Name("bold".into());
    load_embedded_font(
        &mut defs,
        bold_family.clone(),
        "inter-bold",
        include_bytes!("assets/fonts/Inter-Bold.ttf"),
        true,
    );
    #[cfg(target_os = "windows")]
    load_first_font(
        &mut defs,
        bold_family.clone(),
        "segoe-ui-bold",
        &["C:/Windows/Fonts/segoeuib.ttf"],
        false,
    );
    #[cfg(target_os = "linux")]
    load_first_font(
        &mut defs,
        bold_family.clone(),
        "linux-ui-bold",
        &[
            "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
            "/usr/share/fonts/TTF/DejaVuSans-Bold.ttf",
            "/usr/share/fonts/truetype/noto/NotoSans-Bold.ttf",
        ],
        false,
    );
    for fallback in &proportional_fallbacks {
        defs.families
            .entry(bold_family.clone())
            .or_default()
            .push(fallback.clone());
    }

    let semibold_family = FontFamily::Name("semibold".into());
    load_embedded_font(
        &mut defs,
        semibold_family.clone(),
        "inter-semibold",
        include_bytes!("assets/fonts/Inter-SemiBold.ttf"),
        true,
    );
    #[cfg(target_os = "windows")]
    load_first_font(
        &mut defs,
        semibold_family.clone(),
        "segoe-ui-semibold",
        &["C:/Windows/Fonts/seguisb.ttf"],
        false,
    );
    #[cfg(target_os = "linux")]
    load_first_font(
        &mut defs,
        semibold_family.clone(),
        "linux-ui-semibold",
        &[
            "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
            "/usr/share/fonts/truetype/noto/NotoSans-Bold.ttf",
        ],
        false,
    );
    for fallback in &proportional_fallbacks {
        defs.families
            .entry(semibold_family.clone())
            .or_default()
            .push(fallback.clone());
    }

    ctx.set_fonts(defs);
}

pub fn install_style(ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();
    style.visuals = if is_light() {
        egui::Visuals::light()
    } else {
        egui::Visuals::dark()
    };
    style.visuals.panel_fill = bg();
    style.visuals.window_fill = panel();
    style.visuals.extreme_bg_color = card();
    style.visuals.faint_bg_color = card_hover();
    style.visuals.code_bg_color = card();
    style.visuals.hyperlink_color = accent();
    style.visuals.selection.bg_fill = accent_dark();
    style.visuals.selection.stroke = Stroke::new(1.0, accent());
    style.visuals.window_stroke = Stroke::new(1.0, border());
    style.visuals.window_rounding = Rounding::same(12.0);

    style.visuals.widgets.noninteractive.bg_fill = card();
    style.visuals.widgets.noninteractive.weak_bg_fill = card();
    style.visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, border_soft());
    style.visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, text());
    style.visuals.widgets.noninteractive.rounding = Rounding::same(8.0);

    style.visuals.widgets.inactive.bg_fill = card();
    style.visuals.widgets.inactive.weak_bg_fill = card();
    style.visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, border());
    style.visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, text());
    style.visuals.widgets.inactive.rounding = Rounding::same(8.0);

    style.visuals.widgets.hovered.bg_fill = card_hover();
    style.visuals.widgets.hovered.weak_bg_fill = card_hover();
    style.visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, border());
    style.visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, text());
    style.visuals.widgets.hovered.rounding = Rounding::same(8.0);

    style.visuals.widgets.active.bg_fill = card_active();
    style.visuals.widgets.active.weak_bg_fill = card_active();
    style.visuals.widgets.active.bg_stroke = Stroke::new(1.0, accent());
    style.visuals.widgets.active.fg_stroke = Stroke::new(1.0, text());
    style.visuals.widgets.active.rounding = Rounding::same(8.0);

    style.visuals.widgets.open.bg_fill = card_hover();
    style.visuals.widgets.open.weak_bg_fill = card_hover();
    style.visuals.widgets.open.bg_stroke = Stroke::new(1.0, border());
    style.visuals.widgets.open.rounding = Rounding::same(8.0);

    // Do not grow widgets on hover/press; only their colors change.
    style.visuals.widgets.noninteractive.expansion = 0.0;
    style.visuals.widgets.inactive.expansion = 0.0;
    style.visuals.widgets.hovered.expansion = 0.0;
    style.visuals.widgets.active.expansion = 0.0;
    style.visuals.widgets.open.expansion = 0.0;

    style.spacing.item_spacing = egui::vec2(8.0, 7.0);
    style.spacing.button_padding = egui::vec2(12.0, 7.0);
    style.spacing.interact_size.y = 32.0;

    // One scrollbar style everywhere: 8 px, floating (overlays the content),
    // always visible. The old thin 2 px floating bar is gone.
    let mix = |fg: Color32, alpha: f32| {
        let base = bg();
        let channel =
            |f: u8, b: u8| (f as f32 * alpha + b as f32 * (1.0 - alpha)).round() as u8;
        Color32::from_rgb(
            channel(fg.r(), base.r()),
            channel(fg.g(), base.g()),
            channel(fg.b(), base.b()),
        )
    };
    let scroll = &mut style.spacing.scroll;
    *scroll = egui::style::ScrollStyle::solid();
    scroll.floating = true;
    scroll.floating_width = 8.0;
    scroll.floating_allocated_width = 0.0;
    scroll.bar_width = 8.0;
    scroll.handle_min_length = 28.0;
    scroll.bar_inner_margin = 3.0;
    scroll.bar_outer_margin = 2.0;
    scroll.dormant_handle_opacity = 1.0;
    scroll.active_handle_opacity = 1.0;
    scroll.interact_handle_opacity = 1.0;
    scroll.dormant_background_opacity = 1.0;
    scroll.active_background_opacity = 1.0;
    scroll.interact_background_opacity = 1.0;
    style.visuals.extreme_bg_color = mix(card(), 0.55);
    style.visuals.widgets.inactive.bg_fill = mix(muted(), 0.32);
    style.visuals.widgets.hovered.bg_fill = mix(muted(), 0.5);
    style.visuals.widgets.active.bg_fill = mix(muted(), 0.68);

    style.text_styles = [
        (
            egui::TextStyle::Small,
            FontId::new(12.0, FontFamily::Proportional),
        ),
        (
            egui::TextStyle::Body,
            FontId::new(14.0, FontFamily::Proportional),
        ),
        (
            egui::TextStyle::Button,
            FontId::new(14.0, FontFamily::Proportional),
        ),
        (egui::TextStyle::Heading, bold_font(22.0)),
        (
            egui::TextStyle::Monospace,
            FontId::new(13.0, FontFamily::Monospace),
        ),
        (egui::TextStyle::Name("h1".into()), bold_font(30.0)),
        (egui::TextStyle::Name("h2".into()), bold_font(20.0)),
        (egui::TextStyle::Name("h3".into()), semi_font(16.0)),
    ]
    .into();

    ctx.set_style(style);
}

fn rounded_square(px: f64, py: f64) -> bool {
    let qx = px.abs() - 0.78;
    let qy = py.abs() - 0.78;
    let dx = qx.max(0.0);
    let dy = qy.max(0.0);
    (dx * dx + dy * dy).sqrt() + qx.max(qy).min(0.0) - 0.22 < 0.0
}

/// Procedurally generated window/app icon: dark rounded tile + green ring + "F".
pub fn make_icon() -> egui::IconData {
    const S: usize = 64;
    let mut rgba = vec![0u8; S * S * 4];

    for y in 0..S {
        for x in 0..S {
            let mut acc = [0f64; 4];
            for sy in 0..2 {
                for sx in 0..2 {
                    let fx = x as f64 + 0.25 + sx as f64 * 0.5;
                    let fy = y as f64 + 0.25 + sy as f64 * 0.5;
                    let px = (fx / S as f64) * 2.0 - 1.0;
                    let py = (fy / S as f64) * 2.0 - 1.0;
                    let dist = (px * px + py * py).sqrt();

                    let mut col = [0.0, 0.0, 0.0, 0.0];
                    if rounded_square(px, py) {
                        col = [0.055, 0.06, 0.08, 1.0];
                        if (dist - 0.62).abs() < 0.055 {
                            col = [0.106, 0.851, 0.416, 1.0];
                        }
                        let in_bar = px > -0.27 && px < -0.08 && py > -0.36 && py < 0.36;
                        let in_top = py > -0.36 && py < -0.2 && px > -0.27 && px < 0.24;
                        let in_mid = py > -0.08 && py < 0.06 && px > -0.27 && px < 0.13;
                        if in_bar || in_top || in_mid {
                            col = [0.93, 0.96, 0.94, 1.0];
                        }
                    }
                    for i in 0..4 {
                        acc[i] += col[i];
                    }
                }
            }
            let n = 4.0;
            let a = acc[3] / n;
            let idx = (y * S + x) * 4;
            if a > 0.01 {
                rgba[idx] = ((acc[0] / n / a).clamp(0.0, 1.0) * 255.0) as u8;
                rgba[idx + 1] = ((acc[1] / n / a).clamp(0.0, 1.0) * 255.0) as u8;
                rgba[idx + 2] = ((acc[2] / n / a).clamp(0.0, 1.0) * 255.0) as u8;
                rgba[idx + 3] = (a.clamp(0.0, 1.0) * 255.0) as u8;
            }
        }
    }

    egui::IconData {
        rgba,
        width: S as u32,
        height: S as u32,
    }
}
