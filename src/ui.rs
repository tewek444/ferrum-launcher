use crate::app::{
    App, ContentFilter, ContentVisibleCache, CreateStep, FileItem, FileSort, InstanceSettingsTab,
    InstanceTab, Page, SettingsTab, ThemeChoice, VersionMode,
};
use crate::i18n::{self, tr};
use crate::mc;
use crate::model::{
    format_bytes, format_playtime, format_relative, is_valid_username, open_folder, Instance,
    Loader,
};
use crate::modrinth;
use crate::theme;
use eframe::egui::{
    self, pos2, vec2, Align, Align2, Color32, Id, Layout, Margin, Mesh, Rect, Response, RichText,
    Rounding, ScrollArea, Sense, Shape, Stroke, Ui,
};
use std::collections::HashSet;
use std::sync::Arc;

const PAD: f32 = 24.0;

// Palette sampled from AstralRinth's content tab.
const ASTRAL_HEADER: Color32 = Color32::from_rgb(16, 16, 19);
const ASTRAL_ROW: Color32 = Color32::from_rgb(9, 9, 10);
const ASTRAL_ROW_SELECTED: Color32 = Color32::from_rgb(20, 20, 23);
const ASTRAL_CONTROL: Color32 = Color32::from_rgb(27, 27, 32);
const ASTRAL_CHIP_ACTIVE: Color32 = Color32::from_rgb(7, 54, 27);
const ASTRAL_TAB_ACTIVE: Color32 = Color32::from_rgb(19, 66, 41);
const ASTRAL_TEXT_MUTED: Color32 = Color32::from_rgb(123, 130, 138);
const ASTRAL_HEADER_TEXT: Color32 = Color32::from_rgb(150, 162, 176);
const ASTRAL_ICON: Color32 = Color32::from_rgb(154, 164, 174);
const ASTRAL_CHIP_TEXT: Color32 = Color32::from_rgb(176, 186, 197);
const ASTRAL_BG: Color32 = Color32::from_rgb(16, 16, 19);
const ASTRAL_SURFACE_4: Color32 = Color32::from_rgb(27, 27, 32);
const ASTRAL_SURFACE_5: Color32 = Color32::from_rgb(37, 38, 43);
const ASTRAL_PRIMARY: Color32 = Color32::from_rgb(176, 186, 197);
const ASTRAL_SECONDARY: Color32 = Color32::from_rgb(150, 162, 176);
const ASTRAL_GREEN: Color32 = Color32::from_rgb(27, 217, 106);
const ASTRAL_ORANGE: Color32 = Color32::from_rgb(255, 163, 71);
const ASTRAL_RED: Color32 = Color32::from_rgb(255, 73, 110);
const ASTRAL_WHITE: Color32 = Color32::from_rgb(255, 255, 255);
#[derive(Clone, Copy)]
enum AstralIcon {
    Home,
    Library,
    Settings,
    Plus,
    Trash,
    CubeWire,
    Timer,
}

fn astral_icon_texture(
    app: &mut App,
    ctx: &egui::Context,
    icon: AstralIcon,
) -> Option<egui::TextureId> {
    let (name, bytes): (&str, &[u8]) = match icon {
        AstralIcon::Home => ("home", include_bytes!("assets/astral/home.png")),
        AstralIcon::Library => ("library", include_bytes!("assets/astral/library.png")),
        AstralIcon::Settings => ("settings", include_bytes!("assets/astral/settings.png")),
        AstralIcon::Plus => ("plus", include_bytes!("assets/astral/plus.png")),
        AstralIcon::Trash => ("trash", include_bytes!("assets/astral/trash.png")),
        AstralIcon::CubeWire => ("cube_wire", include_bytes!("assets/astral/cube_wire.png")),
        AstralIcon::Timer => ("timer", include_bytes!("assets/astral/timer.png")),
    };
    let cache_key = format!("astral-icon:{name}");
    if let Some(texture) = app.textures.get(&cache_key) {
        return Some(texture.id());
    }
    let image = image::load_from_memory(bytes).ok()?.to_rgba8();
    let color = egui::ColorImage::from_rgba_unmultiplied(
        [image.width() as usize, image.height() as usize],
        image.as_raw(),
    );
    let texture = ctx.load_texture(cache_key.clone(), color, egui::TextureOptions::LINEAR);
    let id = texture.id();
    app.textures.insert(cache_key, texture);
    Some(id)
}

fn paint_astral_icon(app: &mut App, ui: &Ui, rect: Rect, icon: AstralIcon, color: Color32) {
    if let Some(texture) = astral_icon_texture(app, ui.ctx(), icon) {
        egui::Image::new(egui::load::SizedTexture::new(texture, rect.size()))
            .tint(color)
            .paint_at(ui, rect);
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum SvgIcon {
    Fabric,
    Forge,
    NeoForge,
    Quilt,
    Gamepad,
    Wifi,
    Clock,
    Cpu,
    MemoryStick,
    HardDrive,
    Download,
    Upload,
    CloudDownload,
    CloudUpload,
    Copy,
    Check,
    Pencil,
    ArrowUp,
    More,
    Restart,
    FolderOpen,
    ExternalLink,
    UserRound,
    Puzzle,
    Plus,
    X,
    Eraser,
    ArrowDown,
}

impl SvgIcon {
    fn key(self) -> &'static str {
        match self {
            SvgIcon::Fabric => "fabric",
            SvgIcon::Forge => "forge",
            SvgIcon::NeoForge => "neoforge",
            SvgIcon::Quilt => "quilt",
            SvgIcon::Gamepad => "gamepad",
            SvgIcon::Wifi => "wifi",
            SvgIcon::Clock => "clock",
            SvgIcon::Cpu => "cpu",
            SvgIcon::MemoryStick => "memory-stick",
            SvgIcon::HardDrive => "hard-drive",
            SvgIcon::Download => "download",
            SvgIcon::Upload => "upload",
            SvgIcon::CloudDownload => "cloud-download",
            SvgIcon::CloudUpload => "cloud-upload",
            SvgIcon::Copy => "copy",
            SvgIcon::Check => "check",
            SvgIcon::Pencil => "pencil",
            SvgIcon::ArrowUp => "arrow-up",
            SvgIcon::More => "more",
            SvgIcon::Restart => "restart",
            SvgIcon::FolderOpen => "folder-open",
            SvgIcon::ExternalLink => "external-link",
            SvgIcon::UserRound => "user-round",
            SvgIcon::Puzzle => "puzzle",
            SvgIcon::Plus => "plus",
            SvgIcon::X => "x",
            SvgIcon::Eraser => "eraser",
            SvgIcon::ArrowDown => "arrow-down",
        }
    }

    fn source(self) -> &'static str {
        let light = theme::is_light();
        match self {
            SvgIcon::Fabric => {
                if light {
                    include_str!("assets/icons/light/fabric.svg")
                } else {
                    include_str!("assets/icons/fabric.svg")
                }
            }
            SvgIcon::Forge => {
                if light {
                    include_str!("assets/icons/light/forge.svg")
                } else {
                    include_str!("assets/icons/forge.svg")
                }
            }
            SvgIcon::NeoForge => {
                if light {
                    include_str!("assets/icons/light/neoforge.svg")
                } else {
                    include_str!("assets/icons/neoforge.svg")
                }
            }
            SvgIcon::Quilt => {
                if light {
                    include_str!("assets/icons/light/quilt.svg")
                } else {
                    include_str!("assets/icons/quilt.svg")
                }
            }
            SvgIcon::Gamepad => include_str!("assets/icons/gamepad.svg"),
            SvgIcon::Wifi => include_str!("assets/icons/ui/wifi.svg"),
            SvgIcon::Clock => include_str!("assets/icons/ui/clock.svg"),
            SvgIcon::Cpu => include_str!("assets/icons/ui/cpu.svg"),
            SvgIcon::MemoryStick => include_str!("assets/icons/ui/memory-stick.svg"),
            SvgIcon::HardDrive => include_str!("assets/icons/ui/hard-drive.svg"),
            SvgIcon::Download => include_str!("assets/icons/ui/download.svg"),
            SvgIcon::Upload => include_str!("assets/icons/ui/upload.svg"),
            SvgIcon::CloudDownload => include_str!("assets/icons/ui/cloud-download.svg"),
            SvgIcon::CloudUpload => include_str!("assets/icons/ui/cloud-upload.svg"),
            SvgIcon::Copy => include_str!("assets/icons/ui/copy.svg"),
            SvgIcon::Check => include_str!("assets/icons/ui/check.svg"),
            SvgIcon::Pencil => include_str!("assets/icons/ui/pencil.svg"),
            SvgIcon::ArrowUp => include_str!("assets/icons/ui/arrow-up.svg"),
            SvgIcon::More => include_str!("assets/icons/ui/ellipsis-vertical.svg"),
            SvgIcon::Restart => include_str!("assets/icons/ui/rotate-cw.svg"),
            SvgIcon::FolderOpen => include_str!("assets/icons/ui/folder-open.svg"),
            SvgIcon::ExternalLink => include_str!("assets/icons/ui/external-link.svg"),
            SvgIcon::UserRound => include_str!("assets/icons/ui/user-round.svg"),
            SvgIcon::Puzzle => include_str!("assets/icons/ui/puzzle.svg"),
            SvgIcon::Plus => include_str!("assets/icons/ui/plus.svg"),
            SvgIcon::X => include_str!("assets/icons/ui/x.svg"),
            SvgIcon::Eraser => include_str!("assets/icons/ui/eraser.svg"),
            SvgIcon::ArrowDown => include_str!("assets/icons/ui/arrow-down.svg"),
        }
    }

    fn mono_source(self) -> &'static str {
        match self {
            SvgIcon::Fabric => include_str!("assets/icons/mono/fabric.svg"),
            SvgIcon::Forge => include_str!("assets/icons/mono/forge.svg"),
            SvgIcon::NeoForge => include_str!("assets/icons/mono/neoforge.svg"),
            SvgIcon::Quilt => include_str!("assets/icons/mono/quilt.svg"),
            SvgIcon::Gamepad => include_str!("assets/icons/gamepad.svg"),
            SvgIcon::Wifi => include_str!("assets/icons/ui/wifi.svg"),
            SvgIcon::Clock => include_str!("assets/icons/ui/clock.svg"),
            SvgIcon::Cpu => include_str!("assets/icons/ui/cpu.svg"),
            SvgIcon::MemoryStick => include_str!("assets/icons/ui/memory-stick.svg"),
            SvgIcon::HardDrive => include_str!("assets/icons/ui/hard-drive.svg"),
            SvgIcon::Download => include_str!("assets/icons/ui/download.svg"),
            SvgIcon::Upload => include_str!("assets/icons/ui/upload.svg"),
            SvgIcon::CloudDownload => include_str!("assets/icons/ui/cloud-download.svg"),
            SvgIcon::CloudUpload => include_str!("assets/icons/ui/cloud-upload.svg"),
            SvgIcon::Copy => include_str!("assets/icons/ui/copy.svg"),
            SvgIcon::Check => include_str!("assets/icons/ui/check.svg"),
            SvgIcon::Pencil => include_str!("assets/icons/ui/pencil.svg"),
            SvgIcon::ArrowUp => include_str!("assets/icons/ui/arrow-up.svg"),
            SvgIcon::More => include_str!("assets/icons/ui/ellipsis-vertical.svg"),
            SvgIcon::Restart => include_str!("assets/icons/ui/rotate-cw.svg"),
            SvgIcon::FolderOpen => include_str!("assets/icons/ui/folder-open.svg"),
            SvgIcon::ExternalLink => include_str!("assets/icons/ui/external-link.svg"),
            SvgIcon::UserRound => include_str!("assets/icons/ui/user-round.svg"),
            SvgIcon::Puzzle => include_str!("assets/icons/ui/puzzle.svg"),
            SvgIcon::Plus => include_str!("assets/icons/ui/plus.svg"),
            SvgIcon::X => include_str!("assets/icons/ui/x.svg"),
            SvgIcon::Eraser => include_str!("assets/icons/ui/eraser.svg"),
            SvgIcon::ArrowDown => include_str!("assets/icons/ui/arrow-down.svg"),
        }
    }
}

fn svg_icon_texture(
    app: &mut App,
    ctx: &egui::Context,
    icon: SvgIcon,
    color: Option<Color32>,
) -> Option<egui::TextureId> {
    let color_key = match color {
        Some(color) => format!("{:02x}{:02x}{:02x}", color.r(), color.g(), color.b()),
        None => "native".to_owned(),
    };
    let cache_key = format!(
        "svg-icon:{}:{}:{color_key}",
        icon.key(),
        if theme::is_light() { "light" } else { "dark" }
    );
    if let Some(texture) = app.textures.get(&cache_key) {
        return Some(texture.id());
    }
    let mut source = match color {
        Some(_) => icon.mono_source().to_owned(),
        None => icon.source().to_owned(),
    };
    if color.is_some() {
        source = source.replace("currentColor", &format!("#{color_key}"));
    }
    let tree = resvg::usvg::Tree::from_str(&source, &resvg::usvg::Options::default()).ok()?;
    let size = 64u32;
    let mut pixmap = resvg::tiny_skia::Pixmap::new(size, size)?;
    let scale = size as f32 / 24.0;
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    let image =
        egui::ColorImage::from_rgba_premultiplied([size as usize, size as usize], pixmap.data());
    let texture = ctx.load_texture(cache_key.clone(), image, egui::TextureOptions::LINEAR);
    let id = texture.id();
    app.textures.insert(cache_key, texture);
    Some(id)
}

fn paint_svg_icon(app: &mut App, ui: &Ui, rect: Rect, icon: SvgIcon, color: Option<Color32>) {
    if let Some(texture) = svg_icon_texture(app, ui.ctx(), icon, color) {
        egui::Image::new(egui::load::SizedTexture::new(texture, rect.size())).paint_at(ui, rect);
    }
}

fn paint_svg_in_painter(
    app: &mut App,
    painter: &egui::Painter,
    rect: Rect,
    icon: SvgIcon,
    color: Color32,
) {
    if let Some(texture) = svg_icon_texture(app, painter.ctx(), icon, Some(color)) {
        painter.image(
            texture,
            rect,
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
            Color32::WHITE,
        );
    }
}

fn blend_color(fg: Color32, alpha: f32, bg: Color32) -> Color32 {
    let a = alpha.clamp(0.0, 1.0);
    let mix = |f: u8, b: u8| (f as f32 * a + b as f32 * (1.0 - a)).round() as u8;
    Color32::from_rgb(
        mix(fg.r(), bg.r()),
        mix(fg.g(), bg.g()),
        mix(fg.b(), bg.b()),
    )
}

fn page_scroll_track() -> Color32 {
    blend_color(theme::card(), 0.55, theme::bg())
}

fn page_scroll_handle() -> Color32 {
    blend_color(theme::muted(), 0.32, theme::bg())
}

fn page_scroll_handle_hover() -> Color32 {
    blend_color(theme::muted(), 0.5, theme::bg())
}

fn page_scroll_handle_active() -> Color32 {
    blend_color(theme::muted(), 0.68, theme::bg())
}

fn page_scroll_style(base: &egui::Style) -> egui::Style {
    let mut style = base.clone();
    style.spacing.scroll = egui::style::ScrollStyle::solid();
    style.spacing.scroll.bar_width = 8.0;
    style.spacing.scroll.handle_min_length = 28.0;
    style.spacing.scroll.bar_inner_margin = 3.0;
    style.spacing.scroll.bar_outer_margin = 3.0;
    style.spacing.scroll.dormant_handle_opacity = 1.0;
    style.spacing.scroll.active_handle_opacity = 1.0;
    style.spacing.scroll.interact_handle_opacity = 1.0;
    style.spacing.scroll.dormant_background_opacity = 1.0;
    style.spacing.scroll.active_background_opacity = 1.0;
    style.spacing.scroll.interact_background_opacity = 1.0;
    style.visuals.extreme_bg_color = page_scroll_track();
    style.visuals.widgets.inactive.bg_fill = page_scroll_handle();
    style.visuals.widgets.hovered.bg_fill = page_scroll_handle_hover();
    style.visuals.widgets.active.bg_fill = page_scroll_handle_active();
    style
}

fn page_scroll_style_float(base: &egui::Style) -> egui::Style {
    let mut style = page_scroll_style(base);
    // Overlay the bar so it never takes width away from the page content.
    style.spacing.scroll.floating = true;
    style.spacing.scroll.floating_width = 8.0;
    style.spacing.scroll.floating_allocated_width = 0.0;
    style.spacing.scroll.bar_outer_margin = 2.0;
    style.spacing.scroll.dormant_handle_opacity = 1.0;
    style.spacing.scroll.active_handle_opacity = 1.0;
    style.spacing.scroll.interact_handle_opacity = 1.0;
    style.spacing.scroll.dormant_background_opacity = 1.0;
    style.spacing.scroll.active_background_opacity = 1.0;
    style.spacing.scroll.interact_background_opacity = 1.0;
    style
}

pub fn draw(app: &mut App, ctx: &egui::Context) {
    let screen = ctx.screen_rect();

    egui::TopBottomPanel::top("title_bar")
        .exact_height(48.0)
        .show_separator_line(false)
        .frame(
            egui::Frame::none()
                .fill(ASTRAL_BG)
                .inner_margin(Margin::same(0.0)),
        )
        .show(ctx, |ui| title_bar(app, ui));

    egui::SidePanel::left("sidebar")
        .exact_width(64.0)
        .resizable(false)
        .show_separator_line(false)
        .frame(
            egui::Frame::none()
                .fill(ASTRAL_BG)
                .inner_margin(Margin::same(0.0)),
        )
        .show(ctx, |ui| sidebar(app, ui));

    egui::SidePanel::right("right_panel")
        .exact_width(300.0)
        .resizable(false)
        .show_separator_line(false)
        .frame(
            egui::Frame::none()
                .fill(theme::panel())
                .inner_margin(Margin::symmetric(20.0, 16.0)),
        )
        .show(ctx, |ui| right_panel(app, ui));

    egui::CentralPanel::default()
        .frame(
            egui::Frame::none()
                .fill(theme::bg())
                .rounding(egui::Rounding {
                    nw: 20.0,
                    ..Default::default()
                })
                .inner_margin(Margin::same(0.0)),
        )
        .show(ctx, |ui| {
            let base_page = match app.page {
                Page::Create | Page::Settings => app.previous_page.unwrap_or(Page::Home),
                page => page,
            };
            match base_page {
                Page::Home => home_page(app, ui),
                Page::Library => library_page(app, ui),
                Page::Instance => instance_page(app, ui),
                _ => home_page(app, ui),
            }
        });

    match app.page {
        Page::Create => create_modal_overlay(app, ctx),
        Page::Settings => settings_modal_overlay(app, ctx),
        _ => {}
    }
    if app.instance_draft.is_some() {
        instance_settings_overlay(app, ctx);
    }
    if app.server_settings_open {
        server_settings_overlay(app, ctx);
    }
    if app.files_new_folder.is_some() || app.files_rename.is_some() || app.files_delete.is_some() {
        files_modal_overlay(app, ctx);
    }
    if app.account_modal {
        account_modal_overlay(app, ctx);
    }
    if app.content_version_picker.is_some() {
        content_version_modal(app, ctx);
    }
    if app.content_delete.is_some() {
        content_delete_overlay(app, ctx);
    }

    // Subtle border between the main area and the right panel.
    let x = screen.right() - 300.0;
    ctx.layer_painter(egui::LayerId::new(
        egui::Order::Background,
        Id::new("panel_border"),
    ))
    .vline(
        x,
        (screen.top() + 48.0)..=screen.bottom(),
        Stroke::new(1.0, ASTRAL_SURFACE_4),
    );

    window_resize_handles(ctx);
}

// ---------------------------------------------------------------------------
// Chrome
// ---------------------------------------------------------------------------

fn sidebar(app: &mut App, ui: &mut Ui) {
    ui.vertical_centered(|ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        if nav_button(
            app,
            ui,
            AstralIcon::Home,
            app.page == Page::Home,
            tr("Home"),
            None,
        )
        .clicked()
        {
            app.go_home();
        }
        if nav_button(
            app,
            ui,
            AstralIcon::Library,
            app.page == Page::Library,
            tr("Library"),
            None,
        )
        .clicked()
        {
            app.selected = None;
            app.previous_page = None;
            app.page = Page::Library;
        }

        sidebar_divider(ui);

        // Leave room for the plus + settings footer; the instance list
        // itself fills the rest of the rail.
        let list_height = (ui.available_height() - 125.0).max(60.0);
        let instances = app.data.instances.clone();
        ScrollArea::vertical()
            .id_salt("sidebar_instances")
            .max_height(list_height)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    for inst in &instances {
                        sidebar_instance(app, ui, inst, false);
                    }
                    if app.page == Page::Create {
                        let mut draft = Instance::new(
                            app.create.name.clone(),
                            app.create.mc.clone(),
                            app.create.loader,
                            app.create.loader_version.clone(),
                        );
                        draft.id = "sidebar-draft".to_owned();
                        draft.icon_seed = app.create.icon_seed;
                        draft.icon_path = app.create.icon_path.clone();
                        sidebar_instance(app, ui, &draft, true);
                    }
                });
            });
    });

    ui.with_layout(Layout::bottom_up(Align::Center), |ui| {
        ui.add_space(8.0);
        if nav_button(app, ui, AstralIcon::Settings, false, tr("Settings"), None).clicked() {
            app.open_settings();
        }
        ui.add_space(4.0);
        if nav_button(
            app,
            ui,
            AstralIcon::Plus,
            false,
            tr("Create instance"),
            None,
        )
        .clicked()
        {
            app.open_create();
        }
        ui.add_space(8.0);
        let (line, _) = ui.allocate_exact_size(vec2(32.0, 1.0), Sense::hover());
        ui.painter()
            .rect_filled(line, Rounding::ZERO, ASTRAL_SURFACE_5);
    });
}

fn sidebar_instance(app: &mut App, ui: &mut Ui, inst: &Instance, draft: bool) {
    let (rect, resp) = ui.allocate_exact_size(vec2(48.0, 48.0), Sense::click());
    let selected =
        !draft && app.page == Page::Instance && app.selected.as_deref() == Some(inst.id.as_str());
    if selected {
        ui.painter().circle_filled(
            rect.center(),
            24.0,
            blend_color(ASTRAL_GREEN, 0.25, ASTRAL_BG),
        );
    } else if draft {
        ui.painter().circle_filled(
            rect.center(),
            24.0,
            blend_color(ASTRAL_GREEN, 0.12, ASTRAL_BG),
        );
    } else if resp.hovered() {
        ui.painter()
            .circle_filled(rect.center(), 24.0, ASTRAL_SURFACE_4);
    }

    let avatar_rect = Rect::from_center_size(rect.center(), vec2(30.0, 30.0));
    let texture = inst
        .icon_path
        .as_deref()
        .and_then(|path| app.texture_for(ui.ctx(), path));
    if let Some(texture) = texture {
        egui::Image::new(egui::load::SizedTexture::new(texture, avatar_rect.size()))
            .rounding(Rounding::same(6.0))
            .paint_at(ui, avatar_rect);
        ui.painter().rect_stroke(
            avatar_rect,
            Rounding::same(6.0),
            Stroke::new(1.0, ASTRAL_SURFACE_5),
        );
    } else {
        let container = Rect::from_center_size(rect.center(), vec2(30.0, 30.0));
        ui.painter()
            .rect_filled(container, Rounding::same(6.0), ASTRAL_SURFACE_4);
        ui.painter().rect_stroke(
            container,
            Rounding::same(6.0),
            Stroke::new(1.0, ASTRAL_SURFACE_5),
        );
        paint_astral_icon(
            app,
            ui,
            Rect::from_center_size(rect.center(), vec2(20.0, 20.0)),
            AstralIcon::CubeWire,
            ASTRAL_PRIMARY,
        );
    }

    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if resp.clicked() && !draft {
        app.open_instance(&inst.id);
    }
    resp.on_hover_text(if draft {
        tr("New instance").to_owned()
    } else {
        inst.name.clone()
    });
}

fn sidebar_divider(ui: &mut Ui) {
    ui.add_space(8.0);
    let (line, _) = ui.allocate_exact_size(vec2(32.0, 1.0), Sense::hover());
    ui.painter()
        .rect_filled(line, Rounding::ZERO, ASTRAL_SURFACE_5);
    ui.add_space(8.0);
}

fn nav_button(
    app: &mut App,
    ui: &mut Ui,
    icon: AstralIcon,
    selected: bool,
    tooltip: &str,
    color_override: Option<Color32>,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(48.0, 48.0), Sense::click());
    let hovered = resp.hovered();
    if selected {
        ui.painter().circle_filled(
            rect.center(),
            24.0,
            blend_color(ASTRAL_GREEN, 0.25, ASTRAL_BG),
        );
    } else if hovered {
        ui.painter()
            .circle_filled(rect.center(), 24.0, ASTRAL_SURFACE_4);
    }
    let color = if selected {
        ASTRAL_GREEN
    } else if let Some(color) = color_override {
        color
    } else if hovered {
        ASTRAL_WHITE
    } else {
        ASTRAL_PRIMARY
    };
    paint_astral_icon(app, ui, rect.shrink(12.0), icon, color);
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.on_hover_text(tooltip)
}

fn title_bar(app: &mut App, ui: &mut Ui) {
    let rect = ui.max_rect();
    let center_y = rect.center().y;
    let painter = ui.painter().clone();
    painter.rect_filled(rect, Rounding::ZERO, ASTRAL_BG);

    let logo_rect = Rect::from_center_size(pos2(rect.left() + 22.0, center_y), vec2(28.0, 28.0));
    paint_logo(&painter, logo_rect);

    let back_rect = Rect::from_center_size(pos2(rect.left() + 58.0, center_y), vec2(28.0, 28.0));
    let forward_rect = Rect::from_center_size(pos2(rect.left() + 92.0, center_y), vec2(28.0, 28.0));
    let back_enabled = app.page != Page::Home;
    let back = window_nav_button(ui, back_rect, Icon::Back, back_enabled, "Back");
    if back.clicked() && back_enabled {
        app.go_home();
    }
    let _forward = window_nav_button(ui, forward_rect, Icon::Forward, false, "Forward");

    let crumbs = breadcrumb_segments(app);
    let mut x = rect.left() + 122.0;
    let clip_right = (rect.right() - 430.0).max(x + 20.0);
    let clipped = ui.painter().with_clip_rect(Rect::from_min_max(
        pos2(rect.left() + 122.0, rect.top()),
        pos2(clip_right, rect.bottom()),
    ));
    let mut home_rect = None;
    for (index, (label, current)) in crumbs.iter().enumerate() {
        let font = if *current {
            theme::semi_font(16.0)
        } else {
            theme::regular_font(16.0)
        };
        let color = if *current {
            ASTRAL_WHITE
        } else {
            ASTRAL_PRIMARY
        };
        let galley = ui.fonts(|fonts| fonts.layout_no_wrap(label.clone(), font, color));
        let text_pos = pos2(x, center_y - galley.size().y / 2.0);
        let segment_rect =
            Rect::from_min_size(pos2(x, center_y - 12.0), vec2(galley.size().x, 24.0));
        if index == 0 {
            home_rect = Some(segment_rect);
        }
        clipped.galley(text_pos, galley.clone(), color);
        x += galley.size().x;
        if index + 1 < crumbs.len() {
            paint_icon(
                &clipped,
                Rect::from_center_size(pos2(x + 12.0, center_y), vec2(16.0, 16.0)),
                Icon::ChevronRight,
                ASTRAL_SECONDARY,
                1.5,
            );
            x += 32.0;
        }
    }
    if let Some(home_rect) = home_rect {
        let resp = ui.interact(home_rect, Id::new("breadcrumb_home"), Sense::click());
        if resp.hovered() && app.page != Page::Home {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if resp.clicked() && app.page != Page::Home {
            app.go_home();
        }
    }

    let (status_text, status_color, status_text_color) = if let Some(running) = &app.running {
        if let Some(inst) = app.data.instance(&running.instance_id) {
            (inst.name.clone(), ASTRAL_GREEN, ASTRAL_WHITE)
        } else {
            (tr("Game running").to_owned(), ASTRAL_GREEN, ASTRAL_WHITE)
        }
    } else {
        (
            tr("No instances running").to_owned(),
            ASTRAL_SECONDARY,
            ASTRAL_SECONDARY,
        )
    };
    let status_galley = ui.fonts(|fonts| {
        fonts.layout_no_wrap(status_text, theme::regular_font(14.0), status_text_color)
    });
    let controls_left = rect.right() - 144.0;
    let pill_width = 12.0 + 8.0 + 8.0 + status_galley.size().x + 12.0;
    let pill = Rect::from_min_size(
        pos2(
            (controls_left - 36.0 - pill_width).max(rect.left() + 220.0),
            center_y - 16.0,
        ),
        vec2(pill_width, 32.0),
    );
    painter.rect_stroke(
        pill,
        Rounding::same(12.0),
        Stroke::new(1.0, ASTRAL_SURFACE_5),
    );
    painter.circle_filled(pos2(pill.left() + 18.0, center_y), 4.0, status_color);
    painter.galley(
        pos2(pill.left() + 30.0, center_y - status_galley.size().y / 2.0),
        status_galley,
        status_text_color,
    );

    let drag_left = (x + 16.0).max(rect.left() + 122.0);
    let drag_right = (pill.left() - 12.0).max(drag_left);
    if drag_right > drag_left {
        let drag = ui.interact(
            Rect::from_min_max(pos2(drag_left, rect.top()), pos2(drag_right, rect.bottom())),
            Id::new("title_bar_drag"),
            Sense::click_and_drag(),
        );
        if drag.drag_started() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        if drag.double_clicked() {
            toggle_window_maximized(ui.ctx());
        }
    }

    let maximized = ui
        .ctx()
        .input(|input| input.viewport().maximized.unwrap_or(false));
    let minimize_rect =
        Rect::from_min_size(pos2(rect.right() - 144.0, rect.top()), vec2(40.0, 48.0));
    let maximize_rect =
        Rect::from_min_size(pos2(rect.right() - 92.0, rect.top()), vec2(40.0, 48.0));
    let close_rect = Rect::from_min_size(pos2(rect.right() - 40.0, rect.top()), vec2(40.0, 48.0));
    if window_control_button(ui, minimize_rect, Icon::Minimize, false, "Minimize") {
        app.minimize_window(ui.ctx());
    }
    if window_control_button(
        ui,
        maximize_rect,
        if maximized {
            Icon::Restore
        } else {
            Icon::Maximize
        },
        false,
        "Maximize",
    ) {
        toggle_window_maximized(ui.ctx());
    }
    if window_control_button(ui, close_rect, Icon::Close, true, "Close") {
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
    }

    painter.hline(
        rect.x_range(),
        rect.bottom() - 0.5,
        Stroke::new(1.0, ASTRAL_SURFACE_4),
    );
}

fn window_nav_button(
    ui: &mut Ui,
    rect: Rect,
    icon: Icon,
    enabled: bool,
    tooltip: &'static str,
) -> Response {
    let resp = ui.interact(
        rect,
        Id::new(("window_nav", tooltip)),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let fill = if resp.hovered() && enabled {
        ASTRAL_SURFACE_5
    } else {
        ASTRAL_SURFACE_4
    };
    ui.painter().circle_filled(rect.center(), 14.0, fill);
    paint_icon(
        ui.painter(),
        rect.shrink(6.0),
        icon,
        if enabled {
            ASTRAL_PRIMARY
        } else {
            Color32::from_rgb(72, 78, 88)
        },
        1.6,
    );
    if resp.hovered() && enabled {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.on_hover_text(tooltip)
}

fn window_control_button(
    ui: &mut Ui,
    rect: Rect,
    icon: Icon,
    close: bool,
    tooltip: &'static str,
) -> bool {
    let resp = ui.interact(rect, Id::new(("window_control", tooltip)), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(
            rect,
            Rounding::ZERO,
            if close { ASTRAL_RED } else { ASTRAL_SURFACE_4 },
        );
    }
    paint_icon(
        ui.painter(),
        Rect::from_center_size(rect.center(), vec2(16.0, 16.0)),
        icon,
        if close && resp.hovered() {
            Color32::BLACK
        } else {
            ASTRAL_PRIMARY
        },
        1.4,
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.on_hover_text(tooltip).clicked()
}

fn toggle_window_maximized(ctx: &egui::Context) {
    let maximized = ctx.input(|input| input.viewport().maximized.unwrap_or(false));
    ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
}

fn breadcrumb_segments(app: &App) -> Vec<(String, bool)> {
    match app.page {
        Page::Home => vec![(tr("Home").to_owned(), true)],
        Page::Library => vec![
            (tr("Home").to_owned(), false),
            (tr("Library").to_owned(), true),
        ],
        Page::Instance => {
            let name = app
                .selected_instance()
                .map(|inst| inst.name)
                .unwrap_or_else(|| tr("Instance").to_owned());
            if app.catalog.is_some() {
                vec![
                    (tr("Home").to_owned(), false),
                    (name, false),
                    (tr("Install content").to_owned(), true),
                ]
            } else {
                vec![
                    (tr("Home").to_owned(), false),
                    (name, false),
                    (tab_name(app.tab).to_owned(), true),
                ]
            }
        }
        Page::Create => vec![
            (tr("Home").to_owned(), false),
            (tr("Create instance").to_owned(), true),
        ],
        Page::Settings => vec![
            (tr("Home").to_owned(), false),
            (tr("Settings").to_owned(), true),
        ],
    }
}

fn window_resize_handles(ctx: &egui::Context) {
    let screen = ctx.screen_rect();
    let edge = 5.0;
    let corner = 10.0;
    let handles: [(Rect, egui::ResizeDirection, egui::CursorIcon); 8] = [
        (
            Rect::from_min_size(screen.min, vec2(screen.width(), edge)),
            egui::ResizeDirection::North,
            egui::CursorIcon::ResizeVertical,
        ),
        (
            Rect::from_min_size(
                pos2(screen.left(), screen.bottom() - edge),
                vec2(screen.width(), edge),
            ),
            egui::ResizeDirection::South,
            egui::CursorIcon::ResizeVertical,
        ),
        (
            Rect::from_min_size(
                pos2(screen.left(), screen.top()),
                vec2(edge, screen.height()),
            ),
            egui::ResizeDirection::West,
            egui::CursorIcon::ResizeHorizontal,
        ),
        (
            Rect::from_min_size(
                pos2(screen.right() - edge, screen.top()),
                vec2(edge, screen.height()),
            ),
            egui::ResizeDirection::East,
            egui::CursorIcon::ResizeHorizontal,
        ),
        (
            Rect::from_min_size(screen.min, vec2(corner, corner)),
            egui::ResizeDirection::NorthWest,
            egui::CursorIcon::ResizeNwSe,
        ),
        (
            Rect::from_min_size(
                pos2(screen.right() - corner, screen.top()),
                vec2(corner, corner),
            ),
            egui::ResizeDirection::NorthEast,
            egui::CursorIcon::ResizeNeSw,
        ),
        (
            Rect::from_min_size(
                pos2(screen.left(), screen.bottom() - corner),
                vec2(corner, corner),
            ),
            egui::ResizeDirection::SouthWest,
            egui::CursorIcon::ResizeNeSw,
        ),
        (
            Rect::from_min_size(
                pos2(screen.right() - corner, screen.bottom() - corner),
                vec2(corner, corner),
            ),
            egui::ResizeDirection::SouthEast,
            egui::CursorIcon::ResizeNwSe,
        ),
    ];
    egui::Area::new(Id::new("window_resize_handles"))
        .order(egui::Order::Foreground)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            for (index, (rect, direction, cursor)) in handles.iter().enumerate() {
                let resp = ui.interact(*rect, Id::new(("window_resize", index)), Sense::drag());
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(*cursor);
                }
                if resp.drag_started() {
                    ui.ctx()
                        .send_viewport_cmd(egui::ViewportCommand::BeginResize(*direction));
                }
            }
        });
}

fn tab_name(tab: InstanceTab) -> &'static str {
    match tab {
        InstanceTab::Content => tr("Content"),
        InstanceTab::Files => tr("Files"),
        InstanceTab::Worlds => tr("Worlds"),
        InstanceTab::Server => tr("Local server"),
        InstanceTab::Logs => tr("Logs"),
    }
}

// ---------------------------------------------------------------------------
// Home
// ---------------------------------------------------------------------------

fn home_page(app: &mut App, ui: &mut Ui) {
    ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.add_space(PAD);
            ui.horizontal(|ui| {
                ui.add_space(PAD);
                ui.vertical(|ui| {
                    ui.set_width((ui.available_width() - PAD).max(200.0));

                    ui.label(
                        RichText::new(tr("Welcome back!"))
                            .font(theme::bold_font(30.0))
                            .color(theme::text()),
                    );
                    ui.add_space(2.0);
                    ui.label(
                        RichText::new(format!("{} {}", tr("Signed in as"), app.data.account))
                            .font(theme::regular_font(13.0))
                            .color(theme::muted()),
                    );
                    ui.add_space(22.0);
                    ui.label(
                        RichText::new(tr("Jump back in"))
                            .font(theme::bold_font(19.0))
                            .color(theme::text()),
                    );
                    ui.add_space(10.0);

                    let mut instances = app.data.instances.clone();
                    instances.sort_by(|a, b| {
                        let ga = a.group.as_deref().unwrap_or("");
                        let gb = b.group.as_deref().unwrap_or("");
                        ga.cmp(gb)
                            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
                    });
                    if instances.is_empty() {
                        empty_home(app, ui);
                    } else {
                        let mut last_group: Option<String> = None;
                        for inst in &instances {
                            let group = inst
                                .group
                                .as_deref()
                                .map(str::trim)
                                .filter(|g| !g.is_empty())
                                .map(str::to_owned);
                            if group != last_group {
                                if let Some(group) = &group {
                                    ui.add_space(6.0);
                                    ui.label(
                                        RichText::new(group.to_uppercase())
                                            .font(theme::semi_font(10.5))
                                            .color(theme::muted()),
                                    );
                                    ui.add_space(4.0);
                                }
                                last_group = group;
                            }
                            instance_card(app, ui, inst);
                            ui.add_space(9.0);
                        }
                    }

                    ui.add_space(20.0);
                    discover_card(ui);
                    ui.add_space(24.0);
                });
            });
        });
}

fn library_page(app: &mut App, ui: &mut Ui) {
    ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.add_space(PAD);
            ui.horizontal(|ui| {
                ui.add_space(PAD);
                ui.vertical(|ui| {
                    ui.set_width((ui.available_width() - PAD).max(200.0));
                    ui.label(
                        RichText::new(tr("Library"))
                            .font(theme::bold_font(30.0))
                            .color(theme::text()),
                    );
                    ui.label(
                        RichText::new(tr("Installed content across all instances."))
                            .font(theme::regular_font(13.0))
                            .color(theme::muted()),
                    );
                    ui.add_space(20.0);

                    let instances = app.data.instances.clone();
                    if instances.is_empty() {
                        ui.label(
                            RichText::new(tr("No instances to show."))
                                .font(theme::regular_font(12.0))
                                .color(theme::muted()),
                        );
                        return;
                    }

                    for inst in &instances {
                        let entries = modrinth::read_entries(&app.paths, inst);
                        let mods = mc::scan_mods(inst, &app.paths);
                        egui::Frame::none()
                            .fill(theme::card())
                            .rounding(Rounding::same(11.0))
                            .stroke(Stroke::new(1.0, theme::border_soft()))
                            .inner_margin(Margin::same(12.0))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    let (thumb, _) =
                                        ui.allocate_exact_size(vec2(42.0, 42.0), Sense::hover());
                                    let painter = ui.painter().clone();
                                    paint_instance_icon(app, ui, &painter, thumb, inst);
                                    ui.add_space(10.0);
                                    ui.vertical(|ui| {
                                        ui.label(
                                            RichText::new(&inst.name)
                                                .font(theme::semi_font(14.0))
                                                .color(theme::text()),
                                        );
                                        ui.label(
                                            RichText::new(inst.meta_line())
                                                .font(theme::regular_font(10.5))
                                                .color(theme::muted()),
                                        );
                                    });
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if secondary_button(ui, tr("Open instance")).clicked() {
                                            app.open_instance(&inst.id);
                                        }
                                    });
                                });
                            });
                        ui.add_space(8.0);

                        if entries.is_empty() && mods.is_empty() {
                            ui.label(
                                RichText::new(tr("No content installed in this instance."))
                                    .font(theme::regular_font(11.0))
                                    .color(theme::dim()),
                            );
                        } else {
                            for entry in &entries {
                                let (rect, resp) = ui.allocate_exact_size(
                                    vec2(ui.available_width(), 40.0),
                                    Sense::click(),
                                );
                                ui.painter().rect_filled(
                                    rect,
                                    Rounding::same(8.0),
                                    if resp.hovered() {
                                        theme::card_hover()
                                    } else {
                                        theme::card()
                                    },
                                );
                                let tile = Rect::from_min_size(
                                    rect.min + vec2(10.0, 8.0),
                                    vec2(24.0, 24.0),
                                );
                                let color = Color32::from_rgb(
                                    35 + (entry.title.len() as u8 % 30),
                                    55 + (entry.title.len() as u8 % 40),
                                    55 + (entry.title.len() as u8 % 35),
                                );
                                ui.painter().rect_filled(tile, Rounding::same(6.0), color);
                                ui.painter().text(
                                    tile.center(),
                                    Align2::CENTER_CENTER,
                                    entry
                                        .title
                                        .chars()
                                        .next()
                                        .unwrap_or('?')
                                        .to_uppercase()
                                        .to_string(),
                                    theme::semi_font(12.0),
                                    theme::text(),
                                );
                                ui.painter().text(
                                    pos2(tile.right() + 10.0, rect.center().y - 7.0),
                                    Align2::LEFT_CENTER,
                                    &entry.title,
                                    theme::regular_font(12.0),
                                    theme::text(),
                                );
                                ui.painter().text(
                                    pos2(tile.right() + 10.0, rect.center().y + 8.0),
                                    Align2::LEFT_CENTER,
                                    format!(
                                        "{}  •  {}",
                                        entry.version_number,
                                        match entry.project_type.as_str() {
                                            "resourcepack" => tr("Resource pack"),
                                            "shader" => tr("Shader"),
                                            "datapack" => tr("Datapack"),
                                            _ => tr("Mod"),
                                        }
                                    ),
                                    theme::regular_font(9.5),
                                    theme::muted(),
                                );
                                if resp.hovered() {
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                }
                                if resp.clicked() {
                                    app.open_instance(&inst.id);
                                }
                                ui.add_space(4.0);
                            }
                            if !mods.is_empty() {
                                ui.label(
                                    RichText::new(format!(
                                        "{} {}",
                                        mods.len(),
                                        tr("mods in the mods folder")
                                    ))
                                    .font(theme::regular_font(10.5))
                                    .color(theme::dim()),
                                );
                            }
                        }
                        ui.add_space(16.0);
                    }
                    ui.add_space(12.0);
                });
            });
        });
}

fn empty_home(app: &mut App, ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 120.0), Sense::hover());
    ui.painter()
        .rect_filled(rect, Rounding::same(12.0), theme::card());
    ui.painter().rect_stroke(
        rect,
        Rounding::same(12.0),
        Stroke::new(1.0, theme::border_soft()),
    );
    ui.painter().text(
        rect.center() - vec2(0.0, 10.0),
        Align2::CENTER_CENTER,
        tr("No instances yet"),
        theme::semi_font(16.0),
        theme::text(),
    );
    ui.painter().text(
        rect.center() + vec2(0.0, 14.0),
        Align2::CENTER_CENTER,
        tr("Create your first Minecraft instance to get started"),
        theme::regular_font(12.0),
        theme::muted(),
    );
    let _ = app;
}

fn instance_card(app: &mut App, ui: &mut Ui, inst: &Instance) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(width, 84.0), Sense::hover());
    let pointer = ui.input(|i| i.pointer.hover_pos());
    let card_hovered = pointer.map(|p| rect.contains(p)).unwrap_or(false);
    let painter = ui.painter().clone();
    painter.rect_filled(
        rect,
        Rounding::same(12.0),
        if card_hovered {
            theme::card_hover()
        } else {
            theme::card()
        },
    );
    painter.rect_stroke(
        rect,
        Rounding::same(12.0),
        Stroke::new(1.0, theme::border_soft()),
    );

    let thumb = Rect::from_min_size(rect.min + vec2(13.0, 13.0), vec2(58.0, 58.0));
    paint_instance_icon(app, ui, &painter, thumb, inst);

    let running = app
        .running
        .as_ref()
        .map(|r| r.instance_id == inst.id)
        .unwrap_or(false);
    let installing = app.install_for(&inst.id).is_some();

    let play_w = 96.0;
    let play_rect = Rect::from_center_size(
        pos2(rect.right() - 14.0 - play_w / 2.0, rect.center().y),
        vec2(play_w, 36.0),
    );
    let kebab_rect = Rect::from_center_size(
        pos2(play_rect.left() - 22.0, rect.center().y),
        vec2(26.0, 32.0),
    );

    let text_clip = Rect::from_min_max(
        pos2(thumb.right() + 14.0, rect.top()),
        pos2(kebab_rect.left() - 8.0, rect.bottom()),
    );
    let text_painter = painter.with_clip_rect(text_clip);
    text_painter.text(
        pos2(thumb.right() + 14.0, rect.top() + 28.0),
        Align2::LEFT_CENTER,
        &inst.name,
        theme::semi_font(16.0),
        theme::text(),
    );

    let played = if running {
        tr("Running now").to_owned()
    } else if let Some(last) = inst.last_played {
        format!("{} {}", tr("Played"), format_relative(last))
    } else {
        tr("Never played").to_owned()
    };
    let meta = format!("{}  •  {}", played, inst.meta_line());
    text_painter.text(
        pos2(thumb.right() + 14.0, rect.top() + 50.0),
        Align2::LEFT_CENTER,
        &meta,
        theme::regular_font(12.0),
        theme::muted(),
    );

    let (label, enabled) = if running {
        (tr("■  Stop"), true)
    } else if installing {
        (tr("Installing…"), false)
    } else {
        (tr("▶  Play"), true)
    };
    let play_resp = accent_button_at(
        ui,
        play_rect,
        label,
        enabled,
        if running {
            theme::red()
        } else {
            theme::accent()
        },
        if running {
            Color32::WHITE
        } else {
            theme::on_accent()
        },
        Some(("card_play", &inst.id)),
    );
    if play_resp.clicked() {
        if running {
            app.stop_game();
        } else {
            app.start_game(&inst.id);
        }
        return;
    }

    let kebab_resp = ui.interact(kebab_rect, Id::new(("kebab", &inst.id)), Sense::click());
    if kebab_resp.hovered() {
        painter.rect_filled(kebab_rect, Rounding::same(8.0), theme::card_active());
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    for i in 0..3 {
        painter.circle_filled(
            pos2(
                kebab_rect.center().x,
                kebab_rect.center().y - 6.0 + i as f32 * 6.0,
            ),
            1.6,
            theme::muted(),
        );
    }
    if kebab_resp.clicked() {
        app.open_instance(&inst.id);
        return;
    }

    let click_rect = Rect::from_min_max(rect.min, pos2(kebab_rect.left() - 4.0, rect.max.y));
    let resp = ui.interact(click_rect, Id::new(("card", &inst.id)), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if resp.clicked() {
        app.open_instance(&inst.id);
    }
}

fn discover_card(ui: &mut Ui) {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 86.0), Sense::click());
    let painter = ui.painter();
    painter.rect_filled(
        rect,
        Rounding::same(12.0),
        if resp.hovered() {
            theme::card_hover()
        } else {
            theme::card()
        },
    );
    painter.rect_stroke(
        rect,
        Rounding::same(12.0),
        Stroke::new(1.0, theme::border_soft()),
    );

    let icon_rect =
        Rect::from_center_size(pos2(rect.left() + 40.0, rect.center().y), vec2(36.0, 36.0));
    painter.rect_filled(
        icon_rect,
        Rounding::same(10.0),
        Color32::from_rgb(28, 46, 35),
    );
    paint_icon(
        painter,
        icon_rect.shrink(10.0),
        Icon::Search,
        theme::accent(),
        1.8,
    );
    painter.text(
        pos2(rect.left() + 70.0, rect.center().y - 10.0),
        Align2::LEFT_CENTER,
        tr("Discover a modpack"),
        theme::semi_font(15.0),
        theme::text(),
    );
    painter.text(
        pos2(rect.left() + 70.0, rect.center().y + 10.0),
        Align2::LEFT_CENTER,
        tr("Browse thousands of Modrinth modpacks and worlds"),
        theme::regular_font(12.0),
        theme::muted(),
    );
    paint_icon(
        painter,
        Rect::from_center_size(pos2(rect.right() - 26.0, rect.center().y), vec2(18.0, 18.0)),
        Icon::Forward,
        theme::muted(),
        1.6,
    );
    if resp.clicked() {
        ui.ctx()
            .open_url(egui::OpenUrl::new_tab("https://modrinth.com/modpacks"));
    }
}

// ---------------------------------------------------------------------------
// Right panel
// ---------------------------------------------------------------------------

fn right_panel(app: &mut App, ui: &mut Ui) {
    if app.catalog.is_some() {
        catalog_filters_sidebar(app, ui);
        return;
    }
    ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.add_space(6.0);
            ui.label(
                RichText::new(tr("PLAYING AS"))
                    .font(theme::semi_font(10.5))
                    .color(theme::muted()),
            );
            ui.add_space(6.0);
            account_card(app, ui);
            if app.account_menu {
                ui.add_space(6.0);
                account_menu(app, ui);
            }
            ui.add_space(10.0);

            ui.add_space(16.0);
            ui.separator();
            ui.add_space(14.0);

            placeholder_banner(ui, "Мб ещё что-то", 132.0);
            ui.add_space(10.0);
            placeholder_banner(ui, "Мб ещё что-то", 132.0);

            ui.add_space(16.0);
            panel_notifications(app, ui);

            ui.add_space(18.0);
            ui.label(
                RichText::new(format!("Ferrum Launcher v{}", env!("CARGO_PKG_VERSION")))
                    .font(theme::regular_font(11.0))
                    .color(theme::dim()),
            );
            ui.add_space(8.0);
        });
}

fn catalog_filters_sidebar(app: &mut App, ui: &mut Ui) {
    use crate::app::CatalogSource;
    let Some(catalog) = app.catalog.clone() else {
        return;
    };
    let Some(inst) = app.data.instance(&catalog.instance_id).cloned() else {
        return;
    };
    let mut new_source: Option<CatalogSource> = None;
    let mut new_category: Option<Option<String>> = None;
    let mut reset = false;

    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(tr("Filters"))
                .font(theme::semi_font(16.0))
                .color(theme::text()),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if content_text_action(ui, tr("Reset"), theme::muted()).clicked() {
                reset = true;
            }
        });
    });
    ui.add_space(10.0);

    let normal_style: egui::Style = ui.style().as_ref().clone();
    ui.set_style(page_scroll_style(&normal_style));
    ScrollArea::vertical()
        .id_salt("catalog_filters")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.set_style(normal_style.clone());

            catalog_section_label(ui, tr("Source"));
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 4.0);
                if content_filter_chip(ui, "Modrinth", catalog.source == CatalogSource::Modrinth)
                    .clicked()
                {
                    new_source = Some(CatalogSource::Modrinth);
                }
                if content_filter_chip(
                    ui,
                    "CurseForge",
                    catalog.source == CatalogSource::CurseForge,
                )
                .clicked()
                {
                    new_source = Some(CatalogSource::CurseForge);
                }
            });
            ui.add_space(12.0);
            ui.separator();
            ui.add_space(12.0);

            catalog_section_label(ui, tr("Game version"));
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                catalog_locked_chip(ui, &inst.mc);
            });
            ui.add_space(5.0);
            ui.label(
                RichText::new(tr("From the instance"))
                    .font(theme::regular_font(10.5))
                    .color(theme::dim()),
            );
            ui.add_space(12.0);
            ui.separator();
            ui.add_space(12.0);

            catalog_section_label(ui, tr("Loader"));
            ui.add_space(6.0);
            let loader = if inst.loader_version.is_empty() {
                inst.loader.name().to_owned()
            } else {
                format!("{} {}", inst.loader.name(), inst.loader_version)
            };
            ui.horizontal(|ui| {
                catalog_locked_chip(ui, &loader);
            });
            ui.add_space(5.0);
            ui.label(
                RichText::new(tr("From the instance"))
                    .font(theme::regular_font(10.5))
                    .color(theme::dim()),
            );
            ui.add_space(12.0);
            ui.separator();
            ui.add_space(12.0);

            catalog_section_label(ui, tr("Categories"));
            ui.add_space(6.0);
            if catalog.source == CatalogSource::Modrinth {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(6.0, 4.0);
                    if content_filter_chip(ui, tr("All categories"), catalog.category.is_none())
                        .clicked()
                    {
                        new_category = Some(None);
                    }
                    for (slug, label) in catalog_categories(&catalog.project_type) {
                        if content_filter_chip(
                            ui,
                            tr(label),
                            catalog.category.as_deref() == Some(*slug),
                        )
                        .clicked()
                        {
                            new_category = Some(Some((*slug).to_owned()));
                        }
                    }
                });
            } else if catalog.categories.is_empty() {
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
                    paint_spinner(
                        ui.painter(),
                        rect,
                        ui.input(|i| i.time) as f32,
                        theme::accent(),
                    );
                    ui.label(
                        RichText::new(tr("Loading categories…"))
                            .font(theme::regular_font(11.0))
                            .color(theme::muted()),
                    );
                });
            } else {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(6.0, 4.0);
                    if content_filter_chip(ui, tr("All categories"), catalog.category.is_none())
                        .clicked()
                    {
                        new_category = Some(None);
                    }
                    for (id, label) in &catalog.categories {
                        if content_filter_chip(
                            ui,
                            &translated_curseforge_category(label),
                            catalog.category.as_deref() == Some(id),
                        )
                        .clicked()
                        {
                            new_category = Some(Some(id.clone()));
                        }
                    }
                });
            }
            ui.add_space(8.0);
        });
    ui.set_style(normal_style);

    if reset {
        new_source = Some(CatalogSource::Modrinth);
        new_category = Some(None);
    }
    if new_source.is_some() || new_category.is_some() {
        if let Some(catalog) = app.catalog.as_mut() {
            if let Some(source) = new_source {
                catalog.source = source;
                catalog.category = None;
            }
            if let Some(category) = new_category {
                catalog.category = category;
            }
            catalog.page = 0;
            catalog.project = None;
        }
        app.catalog_search();
    }
}

fn account_menu(app: &mut App, ui: &mut Ui) {
    let accounts = app.data.accounts.clone();
    egui::Frame::none()
        .fill(theme::panel())
        .stroke(Stroke::new(1.0, theme::border()))
        .rounding(Rounding::same(10.0))
        .inner_margin(Margin::same(6.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            for account in &accounts {
                let active = app.data.account == *account;
                let (rect, resp) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::click());
                if resp.hovered() {
                    ui.painter()
                        .rect_filled(rect, Rounding::same(7.0), theme::card_hover());
                }
                if active {
                    ui.painter().rect_filled(
                        Rect::from_min_size(rect.min + vec2(4.0, 8.0), vec2(3.0, 18.0)),
                        Rounding::same(2.0),
                        theme::accent(),
                    );
                }
                paint_avatar(
                    ui.painter(),
                    Rect::from_min_size(rect.min + vec2(12.0, 7.0), vec2(20.0, 20.0)),
                    account,
                );
                ui.painter().text(
                    pos2(rect.left() + 40.0, rect.center().y),
                    Align2::LEFT_CENTER,
                    account,
                    theme::regular_font(12.0),
                    if active {
                        theme::text()
                    } else {
                        theme::muted()
                    },
                );
                if accounts.len() > 1 {
                    let delete_rect = Rect::from_center_size(
                        pos2(rect.right() - 16.0, rect.center().y),
                        vec2(20.0, 20.0),
                    );
                    if ui
                        .interact(
                            delete_rect,
                            Id::new(("account_delete", account)),
                            Sense::click(),
                        )
                        .clicked()
                    {
                        app.delete_account(account);
                    }
                }
                if resp.clicked() {
                    app.switch_account(account);
                }
            }
            ui.separator();
            if menu_row(ui, tr("Add account"), Icon::Plus).clicked() {
                app.account_buf.clear();
                app.account_modal = true;
                app.account_menu = false;
            }
            if menu_row(ui, tr("Edit nickname"), Icon::Sliders).clicked() {
                app.account_buf = app.data.account.clone();
                app.account_modal = true;
                app.account_menu = false;
            }
        });
}

fn menu_row(ui: &mut Ui, label: &str, icon: Icon) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::click());
    if resp.hovered() {
        ui.painter()
            .rect_filled(rect, Rounding::same(7.0), theme::card_hover());
    }
    paint_icon(
        ui.painter(),
        Rect::from_min_size(rect.min + vec2(12.0, 8.0), vec2(18.0, 18.0)),
        icon,
        theme::muted(),
        1.5,
    );
    ui.painter().text(
        pos2(rect.left() + 40.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        theme::regular_font(12.0),
        theme::text(),
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

fn account_card(app: &mut App, ui: &mut Ui) {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 64.0), Sense::click());
    let hovered = resp.hovered();
    let painter = ui.painter();
    painter.rect_filled(
        rect,
        Rounding::same(11.0),
        if hovered {
            theme::card_hover()
        } else {
            theme::card()
        },
    );
    painter.rect_stroke(
        rect,
        Rounding::same(11.0),
        Stroke::new(1.0, theme::border_soft()),
    );

    let avatar = Rect::from_min_size(rect.min + vec2(12.0, 13.0), vec2(38.0, 38.0));
    paint_avatar(painter, avatar, &app.data.account);
    painter.text(
        pos2(avatar.right() + 12.0, rect.center().y - 9.0),
        Align2::LEFT_CENTER,
        &app.data.account,
        theme::semi_font(14.5),
        theme::text(),
    );
    painter.text(
        pos2(avatar.right() + 12.0, rect.center().y + 10.0),
        Align2::LEFT_CENTER,
        tr("Offline account"),
        theme::regular_font(11.5),
        theme::muted(),
    );
    paint_icon(
        painter,
        Rect::from_center_size(pos2(rect.right() - 18.0, rect.center().y), vec2(16.0, 16.0)),
        Icon::ChevronDown,
        theme::muted(),
        1.5,
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if resp.clicked() {
        app.account_menu = !app.account_menu;
        app.account_editing = false;
        app.account_buf = app.data.account.clone();
    }
}

fn panel_notifications(app: &mut App, ui: &mut Ui) {
    if let Some(notice) = &app.notice {
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 42.0), Sense::click());
        ui.painter()
            .rect_filled(rect, Rounding::same(9.0), theme::card());
        ui.painter().rect_stroke(
            rect,
            Rounding::same(9.0),
            Stroke::new(
                1.0,
                if notice.error {
                    theme::red()
                } else {
                    theme::accent()
                },
            ),
        );
        paint_icon(
            ui.painter(),
            Rect::from_min_size(rect.min + vec2(12.0, 12.0), vec2(18.0, 18.0)),
            if notice.error {
                Icon::Close
            } else {
                Icon::Check
            },
            if notice.error {
                theme::red()
            } else {
                theme::accent()
            },
            1.6,
        );
        ui.painter().text(
            pos2(rect.left() + 40.0, rect.center().y),
            Align2::LEFT_CENTER,
            &notice.text,
            theme::regular_font(11.5),
            if notice.error {
                theme::red()
            } else {
                theme::text()
            },
        );
        if resp.clicked() {
            app.notice = None;
        } else if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        ui.add_space(6.0);
    }

    if let Some(busy) = app.content_busy.as_ref().filter(|busy| !busy.done) {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 46.0), Sense::hover());
        ui.painter()
            .rect_filled(rect, Rounding::same(9.0), theme::card());
        ui.painter().rect_stroke(
            rect,
            Rounding::same(9.0),
            Stroke::new(1.0, theme::border_soft()),
        );
        paint_spinner(
            ui.painter(),
            Rect::from_min_size(rect.min + vec2(12.0, 14.0), vec2(18.0, 18.0)),
            ui.input(|i| i.time) as f32,
            if busy.error.is_some() {
                theme::red()
            } else {
                theme::accent()
            },
        );
        ui.painter().text(
            pos2(rect.left() + 40.0, rect.center().y),
            Align2::LEFT_CENTER,
            if let Some(error) = &busy.error {
                error.as_str()
            } else {
                busy.title.as_str()
            },
            theme::regular_font(11.0),
            if busy.error.is_some() {
                theme::red()
            } else {
                theme::text()
            },
        );
        ui.add_space(6.0);
    }

    let install = app
        .installs
        .iter()
        .find(|install| !install.done || install.error.is_some())
        .or_else(|| app.installs.first());
    if let Some(install) = install {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 76.0), Sense::hover());
        ui.painter()
            .rect_filled(rect, Rounding::same(9.0), theme::card());
        ui.painter().rect_stroke(
            rect,
            Rounding::same(9.0),
            Stroke::new(1.0, theme::border_soft()),
        );
        ui.painter().text(
            pos2(rect.left() + 12.0, rect.top() + 20.0),
            Align2::LEFT_CENTER,
            &install.instance_name,
            theme::semi_font(11.5),
            theme::text(),
        );
        ui.painter().text(
            pos2(rect.right() - 12.0, rect.top() + 20.0),
            Align2::RIGHT_CENTER,
            &install.phase,
            theme::regular_font(10.0),
            if install.error.is_some() {
                theme::red()
            } else {
                theme::muted()
            },
        );
        let bar = Rect::from_min_size(rect.min + vec2(12.0, 38.0), vec2(rect.width() - 24.0, 6.0));
        ui.painter()
            .rect_filled(bar, Rounding::same(3.0), theme::card_active());
        let fraction = install
            .progress_fraction()
            .max(if install.done { 1.0 } else { 0.03 });
        ui.painter().rect_filled(
            Rect::from_min_size(bar.min, vec2(bar.width() * fraction, bar.height())),
            Rounding::same(3.0),
            if install.error.is_some() {
                theme::red()
            } else {
                theme::accent()
            },
        );
        ui.painter().text(
            pos2(rect.left() + 12.0, rect.bottom() - 16.0),
            Align2::LEFT_CENTER,
            if install.done {
                tr("Installed").to_owned()
            } else {
                format!(
                    "{} / {}",
                    format_bytes(install.current),
                    format_bytes(install.total)
                )
            },
            theme::regular_font(10.0),
            theme::muted(),
        );
        ui.add_space(6.0);
    }
}

fn placeholder_banner(ui: &mut Ui, caption: &str, height: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let painter = ui.painter().with_clip_rect(rect);
    painter.rect_filled(rect, Rounding::same(12.0), theme::card());
    painter.rect_stroke(
        rect,
        Rounding::same(12.0),
        Stroke::new(1.0, theme::border_soft()),
    );
    painter.circle_stroke(
        pos2(rect.right() - 42.0, rect.top() + 42.0),
        30.0,
        Stroke::new(9.0, Color32::from_white_alpha(5)),
    );
    painter.circle_filled(
        pos2(rect.left() + 30.0, rect.bottom() - 30.0),
        20.0,
        Color32::from_white_alpha(4),
    );
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        caption,
        theme::semi_font(14.0),
        theme::muted(),
    );
}

#[allow(dead_code)]
fn news_card(ui: &mut Ui, title: &str, date: &str, c1: Color32, c2: Color32, url: &str) {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 132.0), Sense::click());
    let painter = ui.painter();
    painter.rect_filled(rect, Rounding::same(12.0), c2);
    let clip = painter.with_clip_rect(rect.shrink(1.0));
    let mut mesh = Mesh::default();
    mesh.colored_vertex(rect.left_top(), c1);
    mesh.colored_vertex(rect.right_top(), c1.gamma_multiply(0.7));
    mesh.colored_vertex(rect.right_bottom(), c2);
    mesh.colored_vertex(rect.left_bottom(), c2);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    clip.add(Shape::mesh(mesh));

    clip.circle_stroke(
        pos2(rect.right() - 34.0, rect.top() + 44.0),
        34.0,
        Stroke::new(14.0, Color32::from_white_alpha(10)),
    );
    clip.circle_filled(
        pos2(rect.left() + 30.0, rect.bottom() - 24.0),
        26.0,
        Color32::from_white_alpha(8),
    );

    painter.rect_stroke(
        rect,
        Rounding::same(12.0),
        Stroke::new(1.0, theme::border_soft()),
    );

    let badge = Rect::from_min_size(rect.min + vec2(14.0, 14.0), vec2(46.0, 18.0));
    painter.rect_filled(badge, Rounding::same(9.0), Color32::from_rgb(20, 60, 38));
    painter.text(
        badge.center(),
        Align2::CENTER_CENTER,
        tr("NEWS"),
        theme::semi_font(9.5),
        theme::accent(),
    );

    let galley = painter.layout(
        title.to_owned(),
        theme::semi_font(14.5),
        theme::text(),
        rect.width() - 28.0,
    );
    let title_y = rect.bottom() - 40.0 - galley.size().y;
    painter.galley(pos2(rect.left() + 14.0, title_y), galley, theme::text());
    painter.text(
        pos2(rect.left() + 14.0, rect.bottom() - 20.0),
        Align2::LEFT_CENTER,
        date,
        theme::regular_font(10.5),
        theme::muted(),
    );

    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        painter.rect_stroke(
            rect,
            Rounding::same(12.0),
            Stroke::new(1.0, theme::border()),
        );
    }
    if resp.clicked() {
        ui.ctx().open_url(egui::OpenUrl::new_tab(url));
    }
}

// ---------------------------------------------------------------------------
// Instance page
// ---------------------------------------------------------------------------

fn catalog_categories(project_type: &str) -> &'static [(&'static str, &'static str)] {
    match project_type {
        "resourcepack" => &[
            ("realistic", "Realistic"),
            ("medieval", "Medieval"),
            ("modern", "Modern"),
            ("simplistic", "Simplistic"),
            ("themed", "Themed"),
            ("animation", "Animation"),
            ("fonts", "Fonts"),
            ("16x", "16x"),
            ("32x", "32x"),
            ("64x", "64x"),
            ("128x", "128x"),
            ("256x", "256x"),
        ],
        "shader" => &[
            ("realistic", "Realistic"),
            ("fantasy", "Fantasy"),
            ("cartoon", "Cartoon"),
            ("low", "Low-end"),
            ("high", "High-end"),
            ("performance", "Performance"),
            ("lighting", "Lighting"),
            ("water", "Water"),
        ],
        "datapack" => &[
            ("adventure", "Adventure"),
            ("utility", "Utility"),
            ("worldgen", "Worldgen"),
            ("mobs", "Mobs"),
            ("structures", "Structures"),
            ("gameplay", "Gameplay"),
        ],
        _ => &[
            ("optimization", "Optimization"),
            ("technology", "Technology"),
            ("adventure", "Adventure"),
            ("magic", "Magic"),
            ("decoration", "Decoration"),
            ("library", "Library"),
            ("worldgen", "Worldgen"),
            ("utility", "Utility"),
            ("storage", "Storage"),
            ("food", "Food"),
            ("equipment", "Equipment"),
            ("mobs", "Mobs"),
            ("api", "API"),
        ],
    }
}

fn catalog_type_tabs(ui: &mut Ui, current: &str) -> Option<String> {
    let mut selected = None;
    egui::Frame::none()
        .fill(ASTRAL_HEADER)
        .rounding(Rounding::same(12.0))
        .inner_margin(Margin::symmetric(2.0, 2.0))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(4.0, 0.0);
            ui.horizontal(|ui| {
                for (kind, label) in [
                    ("mod", tr("Mods")),
                    ("resourcepack", tr("Resource packs")),
                    ("datapack", tr("Datapacks")),
                    ("shader", tr("Shaders")),
                ] {
                    let active = current == kind;
                    let font = theme::semi_font(13.0);
                    let text_color = if active {
                        theme::accent()
                    } else {
                        ASTRAL_WHITE
                    };
                    let text_w = ui
                        .fonts(|f| f.layout_no_wrap(label.to_owned(), font.clone(), text_color))
                        .size()
                        .x;
                    let (rect, resp) =
                        ui.allocate_exact_size(vec2(text_w + 26.0, 30.0), Sense::click());
                    if active {
                        ui.painter()
                            .rect_filled(rect, Rounding::same(9.0), ASTRAL_TAB_ACTIVE);
                    } else if resp.hovered() {
                        ui.painter()
                            .rect_filled(rect, Rounding::same(9.0), ASTRAL_CONTROL);
                    }
                    ui.painter().text(
                        rect.center(),
                        Align2::CENTER_CENTER,
                        label,
                        font,
                        text_color,
                    );
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if resp.clicked() {
                        selected = Some(kind.to_owned());
                    }
                }
            });
        });
    selected
}

fn catalog_section_label(ui: &mut Ui, label: &str) {
    ui.label(
        RichText::new(label.to_uppercase())
            .font(theme::semi_font(10.5))
            .color(ASTRAL_HEADER_TEXT),
    );
}

fn catalog_locked_chip(ui: &mut Ui, label: &str) {
    let galley = ui.fonts(|f| {
        f.layout_no_wrap(
            label.to_owned(),
            theme::regular_font(11.0),
            ASTRAL_CHIP_TEXT,
        )
    });
    let (rect, _) = ui.allocate_exact_size(vec2(galley.size().x + 22.0, 24.0), Sense::hover());
    ui.painter()
        .rect_filled(rect, Rounding::same(12.0), ASTRAL_CONTROL);
    ui.painter().rect_stroke(
        rect,
        Rounding::same(12.0),
        Stroke::new(1.0, ASTRAL_SURFACE_5),
    );
    ui.painter().galley(
        pos2(
            rect.center().x - galley.size().x / 2.0,
            rect.center().y - galley.size().y / 2.0,
        ),
        galley,
        ASTRAL_CHIP_TEXT,
    );
}

fn catalog_page_button(ui: &mut Ui, icon: Icon, enabled: bool, salt: &str) -> Response {
    let (rect, _) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::hover());
    let resp = ui.interact(
        rect,
        Id::new(("catalog_page", salt, rect.min.x as i32)),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let fill = if !enabled {
        ASTRAL_HEADER
    } else if resp.hovered() {
        theme::card_hover()
    } else {
        ASTRAL_CONTROL
    };
    ui.painter().rect_filled(rect, Rounding::same(8.0), fill);
    paint_icon(
        ui.painter(),
        Rect::from_center_size(rect.center(), vec2(14.0, 14.0)),
        icon,
        if enabled { theme::text() } else { theme::dim() },
        1.5,
    );
    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

#[derive(Clone, Copy)]
enum ChipIcon {
    Loader(SvgIcon),
    Vector(Icon),
}

fn loader_svg(slug: &str) -> Option<SvgIcon> {
    match slug {
        "fabric" => Some(SvgIcon::Fabric),
        "forge" => Some(SvgIcon::Forge),
        "neoforge" => Some(SvgIcon::NeoForge),
        "quilt" => Some(SvgIcon::Quilt),
        _ => None,
    }
}

fn loader_label(icon: SvgIcon) -> &'static str {
    match icon {
        SvgIcon::Fabric => "Fabric",
        SvgIcon::Forge => "Forge",
        SvgIcon::NeoForge => "NeoForge",
        SvgIcon::Quilt => "Quilt",
        _ => "",
    }
}

fn format_compact_count(value: u64) -> String {
    if value >= 1_000_000 {
        format!("{:.2}M", value as f64 / 1_000_000.0)
    } else if value >= 1_000 {
        format!("{:.1}k", value as f64 / 1_000.0)
    } else {
        value.to_string()
    }
}

fn catalog_results_cards(
    app: &mut App,
    ui: &mut Ui,
    catalog: &crate::app::CatalogState,
    installed: &HashSet<String>,
) {
    if let Some(error) = &catalog.error {
        ui.label(
            RichText::new(error)
                .font(theme::regular_font(12.0))
                .color(theme::red()),
        );
    }

    if catalog.results.is_empty() && !catalog.loading && catalog.error.is_none() {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 130.0), Sense::hover());
        ui.painter()
            .rect_filled(rect, Rounding::same(12.0), theme::card());
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            tr("No results. Try a different query or content type."),
            theme::regular_font(12.0),
            theme::muted(),
        );
    }

    for hit in &catalog.results {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 118.0), Sense::hover());
        let painter = ui.painter().clone();
        let hovered = ui
            .input(|i| i.pointer.hover_pos())
            .map(|p| rect.contains(p))
            .unwrap_or(false);
        painter.rect_filled(
            rect,
            Rounding::same(11.0),
            if hovered {
                theme::card()
            } else {
                theme::panel()
            },
        );
        painter.rect_stroke(
            rect,
            Rounding::same(11.0),
            Stroke::new(
                1.0,
                if hovered {
                    theme::card_hover()
                } else {
                    theme::card()
                },
            ),
        );
        let icon_rect = Rect::from_min_size(rect.min + vec2(14.0, 20.0), vec2(64.0, 64.0));
        paint_catalog_icon(app, ui, &painter, icon_rect, hit, &catalog.icon_paths);

        let text_x = icon_rect.right() + 14.0;
        let text_right = rect.right() - 175.0;
        let text = painter.with_clip_rect(Rect::from_min_max(
            pos2(text_x, rect.top() + 8.0),
            pos2(text_right, rect.top() + 76.0),
        ));

        let title_font = theme::semi_font(14.5);
        let title_width = ui
            .fonts(|f| f.layout_no_wrap(hit.title.clone(), title_font.clone(), theme::text()))
            .size()
            .x;
        text.text(
            pos2(text_x, rect.top() + 22.0),
            Align2::LEFT_CENTER,
            &hit.title,
            title_font.clone(),
            theme::text(),
        );
        if !hit.author.trim().is_empty() {
            text.text(
                pos2(text_x + title_width + 8.0, rect.top() + 23.0),
                Align2::LEFT_CENTER,
                format!("{} {}", tr("by"), hit.author),
                theme::regular_font(10.5),
                theme::muted(),
            );
        }

        let mut description = egui::text::LayoutJob::default();
        description.wrap.max_width = (text_right - text_x).max(80.0);
        description.wrap.max_rows = 2;
        description.wrap.overflow_character = Some('…');
        description.append(
            &hit.description,
            0.0,
            egui::TextFormat {
                font_id: theme::regular_font(11.0),
                color: theme::muted(),
                ..Default::default()
            },
        );
        let description = ui.fonts(|fonts| fonts.layout_job(description));
        painter.galley(pos2(text_x, rect.top() + 38.0), description, theme::muted());

        let stat_font = theme::regular_font(10.5);
        let stat_color = theme::muted();
        let stat_y = rect.top() + 64.0;
        let mut stat_x = rect.right() - 16.0;
        if hit.follows > 0 {
            let text = format_compact_count(hit.follows);
            let width = ui
                .fonts(|f| f.layout_no_wrap(text.clone(), stat_font.clone(), stat_color))
                .size()
                .x;
            painter.text(
                pos2(stat_x, stat_y),
                Align2::RIGHT_CENTER,
                &text,
                stat_font.clone(),
                stat_color,
            );
            paint_icon(
                &painter,
                Rect::from_center_size(pos2(stat_x - width - 8.0, stat_y), vec2(12.0, 12.0)),
                Icon::Heart,
                stat_color,
                1.2,
            );
            stat_x -= width + 8.0 + 12.0;
        }
        if hit.downloads > 0 {
            if hit.follows > 0 {
                stat_x -= 10.0;
            }
            let text = format_compact_count(hit.downloads);
            let width = ui
                .fonts(|f| f.layout_no_wrap(text.clone(), stat_font.clone(), stat_color))
                .size()
                .x;
            painter.text(
                pos2(stat_x, stat_y),
                Align2::RIGHT_CENTER,
                &text,
                stat_font.clone(),
                stat_color,
            );
            paint_icon(
                &painter,
                Rect::from_center_size(pos2(stat_x - width - 8.0, stat_y), vec2(12.0, 12.0)),
                Icon::Download,
                stat_color,
                1.2,
            );
        }

        let chip_font = theme::regular_font(9.5);
        let chip_y = rect.bottom() - 24.0;
        let chip_center_y = chip_y + 10.0;
        let mut chips_right = rect.right() - 16.0;
        if let Some(updated) = crate::model::parse_rfc3339_secs(&hit.date_modified) {
            let text = crate::model::format_relative(updated);
            let width = ui
                .fonts(|f| f.layout_no_wrap(text.clone(), chip_font.clone(), theme::muted()))
                .size()
                .x;
            let right = rect.right() - 16.0;
            painter.text(
                pos2(right, chip_center_y),
                Align2::RIGHT_CENTER,
                &text,
                chip_font.clone(),
                theme::muted(),
            );
            paint_icon(
                &painter,
                Rect::from_center_size(pos2(right - width - 7.0, chip_center_y), vec2(11.0, 11.0)),
                Icon::Clock,
                theme::muted(),
                1.1,
            );
            chips_right = right - width - 7.0 - 11.0 - 10.0;
        }

        let mut chips: Vec<(String, Option<ChipIcon>)> = Vec::new();
        if hit.client_side == "required" || hit.client_side == "optional" {
            chips.push((
                tr("Client side").to_owned(),
                Some(ChipIcon::Vector(Icon::Monitor)),
            ));
        }
        if hit.server_side == "required" || hit.server_side == "optional" {
            chips.push((
                tr("Server side").to_owned(),
                Some(ChipIcon::Vector(Icon::Server)),
            ));
        }
        for slug in &hit.categories {
            let lower = slug.trim().to_lowercase();
            if lower.is_empty()
                || lower == "client"
                || lower == "server"
                || loader_svg(&lower).is_some()
            {
                continue;
            }
            let label = catalog_tag_label(slug);
            if !chips
                .iter()
                .any(|(existing, _)| existing.eq_ignore_ascii_case(&label))
            {
                chips.push((label, None));
            }
        }
        for slug in &hit.categories {
            if let Some(icon) = loader_svg(&slug.to_lowercase()) {
                let label = loader_label(icon);
                if !chips.iter().any(|(existing, _)| existing.as_str() == label) {
                    chips.push((label.to_owned(), Some(ChipIcon::Loader(icon))));
                }
            }
        }
        if chips.is_empty() {
            chips.push((
                match hit.project_type.as_str() {
                    "resourcepack" => tr("Resource pack").to_owned(),
                    "shader" => tr("Shader").to_owned(),
                    "datapack" => tr("Datapack").to_owned(),
                    _ => tr("Mod").to_owned(),
                },
                None,
            ));
        }

        let mut chip_x = text_x;
        for (label, icon) in chips {
            let text_width = ui
                .fonts(|f| f.layout_no_wrap(label.clone(), chip_font.clone(), ASTRAL_CHIP_TEXT))
                .size()
                .x;
            let icon_space = if icon.is_some() { 17.0 } else { 0.0 };
            let chip_width = text_width + 14.0 + icon_space;
            if chip_x + chip_width > chips_right {
                break;
            }
            let chip_rect = Rect::from_min_size(pos2(chip_x, chip_y), vec2(chip_width, 20.0));
            painter.rect_filled(chip_rect, Rounding::same(10.0), theme::card());
            painter.rect_stroke(
                chip_rect,
                Rounding::same(10.0),
                Stroke::new(1.0, theme::card_hover()),
            );
            let mut content_x = chip_rect.left() + 7.0;
            if let Some(icon) = icon {
                let icon_rect = Rect::from_center_size(
                    pos2(content_x + 6.0, chip_rect.center().y),
                    vec2(12.0, 12.0),
                );
                match icon {
                    ChipIcon::Loader(icon) => paint_svg_icon(app, ui, icon_rect, icon, None),
                    ChipIcon::Vector(icon) => {
                        paint_icon(&painter, icon_rect, icon, ASTRAL_CHIP_TEXT, 1.2)
                    }
                }
                content_x += 17.0;
            }
            painter.text(
                pos2(content_x, chip_rect.center().y),
                Align2::LEFT_CENTER,
                label,
                chip_font.clone(),
                ASTRAL_CHIP_TEXT,
            );
            chip_x += chip_width + 4.0;
        }

        let is_installed = installed.contains(&hit.project_id);
        if is_installed {
            let badge = Rect::from_center_size(
                pos2(rect.right() - 76.0, rect.top() + 24.0),
                vec2(108.0, 28.0),
            );
            painter.rect_filled(badge, Rounding::same(8.0), theme::panel());
            painter.rect_stroke(
                badge,
                Rounding::same(8.0),
                Stroke::new(1.0, theme::accent().gamma_multiply(0.55)),
            );
            paint_icon(
                &painter,
                Rect::from_center_size(
                    pos2(badge.left() + 15.0, badge.center().y),
                    vec2(12.0, 12.0),
                ),
                Icon::Check,
                theme::accent(),
                1.6,
            );
            painter.text(
                pos2(badge.center().x + 8.0, badge.center().y),
                Align2::CENTER_CENTER,
                tr("Installed"),
                theme::semi_font(11.0),
                theme::accent(),
            );
        } else {
            let install_rect = Rect::from_center_size(
                pos2(rect.right() - 76.0, rect.top() + 24.0),
                vec2(108.0, 28.0),
            );
            let install = accent_button_at(
                ui,
                install_rect,
                tr("Install"),
                app.content_busy
                    .as_ref()
                    .map(|busy| busy.done)
                    .unwrap_or(true),
                theme::accent(),
                theme::on_accent(),
                Some(("catalog_install", hit.project_id.as_str())),
            );
            if install.clicked() {
                app.install_catalog_project(hit.clone());
            }
        }

        let click_rect = Rect::from_min_max(rect.min, pos2(rect.right() - 134.0, rect.max.y));
        let card_resp = ui.interact(
            click_rect,
            Id::new(("catalog_open", hit.project_id.as_str())),
            Sense::click(),
        );
        if card_resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if card_resp.clicked() {
            app.open_catalog_project(hit.clone());
        }
        ui.add_space(7.0);
    }
}

fn translated_curseforge_category(name: &str) -> String {
    let key = match name.trim().to_lowercase().as_str() {
        "world gen" | "worldgen" => Some("Worldgen"),
        "optimization" => Some("Optimization"),
        "technology" => Some("Technology"),
        "adventure" | "adventure and rpg" => Some("Adventure"),
        "magic" => Some("Magic"),
        "decoration" => Some("Decoration"),
        "library" => Some("Library"),
        "utility" => Some("Utility"),
        "storage" => Some("Storage"),
        "food" => Some("Food"),
        "equipment" | "armor, tools, and weapons" => Some("Equipment"),
        "mobs" => Some("Mobs"),
        "api" => Some("API"),
        "client" => Some("Client"),
        "server" => Some("Server"),
        _ => None,
    };
    match key {
        Some(key) => tr(key).to_owned(),
        None => name.to_owned(),
    }
}

fn catalog_tag_label(slug: &str) -> String {
    for project_type in ["mod", "resourcepack", "shader", "datapack"] {
        for (candidate, label) in catalog_categories(project_type) {
            if *candidate == slug {
                return tr(label).to_owned();
            }
        }
    }
    match slug {
        "neoforge" => "NeoForge".to_owned(),
        "fabric" => "Fabric".to_owned(),
        "quilt" => "Quilt".to_owned(),
        "forge" => "Forge".to_owned(),
        "client" => tr("Client").to_owned(),
        "server" => tr("Server").to_owned(),
        _ => category_title(slug),
    }
}

fn catalog_project_url(hit: &modrinth::SearchHit) -> String {
    if hit.project_id.starts_with("cf:") {
        let kind = match hit.project_type.as_str() {
            "resourcepack" => "texture-packs",
            "shader" => "shaders",
            "modpack" => "modpacks",
            _ => "mc-mods",
        };
        format!("https://www.curseforge.com/minecraft/{kind}/{}", hit.slug)
    } else {
        let kind = match hit.project_type.as_str() {
            "resourcepack" => "resourcepack",
            "shader" => "shader",
            "modpack" => "modpack",
            "datapack" => "datapack",
            _ => "mod",
        };
        format!("https://modrinth.com/{kind}/{}", hit.slug)
    }
}

fn clean_project_text(input: &str) -> String {
    let mut text = input
        .replace("<br>", "\n")
        .replace("<br/>", "\n")
        .replace("<br />", "\n")
        .replace("</p>", "\n")
        .replace("<li>", "\n• ")
        .replace("</li>", "");
    // Drop embedded images.
    loop {
        let Some(start) = text.find("![") else {
            break;
        };
        let Some(end) = text[start..].find(')') else {
            break;
        };
        text.replace_range(start..start + end + 1, "");
    }
    // Keep link labels, drop URLs.
    loop {
        let Some(start) = text.find('[') else {
            break;
        };
        let Some(label_end) = text[start..].find(']') else {
            break;
        };
        let after = start + label_end + 1;
        if !text[after..].starts_with('(') {
            break;
        }
        let Some(url_end) = text[after..].find(')') else {
            break;
        };
        let label = text[start + 1..start + label_end].to_owned();
        text.replace_range(start..after + url_end + 1, &label);
    }
    // Drop remaining HTML tags.
    loop {
        let Some(start) = text.find('<') else {
            break;
        };
        let Some(end) = text[start..].find('>') else {
            break;
        };
        text.replace_range(start..start + end + 1, "");
    }
    let mut clean = String::with_capacity(text.len());
    let mut blank = 0;
    for line in text.lines() {
        let mut line = line.trim().to_owned();
        while line.starts_with('#') || line.starts_with('>') {
            line.remove(0);
            line = line.trim_start().to_owned();
        }
        line = line
            .replace("**", "")
            .replace("__", "")
            .replace('`', "")
            .replace("\\", "");
        if line.is_empty() {
            blank += 1;
            if blank > 1 {
                continue;
            }
        } else {
            blank = 0;
        }
        clean.push_str(&line);
        clean.push('\n');
    }
    clean.trim().to_owned()
}

fn paint_catalog_icon(
    app: &mut App,
    ui: &Ui,
    painter: &egui::Painter,
    rect: Rect,
    hit: &modrinth::SearchHit,
    icon_paths: &std::collections::HashMap<String, String>,
) {
    let texture = hit
        .icon_url
        .as_deref()
        .and_then(|url| app.icon_texture_for(ui.ctx(), url))
        .or_else(|| {
            let path = hit.icon_url.as_ref().and_then(|url| icon_paths.get(url))?;
            app.texture_for(ui.ctx(), path)
        });
    if let Some(texture) = texture {
        painter.rect_filled(rect, Rounding::same(9.0), theme::card());
        painter.image(
            texture,
            rect.shrink(1.0),
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
            Color32::WHITE,
        );
        painter.rect_stroke(rect, Rounding::same(9.0), Stroke::new(1.0, theme::border()));
        return;
    }
    let seed = seed(&hit.title);
    let color = Color32::from_rgb(
        42 + (seed % 28) as u8,
        70 + (seed % 38) as u8,
        82 + (seed % 34) as u8,
    );
    painter.rect_filled(rect, Rounding::same(9.0), color);
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        hit.title
            .chars()
            .next()
            .unwrap_or('?')
            .to_uppercase()
            .to_string(),
        theme::bold_font(rect.width() * 0.4),
        theme::text(),
    );
    painter.rect_stroke(rect, Rounding::same(9.0), Stroke::new(1.0, theme::border()));
}

fn content_installer_page(app: &mut App, ui: &mut Ui, inst: &Instance) {
    let Some(catalog) = app.catalog.clone() else {
        return;
    };
    let mut query = catalog.query.clone();
    let mut do_search = false;
    let mut close = false;
    let mut new_type: Option<String> = None;
    let mut new_source: Option<crate::app::CatalogSource> = None;
    let mut new_sort: Option<crate::app::CatalogSort> = None;
    let mut new_category: Option<Option<String>> = None;
    let mut new_page: Option<u32> = None;
    let mut back_to_results = false;
    let installed: HashSet<String> = modrinth::read_entries(&app.paths, inst)
        .into_iter()
        .map(|entry| entry.project_id)
        .collect();

    if catalog.project.is_none() {
        ui.horizontal(|ui| {
            let (back_rect, back_resp) = ui.allocate_exact_size(vec2(34.0, 34.0), Sense::click());
            let back_fill = if back_resp.hovered() {
                theme::card_hover()
            } else {
                theme::card()
            };
            ui.painter()
                .rect_filled(back_rect, Rounding::same(9.0), back_fill);
            paint_icon(
                ui.painter(),
                back_rect.shrink(9.0),
                Icon::Back,
                theme::text(),
                1.6,
            );
            if back_resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if back_resp.clicked() {
                close = true;
            }
            ui.add_space(10.0);
            if let Some(kind) = catalog_type_tabs(ui, &catalog.project_type) {
                new_type = Some(kind);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let sort_label = match catalog.sort {
                    crate::app::CatalogSort::Relevance => tr("Relevance"),
                    crate::app::CatalogSort::Downloads => tr("Downloads"),
                    crate::app::CatalogSort::Newest => tr("Newest"),
                    crate::app::CatalogSort::Updated => tr("Updated"),
                };
                ui.scope(|ui| {
                    let mut style: egui::Style = ui.style().as_ref().clone();
                    style
                        .text_styles
                        .insert(egui::TextStyle::Button, theme::semi_font(12.0));
                    style.spacing.interact_size.y = 28.0;
                    ui.set_style(style);
                    egui::ComboBox::from_id_salt("catalog_sort")
                        .selected_text(format!("{}: {}", tr("Sort by"), sort_label))
                        .width(158.0)
                        .show_ui(ui, |ui| {
                            for sort in [
                                crate::app::CatalogSort::Relevance,
                                crate::app::CatalogSort::Downloads,
                                crate::app::CatalogSort::Newest,
                                crate::app::CatalogSort::Updated,
                            ] {
                                if ui
                                    .selectable_label(catalog.sort == sort, tr(sort.label()))
                                    .clicked()
                                {
                                    new_sort = Some(sort);
                                }
                            }
                        });
                });
            });
        });
        ui.add_space(12.0);

        let pages = if catalog.total_hits > 0 {
            ((catalog.total_hits + 19) / 20).max(1)
        } else {
            0
        };
        ui.horizontal(|ui| {
            let pagination_w = if pages > 0 { 140.0 } else { 0.0 };
            let search_w = (ui.available_width() - pagination_w - 10.0).max(160.0);
            let search_rect = Rect::from_min_size(ui.cursor().min, vec2(search_w, 34.0));
            ui.painter()
                .rect_filled(search_rect, Rounding::same(9.0), ASTRAL_CONTROL);
            let response = ui.add_sized(
                [search_w, 34.0],
                egui::TextEdit::singleline(&mut query)
                    .frame(false)
                    .vertical_align(Align::Center)
                    .margin(Margin {
                        left: 34.0,
                        right: 12.0,
                        top: 0.0,
                        bottom: 0.0,
                    })
                    .hint_text(tr("Search content…"))
                    .font(theme::regular_font(13.0)),
            );
            if response.changed() {
                if let Some(catalog) = app.catalog.as_mut() {
                    catalog.query = query.clone();
                    catalog.page = 0;
                    catalog.query_edit_at = Some(std::time::Instant::now());
                }
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(320));
            }
            if response.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                do_search = true;
            }
            if response.lost_focus() && query != catalog.query {
                do_search = true;
            }
            let search_icon_rect = Rect::from_center_size(
                pos2(search_rect.left() + 17.0, search_rect.center().y),
                vec2(24.0, 24.0),
            );
            let search_icon_resp = ui.interact(
                search_icon_rect,
                Id::new("catalog_search_icon"),
                Sense::click(),
            );
            paint_icon(
                ui.painter(),
                search_icon_rect.shrink(4.0),
                Icon::Search,
                if search_icon_resp.hovered() {
                    theme::text()
                } else {
                    ASTRAL_ICON
                },
                1.5,
            );
            if search_icon_resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if search_icon_resp.clicked() {
                do_search = true;
            }
            if pages > 0 {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if catalog_page_button(
                        ui,
                        Icon::Forward,
                        catalog.page + 1 < pages,
                        "catalog_next",
                    )
                    .clicked()
                    {
                        new_page = Some(catalog.page + 1);
                    }
                    ui.label(
                        RichText::new(format!("{} / {}", catalog.page + 1, pages))
                            .font(theme::regular_font(11.5))
                            .color(theme::muted()),
                    );
                    if catalog_page_button(ui, Icon::Back, catalog.page > 0, "catalog_prev")
                        .clicked()
                    {
                        new_page = Some(catalog.page - 1);
                    }
                });
            }
        });
        ui.add_space(12.0);

        catalog_results_cards(app, ui, &catalog, &installed);
        ui.add_space(24.0);
    } else {
        ui.horizontal(|ui| {
            if secondary_button(ui, tr("‹  Content")).clicked() {
                close = true;
            }
        });
        ui.add_space(10.0);
        if let Some(view) = &catalog.project {
            // Project detail header.
            ui.horizontal(|ui| {
                if secondary_button(ui, tr("‹  Back to results")).clicked() {
                    back_to_results = true;
                }
            });
            ui.add_space(12.0);
            if view.loading {
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
                    paint_spinner(
                        ui.painter(),
                        rect,
                        ui.input(|i| i.time) as f32,
                        theme::accent(),
                    );
                    ui.label(
                        RichText::new(tr("Loading project…"))
                            .font(theme::regular_font(12.0))
                            .color(theme::muted()),
                    );
                });
            } else if let Some(error) = &view.error {
                ui.label(
                    RichText::new(error)
                        .font(theme::regular_font(12.0))
                        .color(theme::red()),
                );
            } else if let Some(project) = &view.project {
                ui.horizontal_top(|ui| {
                    let (icon_rect, _) = ui.allocate_exact_size(vec2(92.0, 92.0), Sense::hover());
                    let painter = ui.painter().clone();
                    paint_catalog_icon(
                        app,
                        ui,
                        &painter,
                        icon_rect,
                        &view.hit,
                        &catalog.icon_paths,
                    );
                    ui.add_space(14.0);
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(&project.title)
                                .font(theme::bold_font(25.0))
                                .color(theme::text()),
                        );
                        ui.label(
                            RichText::new(format!(
                                "{}  •  {}  •  {} {}",
                                view.hit.author,
                                project.categories.join(", "),
                                format_downloads(project.downloads),
                                tr("downloads")
                            ))
                            .font(theme::regular_font(11.5))
                            .color(theme::muted()),
                        );
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            if accent_button(ui, tr("Install"), true).clicked() {
                                app.install_catalog_project(view.hit.clone());
                            }
                            if secondary_icon_button(ui, tr("Open in browser"), Icon::Globe)
                                .clicked()
                            {
                                ui.ctx()
                                    .open_url(egui::OpenUrl::new_tab(catalog_project_url(
                                        &view.hit,
                                    )));
                            }
                            if installed.contains(&view.hit.project_id) {
                                ui.label(
                                    RichText::new(tr("Installed"))
                                        .font(theme::regular_font(11.0))
                                        .color(theme::accent()),
                                );
                            }
                        });
                    });
                });
                ui.add_space(16.0);
                let description = if project.body.trim().is_empty() {
                    project.description.as_str()
                } else {
                    project.body.as_str()
                };
                let description: String =
                    clean_project_text(description).chars().take(9000).collect();
                ui.label(
                    RichText::new(description)
                        .font(theme::regular_font(12.0))
                        .color(theme::muted()),
                );
                ui.add_space(18.0);
                ui.label(
                    RichText::new(format!("{} ({})", tr("Versions"), view.versions.len()))
                        .font(theme::semi_font(16.0))
                        .color(theme::text()),
                );
                ui.add_space(8.0);
                if view.versions.is_empty() {
                    ui.label(
                        RichText::new(tr("No compatible versions found."))
                            .font(theme::regular_font(11.5))
                            .color(theme::muted()),
                    );
                }
                for version in view.versions.iter().take(40) {
                    let (row, _) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 48.0), Sense::hover());
                    ui.painter()
                        .rect_filled(row, Rounding::same(8.0), theme::card());
                    ui.painter().text(
                        pos2(row.left() + 12.0, row.center().y - 7.0),
                        Align2::LEFT_CENTER,
                        &version.version_number,
                        theme::semi_font(12.0),
                        theme::text(),
                    );
                    ui.painter().text(
                        pos2(row.left() + 12.0, row.center().y + 9.0),
                        Align2::LEFT_CENTER,
                        format!(
                            "{}  •  {}",
                            version.game_versions.join(", "),
                            format_downloads(version.downloads)
                        ),
                        theme::regular_font(9.5),
                        theme::muted(),
                    );
                    let install_rect = Rect::from_center_size(
                        pos2(row.right() - 60.0, row.center().y),
                        vec2(104.0, 30.0),
                    );
                    let response = accent_button_at(
                        ui,
                        install_rect,
                        tr("Install"),
                        true,
                        theme::accent(),
                        theme::on_accent(),
                        Some(("version_install", &version.id)),
                    );
                    if response.clicked() {
                        app.install_catalog_version(&version.id);
                    }
                    ui.add_space(5.0);
                }
            }
            ui.add_space(20.0);
            return;
        }

        // Type tabs.
        ui.horizontal(|ui| {
            for (kind, label) in [
                ("mod", tr("Mods")),
                ("resourcepack", tr("Resource packs")),
                ("shader", tr("Shaders")),
                ("datapack", tr("Datapacks")),
            ] {
                if chip(ui, label, catalog.project_type == kind).clicked() {
                    new_type = Some(kind.to_owned());
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                egui::Frame::none()
                    .fill(theme::card())
                    .stroke(Stroke::new(1.0, theme::border_soft()))
                    .rounding(Rounding::same(9.0))
                    .inner_margin(Margin::symmetric(5.0, 4.0))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            if chip(
                                ui,
                                "CurseForge",
                                catalog.source == crate::app::CatalogSource::CurseForge,
                            )
                            .clicked()
                            {
                                new_source = Some(crate::app::CatalogSource::CurseForge);
                            }
                            if chip(
                                ui,
                                "Modrinth",
                                catalog.source == crate::app::CatalogSource::Modrinth,
                            )
                            .clicked()
                            {
                                new_source = Some(crate::app::CatalogSource::Modrinth);
                            }
                        });
                    });
            });
        });
        ui.add_space(10.0);

        ui.horizontal(|ui| {
            let search_w = (ui.available_width() - 92.0).max(180.0);
            let response = ui.add_sized(
                [search_w, 36.0],
                egui::TextEdit::singleline(&mut query)
                    .hint_text(tr("Search content…"))
                    .vertical_align(Align::Center)
                    .margin(Margin::symmetric(10.0, 8.0)),
            );
            if response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                do_search = true;
            }
            if accent_button(ui, tr("Search"), true).clicked() {
                do_search = true;
            }
        });
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            if catalog.source == crate::app::CatalogSource::Modrinth {
                let selected = catalog
                    .category
                    .as_deref()
                    .map(category_title)
                    .unwrap_or_else(|| tr("All categories").to_owned());
                egui::ComboBox::from_id_salt("catalog_category")
                    .selected_text(selected)
                    .width(150.0)
                    .show_ui(ui, |ui| {
                        if ui
                            .selectable_label(catalog.category.is_none(), tr("All categories"))
                            .clicked()
                        {
                            new_category = Some(None);
                        }
                        for (slug, label) in catalog_categories(&catalog.project_type) {
                            if ui
                                .selectable_label(
                                    catalog.category.as_deref() == Some(*slug),
                                    *label,
                                )
                                .clicked()
                            {
                                new_category = Some(Some((*slug).to_owned()));
                            }
                        }
                    });
            }
            let sort_label = match catalog.sort {
                crate::app::CatalogSort::Relevance => tr("Relevance"),
                crate::app::CatalogSort::Downloads => tr("Downloads"),
                crate::app::CatalogSort::Newest => tr("Newest"),
                crate::app::CatalogSort::Updated => tr("Updated"),
            };
            egui::ComboBox::from_id_salt("catalog_sort")
                .selected_text(sort_label)
                .width(142.0)
                .show_ui(ui, |ui| {
                    for sort in [
                        crate::app::CatalogSort::Relevance,
                        crate::app::CatalogSort::Downloads,
                        crate::app::CatalogSort::Newest,
                        crate::app::CatalogSort::Updated,
                    ] {
                        if ui
                            .selectable_label(catalog.sort == sort, sort.label())
                            .clicked()
                        {
                            new_sort = Some(sort);
                        }
                    }
                });
            if catalog.total_hits > 0 {
                ui.label(
                    RichText::new(format!("{}: {}", tr("Found"), catalog.total_hits))
                        .font(theme::regular_font(10.5))
                        .color(theme::dim()),
                );
            }
        });
        ui.add_space(12.0);

        if catalog.loading {
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
                paint_spinner(
                    ui.painter(),
                    rect,
                    ui.input(|i| i.time) as f32,
                    theme::accent(),
                );
                ui.label(
                    RichText::new(tr("Searching Modrinth…"))
                        .font(theme::regular_font(12.0))
                        .color(theme::muted()),
                );
            });
        } else if let Some(error) = &catalog.error {
            ui.label(
                RichText::new(error)
                    .font(theme::regular_font(12.0))
                    .color(theme::red()),
            );
        }

        if catalog.results.is_empty() && !catalog.loading && catalog.error.is_none() {
            let (rect, _) =
                ui.allocate_exact_size(vec2(ui.available_width(), 130.0), Sense::hover());
            ui.painter()
                .rect_filled(rect, Rounding::same(12.0), theme::card());
            ui.painter().text(
                rect.center(),
                Align2::CENTER_CENTER,
                tr("No results. Try a different query or content type."),
                theme::regular_font(12.0),
                theme::muted(),
            );
        }

        for hit in &catalog.results {
            let (rect, _) =
                ui.allocate_exact_size(vec2(ui.available_width(), 104.0), Sense::hover());
            let painter = ui.painter().clone();
            painter.rect_filled(
                rect,
                Rounding::same(11.0),
                if ui
                    .input(|i| i.pointer.hover_pos())
                    .map(|p| rect.contains(p))
                    .unwrap_or(false)
                {
                    theme::card_hover()
                } else {
                    theme::card()
                },
            );
            painter.rect_stroke(
                rect,
                Rounding::same(11.0),
                Stroke::new(1.0, theme::border_soft()),
            );
            let icon_rect = Rect::from_min_size(rect.min + vec2(14.0, 20.0), vec2(64.0, 64.0));
            paint_catalog_icon(app, ui, &painter, icon_rect, hit, &catalog.icon_paths);
            let text_clip = Rect::from_min_max(
                pos2(icon_rect.right() + 14.0, rect.top() + 8.0),
                pos2(rect.right() - 150.0, rect.bottom() - 6.0),
            );
            let text = painter.with_clip_rect(text_clip);
            text.text(
                pos2(icon_rect.right() + 14.0, rect.top() + 26.0),
                Align2::LEFT_CENTER,
                &hit.title,
                theme::semi_font(14.5),
                theme::text(),
            );
            text.text(
                pos2(icon_rect.right() + 14.0, rect.top() + 46.0),
                Align2::LEFT_CENTER,
                format!(
                    "{}  •  {} {}  •  {}",
                    hit.author,
                    format_downloads(hit.downloads),
                    tr("downloads"),
                    match hit.project_type.as_str() {
                        "resourcepack" => tr("Resource pack"),
                        "shader" => tr("Shader"),
                        "datapack" => tr("Datapack"),
                        _ => tr("Mod"),
                    }
                ),
                theme::regular_font(10.5),
                theme::muted(),
            );
            text.text(
                pos2(icon_rect.right() + 14.0, rect.top() + 72.0),
                Align2::LEFT_CENTER,
                &hit.description,
                theme::regular_font(11.0),
                theme::muted(),
            );

            let is_installed = installed.contains(&hit.project_id);
            let install_rect = Rect::from_center_size(
                pos2(rect.right() - 76.0, rect.center().y),
                vec2(104.0, 32.0),
            );
            let install = accent_button_at(
                ui,
                install_rect,
                if is_installed {
                    tr("Installed")
                } else {
                    tr("Install")
                },
                !is_installed
                    && app
                        .content_busy
                        .as_ref()
                        .map(|busy| busy.done)
                        .unwrap_or(true),
                if is_installed {
                    theme::card_active()
                } else {
                    theme::accent()
                },
                if is_installed {
                    theme::muted()
                } else {
                    theme::on_accent()
                },
                Some(("catalog_install", hit.project_id.as_str())),
            );
            if install.clicked() {
                app.install_catalog_project(hit.clone());
            }
            let browser = Rect::from_center_size(
                pos2(rect.right() - 146.0, rect.center().y),
                vec2(30.0, 30.0),
            );
            let browser_resp = ui.interact(
                browser,
                Id::new(("catalog_browser", hit.project_id.as_str())),
                Sense::click(),
            );
            if browser_resp.hovered() {
                ui.painter()
                    .rect_filled(browser, Rounding::same(7.0), theme::card_active());
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            paint_icon(
                ui.painter(),
                browser.shrink(7.0),
                Icon::Globe,
                if browser_resp.hovered() {
                    theme::text()
                } else {
                    theme::muted()
                },
                1.5,
            );
            if browser_resp.clicked() {
                ui.ctx()
                    .open_url(egui::OpenUrl::new_tab(catalog_project_url(hit)));
            }

            let click_rect = Rect::from_min_max(rect.min, pos2(browser.left() - 4.0, rect.max.y));
            let card_resp = ui.interact(
                click_rect,
                Id::new(("catalog_open", hit.project_id.as_str())),
                Sense::click(),
            );
            if card_resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if card_resp.clicked() {
                app.open_catalog_project(hit.clone());
            }
            ui.add_space(7.0);
        }

        if catalog.total_hits > 0 {
            let pages = ((catalog.total_hits + 19) / 20).max(1);
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if secondary_button(ui, tr("‹  Previous")).clicked() && catalog.page > 0 {
                    new_page = Some(catalog.page - 1);
                }
                ui.label(
                    RichText::new(format!(
                        "{} {} / {}  •  {}",
                        tr("Page"),
                        catalog.page + 1,
                        pages,
                        catalog.total_hits
                    ))
                    .font(theme::regular_font(11.0))
                    .color(theme::muted()),
                );
                if secondary_button(ui, tr("Next  ›")).clicked() && catalog.page + 1 < pages {
                    new_page = Some(catalog.page + 1);
                }
            });
        }
        ui.add_space(24.0);
    }

    let pending_search = app
        .catalog
        .as_ref()
        .and_then(|catalog| catalog.query_edit_at)
        .is_some_and(|at| at.elapsed() >= std::time::Duration::from_millis(300));
    if pending_search {
        do_search = true;
    }

    if close {
        app.catalog = None;
        return;
    }
    if back_to_results {
        if let Some(catalog) = app.catalog.as_mut() {
            catalog.project = None;
        }
        return;
    }
    if new_type.is_some()
        || new_source.is_some()
        || new_sort.is_some()
        || new_category.is_some()
        || new_page.is_some()
    {
        if let Some(catalog) = app.catalog.as_mut() {
            if catalog.query != query {
                catalog.query = query.clone();
                catalog.page = 0;
            }
            catalog.query_edit_at = None;
        }
    }
    if let Some(kind) = new_type {
        if let Some(catalog) = app.catalog.as_mut() {
            catalog.project_type = kind;
            catalog.page = 0;
            catalog.category = None;
            catalog.project = None;
        }
        app.catalog_search();
        return;
    }
    if let Some(source) = new_source {
        if let Some(catalog) = app.catalog.as_mut() {
            catalog.source = source;
            catalog.page = 0;
            catalog.category = None;
            catalog.project = None;
        }
        app.catalog_search();
        return;
    }
    if let Some(sort) = new_sort {
        if let Some(catalog) = app.catalog.as_mut() {
            catalog.sort = sort;
            catalog.page = 0;
        }
        app.catalog_search();
        return;
    }
    if let Some(category) = new_category {
        if let Some(catalog) = app.catalog.as_mut() {
            catalog.category = category;
            catalog.page = 0;
        }
        app.catalog_search();
        return;
    }
    if let Some(page) = new_page {
        if let Some(catalog) = app.catalog.as_mut() {
            catalog.page = page;
            catalog.project = None;
        }
        app.catalog_search();
        return;
    }
    if do_search {
        if let Some(catalog) = app.catalog.as_mut() {
            catalog.query = query;
            catalog.page = 0;
            catalog.project = None;
            catalog.query_edit_at = None;
        }
        app.catalog_search();
    }
}

fn category_title(slug: &str) -> String {
    let mut chars = slug.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

fn instance_page(app: &mut App, ui: &mut Ui) {
    if app.selected_instance().is_none() {
        app.go_home();
        return;
    }

    let normal_style: egui::Style = ui.style().as_ref().clone();
    if app.tab == InstanceTab::Server
        || app.tab == InstanceTab::Files
        || app.tab == InstanceTab::Logs
    {
        ui.set_style(normal_style.clone());
        instance_page_body(app, ui);
        ui.set_style(normal_style);
        return;
    }

    ui.set_style(page_scroll_style_float(&normal_style));
    let scroll_id = (
        "instance_page_scroll",
        app.selected_instance()
            .map(|inst| inst.id)
            .unwrap_or_default(),
        app.instance_view_epoch,
    );
    if app.instance_scroll_reset {
        let id = ui.make_persistent_id(Id::new(&scroll_id));
        egui::scroll_area::State::default().store(ui.ctx(), id);
        app.instance_scroll_reset = false;
    }
    ScrollArea::vertical()
        .id_salt(scroll_id)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.set_style(normal_style.clone());
            instance_page_body(app, ui);
        });
    ui.set_style(normal_style);
}

fn instance_page_body(app: &mut App, ui: &mut Ui) {
    let Some(inst) = app.selected_instance() else {
        return;
    };
    let page_bottom = ui.max_rect().bottom();
    ui.add_space(PAD);
    ui.horizontal(|ui| {
        ui.add_space(PAD);
        ui.vertical(|ui| {
            ui.set_width((ui.available_width() - PAD).max(200.0));

            // Header
            let running = app
                .running
                .as_ref()
                .map(|r| r.instance_id == inst.id)
                .unwrap_or(false);
            let installing = app.install_for(&inst.id).is_some();

            let (header_rect, _) =
                ui.allocate_exact_size(vec2(ui.available_width(), 94.0), Sense::hover());
            let painter = ui.painter().with_clip_rect(header_rect);
            let thumb = Rect::from_min_size(header_rect.min + vec2(0.0, 1.0), vec2(64.0, 64.0));
            paint_instance_icon_styled(app, ui, &painter, thumb, &inst, 14.0, None, 0.0);

            let button_w = 96.0;
            let button_rect = Rect::from_center_size(
                pos2(
                    header_rect.right() - button_w / 2.0,
                    header_rect.top() + 33.0,
                ),
                vec2(button_w, 34.0),
            );
            let (label, fill, fg, enabled) = if running {
                (tr("■  Stop"), theme::red(), Color32::WHITE, true)
            } else if installing {
                (
                    tr("Installing…"),
                    theme::card_active(),
                    theme::muted(),
                    false,
                )
            } else {
                (tr("▶  Play"), theme::accent(), theme::on_accent(), true)
            };
            let resp = accent_button_at(
                ui,
                button_rect,
                label,
                enabled,
                fill,
                fg,
                Some(("detail_play", &inst.id)),
            );
            if resp.clicked() {
                if running {
                    app.stop_game();
                } else {
                    app.start_game(&inst.id);
                }
            }

            let gear_rect = Rect::from_center_size(
                pos2(button_rect.left() - 22.0, button_rect.center().y),
                vec2(34.0, 34.0),
            );
            let gear = ui.interact(
                gear_rect,
                Id::new(("instance_settings", &inst.id)),
                Sense::click(),
            );
            let gear_fill = if gear.hovered() {
                theme::card_hover()
            } else {
                theme::card()
            };
            let gear_painter = ui.painter().with_clip_rect(gear_rect);
            gear_painter.rect_filled(gear_rect, Rounding::same(8.0), gear_fill);
            if let Some(texture) = astral_icon_texture(app, ui.ctx(), AstralIcon::Settings) {
                gear_painter.image(
                    texture,
                    gear_rect.shrink(7.0),
                    Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                    if gear.hovered() {
                        ASTRAL_WHITE
                    } else {
                        ASTRAL_PRIMARY
                    },
                );
            }
            if gear.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if gear.clicked() {
                app.open_instance_settings(&inst.id);
            }

            let text_clip = Rect::from_min_max(
                header_rect.min,
                pos2(gear_rect.left() - 16.0, header_rect.bottom()),
            );
            let text_painter = ui.painter().with_clip_rect(text_clip);
            let text_x = thumb.right() + 14.0;
            text_painter.text(
                pos2(text_x, header_rect.top() + 11.0),
                Align2::LEFT_CENTER,
                &inst.name,
                theme::bold_font(24.0),
                theme::text(),
            );
            paint_instance_meta(app, &text_painter, ui, text_x, header_rect.top(), &inst);

            ui.painter().hline(
                header_rect.x_range(),
                header_rect.bottom() - 0.5,
                Stroke::new(1.0, ASTRAL_CONTROL),
            );
            ui.add_space(10.0);
            if app.catalog.is_none() {
                tabs(app, ui);
                ui.add_space(5.0);
            }

            match app.tab {
                InstanceTab::Content => {
                    if app.catalog.is_some() {
                        content_installer_page(app, ui, &inst);
                    } else {
                        content_tab(app, ui, &inst);
                    }
                }
                InstanceTab::Files => files_tab(app, ui, &inst, page_bottom),
                InstanceTab::Worlds => worlds_tab(app, ui, &inst),
                InstanceTab::Server => server_tab(app, ui, &inst, page_bottom),
                InstanceTab::Logs => logs_tab(app, ui, &inst, page_bottom),
            }
            if app.tab != InstanceTab::Server {
                ui.add_space(24.0);
            }
        });
    });
}

#[derive(Clone, Copy)]
enum MetaIcon {
    Svg(SvgIcon),
    Astral(AstralIcon),
}

fn paint_meta_icon(
    app: &mut App,
    ui: &Ui,
    painter: &egui::Painter,
    rect: Rect,
    icon: MetaIcon,
    color: Color32,
) {
    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    match icon {
        MetaIcon::Svg(icon) => {
            if let Some(texture) = svg_icon_texture(app, ui.ctx(), icon, Some(color)) {
                painter.image(texture, rect, uv, Color32::WHITE);
            }
        }
        MetaIcon::Astral(icon) => {
            if let Some(texture) = astral_icon_texture(app, ui.ctx(), icon) {
                painter.image(texture, rect, uv, color);
            }
        }
    }
}

fn paint_instance_meta(
    app: &mut App,
    painter: &egui::Painter,
    ui: &Ui,
    x0: f32,
    top: f32,
    inst: &Instance,
) {
    let text_color = ASTRAL_SECONDARY;
    let icon_color = ASTRAL_ICON;
    let font = theme::regular_font(15.0);
    let icon_size = 15.0;
    let icon_gap = 7.0;
    let line_height = 27.0;
    let max_right = painter.clip_rect().right();

    let mut segments: Vec<(String, MetaIcon)> = Vec::new();
    segments.push((
        format!("Minecraft {}", inst.mc),
        MetaIcon::Svg(SvgIcon::Gamepad),
    ));
    if inst.loader != Loader::Vanilla {
        let loader_icon = match inst.loader {
            Loader::Fabric => SvgIcon::Fabric,
            Loader::Forge => SvgIcon::Forge,
            Loader::NeoForge => SvgIcon::NeoForge,
            Loader::Quilt => SvgIcon::Quilt,
            Loader::Vanilla => SvgIcon::Gamepad,
        };
        let loader = if inst.loader_version.is_empty() {
            inst.loader.name().to_owned()
        } else {
            format!("{} {}", inst.loader.name(), inst.loader_version)
        };
        segments.push((loader, MetaIcon::Svg(loader_icon)));
    }
    let playtime = if inst.playtime > 0 {
        format_playtime(inst.playtime)
    } else {
        tr("0 minutes").to_owned()
    };
    segments.push((playtime, MetaIcon::Astral(AstralIcon::Timer)));

    let dot = "•";
    let dot_width = ui
        .fonts(|f| f.layout_no_wrap(dot.to_owned(), font.clone(), ASTRAL_TEXT_MUTED))
        .size()
        .x;
    let separator = 8.0 + dot_width + 8.0;

    let mut line_y = top + 40.0;
    let mut x = x0;
    let mut line_empty = true;
    for (text, icon) in segments {
        let text_width = ui
            .fonts(|f| f.layout_no_wrap(text.clone(), font.clone(), text_color))
            .size()
            .x;
        let needed = icon_size + icon_gap + text_width + if line_empty { 0.0 } else { separator };
        if !line_empty && x + needed > max_right && line_y < top + 41.0 {
            line_y += line_height;
            x = x0;
            line_empty = true;
        }
        if !line_empty {
            painter.text(
                pos2(x + 8.0, line_y),
                Align2::LEFT_CENTER,
                dot,
                font.clone(),
                ASTRAL_TEXT_MUTED,
            );
            x += separator;
        }
        paint_meta_icon(
            app,
            ui,
            painter,
            Rect::from_center_size(
                pos2(x + icon_size / 2.0, line_y),
                vec2(icon_size, icon_size),
            ),
            icon,
            icon_color,
        );
        x += icon_size + icon_gap;
        painter.text(
            pos2(x, line_y),
            Align2::LEFT_CENTER,
            &text,
            font.clone(),
            text_color,
        );
        x += text_width;
        line_empty = false;
    }
}

#[derive(Clone, Copy)]
enum TabIcon {
    Drawn(Icon),
    Svg(SvgIcon),
}

fn tabs(app: &mut App, ui: &mut Ui) {
    egui::Frame::none()
        .fill(ASTRAL_HEADER)
        .rounding(Rounding::same(12.0))
        .inner_margin(Margin::symmetric(2.0, 2.0))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(10.0, 0.0);
            ui.horizontal(|ui| {
                for (tab, label, icon) in [
                    (
                        InstanceTab::Content,
                        tr("Content"),
                        TabIcon::Svg(SvgIcon::Puzzle),
                    ),
                    (InstanceTab::Files, tr("Files"), TabIcon::Drawn(Icon::Folder)),
                    (InstanceTab::Worlds, tr("Worlds"), TabIcon::Drawn(Icon::Globe)),
                    (InstanceTab::Logs, tr("Logs"), TabIcon::Drawn(Icon::Terminal)),
                    (
                        InstanceTab::Server,
                        tr("Local server"),
                        TabIcon::Drawn(Icon::Server),
                    ),
                ] {
                    let active = app.tab == tab;
                    let font = theme::semi_font(13.0);
                    let text_color = if active {
                        theme::accent()
                    } else {
                        ASTRAL_WHITE
                    };
                    let icon_color = if active {
                        theme::accent()
                    } else {
                        ASTRAL_PRIMARY
                    };
                    let text_w = ui
                        .fonts(|f| f.layout_no_wrap(label.to_owned(), font.clone(), text_color))
                        .size()
                        .x;
                    let pad = 10.0;
                    let size = vec2(16.0 + 7.0 + text_w + pad * 2.0, 30.0);
                    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
                    if active {
                        ui.painter()
                            .rect_filled(rect, Rounding::same(9.0), ASTRAL_TAB_ACTIVE);
                    } else if resp.hovered() {
                        ui.painter()
                            .rect_filled(rect, Rounding::same(9.0), ASTRAL_CONTROL);
                    }
                    let icon_rect = Rect::from_center_size(
                        pos2(rect.left() + pad + 8.0, rect.center().y),
                        vec2(16.0, 16.0),
                    );
                    match icon {
                        TabIcon::Drawn(icon) => {
                            paint_icon(ui.painter(), icon_rect, icon, icon_color, 1.4)
                        }
                        TabIcon::Svg(icon) => {
                            paint_svg_icon(app, ui, icon_rect, icon, Some(icon_color))
                        }
                    }
                    ui.painter().text(
                        pos2(rect.left() + pad + 23.0, rect.center().y),
                        Align2::LEFT_CENTER,
                        label,
                        font,
                        text_color,
                    );
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if resp.clicked() {
                        if tab == InstanceTab::Content {
                            app.invalidate_content_cache();
                        }
                        app.content_menu = None;
                        app.logs_fab_open = false;
                        if app.tab != tab {
                            app.instance_scroll_reset = true;
                        }
                        app.tab = tab;
                    }
                }
            });
        });
}

fn toolbar(app: &mut App, ui: &mut Ui, inst: &Instance, content_count: usize) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        let browse_label = tr("Browse content");
        let browse_w = astral_toolbar_button_width(ui, browse_label);
        let search_w = (ui.available_width() - 34.0 - browse_w - 10.0).max(180.0);
        let search_rect = Rect::from_min_size(ui.cursor().min, vec2(search_w, 34.0));
        ui.painter()
            .rect_filled(search_rect, Rounding::same(9.0), ASTRAL_CONTROL);
        let hint = format!("{} {} {}...", tr("Search"), content_count, tr("projects"));
        ui.add_sized(
            [search_w, 34.0],
            egui::TextEdit::singleline(&mut app.mod_search)
                .frame(false)
                .vertical_align(Align::Center)
                .margin(Margin {
                    left: 34.0,
                    right: 12.0,
                    top: 0.0,
                    bottom: 0.0,
                })
                .hint_text(hint)
                .font(theme::regular_font(13.0)),
        );
        paint_icon(
            ui.painter(),
            Rect::from_center_size(
                pos2(search_rect.left() + 19.0, search_rect.center().y),
                vec2(16.0, 16.0),
            ),
            Icon::Search,
            ASTRAL_ICON,
            1.4,
        );

        if astral_icon_button(ui, Icon::Folder, tr("Open folder")).clicked() {
            open_folder(&app.paths.instance_dir(inst));
        }
        if astral_toolbar_button(ui, browse_label, Icon::Compass, true).clicked() {
            app.open_catalog(&inst.id);
        }
    });
}

fn astral_toolbar_button_width(ui: &Ui, label: &str) -> f32 {
    let text_w = ui
        .fonts(|f| f.layout_no_wrap(label.to_owned(), theme::semi_font(13.0), theme::text()))
        .size()
        .x;
    (text_w + 16.0 + 6.0 + 22.0).max(96.0)
}

fn astral_icon_button(ui: &mut Ui, icon: Icon, tooltip: &str) -> Response {
    let (rect, _) = ui.allocate_exact_size(vec2(34.0, 34.0), Sense::hover());
    let resp = ui.interact(
        rect,
        Id::new((
            "astral_icon_btn",
            tooltip,
            rect.min.x as i32,
            rect.min.y as i32,
        )),
        Sense::click(),
    );
    let fill = if resp.hovered() {
        theme::card_hover()
    } else {
        ASTRAL_CONTROL
    };
    rounded_border(ui.painter(), rect, 9.0, fill, ASTRAL_SURFACE_5);
    paint_icon(
        ui.painter(),
        Rect::from_center_size(rect.center(), vec2(16.0, 16.0)),
        icon,
        ASTRAL_WHITE,
        1.4,
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.on_hover_text(tooltip)
}

fn astral_toolbar_button(ui: &mut Ui, label: &str, icon: Icon, primary: bool) -> Response {
    let width = astral_toolbar_button_width(ui, label);
    let (rect, _) = ui.allocate_exact_size(vec2(width, 34.0), Sense::hover());
    let resp = ui.interact(
        rect,
        Id::new((
            "astral_toolbar",
            label,
            rect.min.x as i32,
            rect.min.y as i32,
        )),
        Sense::click(),
    );
    let (fill, border, fg) = if primary {
        (
            if resp.hovered() {
                theme::accent_hover()
            } else {
                theme::accent()
            },
            None,
            theme::on_accent(),
        )
    } else {
        (
            if resp.hovered() {
                theme::card_hover()
            } else {
                ASTRAL_CONTROL
            },
            Some(ASTRAL_SURFACE_5),
            ASTRAL_WHITE,
        )
    };
    if let Some(border) = border {
        rounded_border(ui.painter(), rect, 9.0, fill, border);
    } else {
        ui.painter().rect_filled(rect, Rounding::same(9.0), fill);
    }
    let text_w = ui
        .fonts(|f| f.layout_no_wrap(label.to_owned(), theme::semi_font(13.0), fg))
        .size()
        .x;
    let group_w = 16.0 + 6.0 + text_w;
    let start = rect.center().x - group_w / 2.0;
    paint_icon(
        ui.painter(),
        Rect::from_center_size(pos2(start + 8.0, rect.center().y), vec2(16.0, 16.0)),
        icon,
        fg,
        1.4,
    );
    ui.painter().text(
        pos2(start + 22.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        theme::semi_font(13.0),
        fg,
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

fn content_tab(app: &mut App, ui: &mut Ui, inst: &Instance) {
    let query = app.mod_search.trim().to_lowercase();
    app.ensure_content_cache(inst);
    let content_count = app
        .content_cache
        .as_ref()
        .map(|cache| cache.entries.len())
        .unwrap_or(0);
    toolbar(app, ui, inst, content_count);
    ui.add_space(5.0);
    content_filters(app, ui);
    ui.add_space(5.0);

    let Some(cache) = app.content_cache.clone() else {
        app.content_menu = None;
        return;
    };
    let entries = &cache.entries;
    app.ensure_content_metadata(inst, entries);
    app.ensure_content_icons(entries);

    let rebuild_visible = app
        .content_visible_cache
        .as_ref()
        .map(|cache| {
            cache.instance_id != inst.id
                || cache.filter != app.content_filter
                || cache.query != query
        })
        .unwrap_or(true);
    if rebuild_visible {
        let mut keyed: Vec<(usize, String, String)> = entries
            .iter()
            .enumerate()
            .filter(|(_, entry)| app.content_filter.matches(entry))
            .filter(|(_, entry)| {
                query.is_empty()
                    || entry.title.to_lowercase().contains(&query)
                    || entry.author.to_lowercase().contains(&query)
                    || entry.file_name.to_lowercase().contains(&query)
            })
            .map(|(index, entry)| {
                (
                    index,
                    entry.title.to_lowercase(),
                    entry.file_name.to_lowercase(),
                )
            })
            .collect();
        keyed.sort_by(|a, b| a.1.cmp(&b.1).then(a.2.cmp(&b.2)));
        app.content_visible_cache = Some(Arc::new(ContentVisibleCache {
            instance_id: inst.id.clone(),
            filter: app.content_filter,
            query: query.clone(),
            indices: keyed.into_iter().map(|(index, _, _)| index).collect(),
        }));
    }
    let Some(visible) = app.content_visible_cache.clone() else {
        app.content_menu = None;
        return;
    };

    if !app.content_selected.is_empty() {
        app.content_selected.retain(|key| cache.keys.contains(key));
    }

    if visible.indices.is_empty() {
        app.content_menu = None;
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 150.0), Sense::hover());
        let painter = ui.painter();
        painter.rect_filled(rect, Rounding::same(12.0), theme::card());
        painter.rect_stroke(
            rect,
            Rounding::same(12.0),
            Stroke::new(1.0, theme::border_soft()),
        );
        paint_icon(
            painter,
            Rect::from_center_size(
                pos2(rect.center().x, rect.center().y - 26.0),
                vec2(30.0, 30.0),
            ),
            Icon::Grid,
            theme::muted(),
            1.5,
        );
        painter.text(
            pos2(rect.center().x, rect.center().y + 12.0),
            Align2::CENTER_CENTER,
            if query.is_empty() && app.content_filter.is_all() {
                tr("No content installed yet")
            } else {
                tr("Nothing matches your search")
            },
            theme::semi_font(15.0),
            theme::text(),
        );
        painter.text(
            pos2(rect.center().x, rect.center().y + 34.0),
            Align2::CENTER_CENTER,
            tr("Drop .jar files into the mods folder or install content"),
            theme::regular_font(12.0),
            theme::muted(),
        );
        return;
    }

    let selected: Vec<&modrinth::ContentEntry> = app
        .content_selected
        .iter()
        .filter_map(|key| cache.key_index.get(key))
        .map(|&index| &entries[index])
        .collect();
    let selected_visible = visible
        .indices
        .iter()
        .filter(|&&index| app.content_selected.contains(&content_key(&entries[index])))
        .count();
    let all_selected = selected_visible == visible.indices.len();
    ui.spacing_mut().item_spacing.y = 0.0;
    let header = egui::Frame::none()
        .fill(ASTRAL_HEADER)
        .rounding(egui::Rounding {
            nw: 14.0,
            ne: 14.0,
            ..Default::default()
        })
        .inner_margin(Margin {
            left: 12.0,
            right: 5.0,
            top: 8.0,
            bottom: 8.0,
        })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                if content_check(ui, all_selected).clicked() {
                    if all_selected {
                        for &index in &visible.indices {
                            app.content_selected.remove(&content_key(&entries[index]));
                        }
                    } else {
                        for &index in &visible.indices {
                            app.content_selected.insert(content_key(&entries[index]));
                        }
                    }
                }
                ui.add_space(52.0);
                ui.label(
                    RichText::new(tr("Project"))
                        .font(theme::semi_font(11.0))
                        .color(ASTRAL_HEADER_TEXT),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(tr("Actions"))
                            .font(theme::semi_font(11.0))
                            .color(ASTRAL_HEADER_TEXT),
                    );
                });
            });
        });
    ui.painter().hline(
        header.response.rect.x_range(),
        header.response.rect.bottom() - 0.5,
        Stroke::new(1.0, ASTRAL_CONTROL),
    );
    let table_left = header.response.rect.left();
    let table_right = header.response.rect.right();
    let table_top = header.response.rect.top();

    // The instance page lives inside one large outer ScrollArea. Render only
    // rows intersecting its viewport and leave cheap spacers for the rest so
    // the scrollbar still represents the full list.
    let row_height = 58.0;
    let count = visible.indices.len();
    let list_top = ui.cursor().top();
    let clip = ui.clip_rect();
    let first =
        (((clip.top() - list_top) / row_height).floor() as isize).clamp(0, count as isize) as usize;
    let last = (((clip.bottom() - list_top) / row_height).ceil() as isize).clamp(0, count as isize)
        as usize;
    let first = first.saturating_sub(2);
    let last = (last + 2).min(count);

    ui.add_space(first as f32 * row_height);
    for position in first..last {
        let index = visible.indices[position];
        content_entry_row(app, ui, inst, &entries[index], position + 1 == count);
    }
    ui.add_space((count - last) as f32 * row_height);
    ui.painter().rect_stroke(
        Rect::from_min_max(
            pos2(table_left, table_top),
            pos2(table_right, list_top + count as f32 * row_height),
        ),
        Rounding::same(14.0),
        Stroke::new(1.0, ASTRAL_CONTROL),
    );

    content_menu_overlay(app, ui, inst);

    if !selected.is_empty() {
        ui.add_space(64.0);
        let viewport = ui.clip_rect();
        let bar_width = (viewport.width() - 48.0).clamp(320.0, 620.0);
        egui::Area::new(Id::new("content_selection_overlay"))
            .order(egui::Order::Foreground)
            .fixed_pos(pos2(viewport.center().x, viewport.bottom() - 16.0))
            .pivot(Align2::CENTER_BOTTOM)
            .show(ui.ctx(), |ui| {
                content_selection_bar(app, ui, inst, &selected, bar_width);
            });
    }
}

fn content_filters(app: &mut App, ui: &mut Ui) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        if content_filter_chip(ui, tr("All"), app.content_filter.is_all()).clicked() {
            app.content_filter = ContentFilter::ALL;
        }
        let chips = [
            (ContentFilter::MODS, tr("Mods")),
            (ContentFilter::SHADERS, tr("Shaders")),
            (ContentFilter::RESOURCE_PACKS, tr("Resource packs")),
            (ContentFilter::ENABLED, tr("Enabled")),
            (ContentFilter::DISABLED, tr("Disabled")),
        ];
        for (bit, label) in chips {
            if content_filter_chip(ui, label, app.content_filter.has(bit)).clicked() {
                app.content_filter.toggle(bit);
            }
        }
    });
}

fn content_filter_chip(ui: &mut Ui, label: &str, active: bool) -> Response {
    let color = if active {
        theme::accent()
    } else {
        ASTRAL_CHIP_TEXT
    };
    let galley =
        ui.fonts(|fonts| fonts.layout_no_wrap(label.to_owned(), theme::regular_font(11.5), color));
    let width = galley.size().x + 24.0;
    let (rect, response) = ui.allocate_exact_size(vec2(width, 26.0), Sense::click());
    let fill = if active {
        ASTRAL_CHIP_ACTIVE
    } else if response.hovered() {
        Color32::from_rgb(37, 37, 43)
    } else {
        ASTRAL_CONTROL
    };
    ui.painter().rect_filled(rect, Rounding::same(13.0), fill);
    ui.painter().rect_stroke(
        rect,
        Rounding::same(13.0),
        Stroke::new(
            1.0,
            if active {
                theme::accent().gamma_multiply(0.45)
            } else {
                ASTRAL_CONTROL
            },
        ),
    );
    ui.painter().galley(
        pos2(
            rect.center().x - galley.size().x / 2.0,
            rect.center().y - galley.size().y / 2.0,
        ),
        galley,
        color,
    );
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response
}

fn content_selection_bar(
    app: &mut App,
    ui: &mut Ui,
    inst: &Instance,
    selected: &[&modrinth::ContentEntry],
    bar_width: f32,
) {
    egui::Frame::none()
        .fill(theme::card())
        .stroke(Stroke::new(1.0, ASTRAL_SURFACE_5))
        .rounding(Rounding::same(14.0))
        .inner_margin(Margin::symmetric(16.0, 10.0))
        .shadow(egui::epaint::Shadow {
            offset: vec2(0.0, 6.0),
            blur: 20.0,
            spread: 0.0,
            color: Color32::from_black_alpha(110),
        })
        .show(ui, |ui| {
            ui.set_width((bar_width - 32.0).max(280.0));
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("{}: {}", tr("Selected"), selected.len()))
                        .font(theme::semi_font(13.0))
                        .color(theme::text()),
                );
                ui.add_space(2.0);
                if content_text_action(ui, "×", theme::muted()).clicked() {
                    app.content_selected.clear();
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if content_text_action(ui, tr("Delete"), theme::red()).clicked() {
                        app.request_content_delete(
                            &inst.id,
                            selected.iter().map(|entry| (*entry).clone()).collect(),
                        );
                    }
                    if content_text_action(ui, tr("Disable"), theme::muted()).clicked() {
                        for entry in selected {
                            let _ =
                                modrinth::set_enabled(&app.paths, inst, &entry.project_id, false);
                        }
                        app.content_selected.clear();
                        app.invalidate_content_cache();
                        app.notify(tr("Content disabled"));
                    }
                    if content_text_action(ui, tr("Enable"), theme::accent()).clicked() {
                        for entry in selected {
                            let _ =
                                modrinth::set_enabled(&app.paths, inst, &entry.project_id, true);
                        }
                        app.content_selected.clear();
                        app.invalidate_content_cache();
                        app.notify(tr("Content enabled"));
                    }
                });
            });
        });
}

fn content_entry_row(
    app: &mut App,
    ui: &mut Ui,
    inst: &Instance,
    entry: &modrinth::ContentEntry,
    last: bool,
) {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 58.0), Sense::hover());
    let hovered = response.hovered();
    let key = content_key(entry);
    let checked = app.content_selected.contains(&key);
    let painter = ui.painter();
    let rounding = if last {
        Rounding {
            sw: 14.0,
            se: 14.0,
            ..Default::default()
        }
    } else {
        Rounding::ZERO
    };
    painter.rect_filled(
        rect,
        rounding,
        if checked {
            if hovered {
                ASTRAL_CONTROL
            } else {
                ASTRAL_ROW_SELECTED
            }
        } else if hovered {
            ASTRAL_CONTROL
        } else {
            ASTRAL_ROW
        },
    );
    if !last {
        painter.hline(
            rect.x_range(),
            rect.bottom() - 0.5,
            Stroke::new(1.0, ASTRAL_CONTROL),
        );
    }

    let check_rect =
        Rect::from_center_size(pos2(rect.left() + 20.0, rect.center().y), vec2(16.0, 16.0));
    let check = ui.interact(
        check_rect,
        Id::new(("content_check", key.as_str())),
        Sense::click(),
    );
    paint_content_check(ui.painter(), check_rect, checked);
    if check.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if check.clicked() {
        if checked {
            app.content_selected.remove(&key);
        } else {
            app.content_selected.insert(key.clone());
        }
    }

    let icon_rect = Rect::from_min_size(
        pos2(rect.left() + 40.0, rect.center().y - 18.0),
        vec2(36.0, 36.0),
    );
    let color = content_color(&entry.title);
    painter.rect_filled(icon_rect, Rounding::same(8.0), color);
    if let Some(texture) = content_icon_texture(app, ui.ctx(), entry) {
        egui::Image::new(egui::load::SizedTexture::new(texture, icon_rect.size()))
            .rounding(Rounding::same(8.0))
            .tint(Color32::from_white_alpha(if entry.enabled {
                255
            } else {
                95
            }))
            .paint_at(ui, icon_rect);
    } else {
        painter.text(
            icon_rect.center(),
            Align2::CENTER_CENTER,
            entry
                .title
                .chars()
                .next()
                .unwrap_or('?')
                .to_uppercase()
                .to_string(),
            theme::bold_font(16.0),
            theme::text(),
        );
    }
    painter.rect_stroke(
        icon_rect,
        Rounding::same(8.0),
        Stroke::new(1.0, ASTRAL_CONTROL),
    );

    let text_left = icon_rect.right() + 12.0;
    let text_right = rect.right() - 144.0;
    let title_clip = Rect::from_min_max(
        pos2(text_left, rect.top() + 7.0),
        pos2(text_right, rect.top() + 31.0),
    );
    painter.with_clip_rect(title_clip).text(
        pos2(text_left, rect.top() + 19.0),
        Align2::LEFT_CENTER,
        &entry.title,
        theme::semi_font(13.5),
        if entry.enabled {
            theme::text()
        } else {
            ASTRAL_TEXT_MUTED
        },
    );

    let secondary = content_secondary_text(entry);
    let secondary_left = if entry.author.is_empty() {
        text_left
    } else {
        let avatar =
            Rect::from_center_size(pos2(text_left + 6.0, rect.top() + 40.0), vec2(12.0, 12.0));
        painter.circle_filled(avatar.center(), 6.0, content_author_color(&entry.author));
        painter.text(
            avatar.center(),
            Align2::CENTER_CENTER,
            entry
                .author
                .chars()
                .next()
                .unwrap_or('?')
                .to_uppercase()
                .to_string(),
            theme::bold_font(7.0),
            theme::text(),
        );
        text_left + 17.0
    };
    let secondary_clip = Rect::from_min_max(
        pos2(secondary_left, rect.top() + 31.0),
        pos2(text_right, rect.bottom() - 6.0),
    );
    painter.with_clip_rect(secondary_clip).text(
        pos2(secondary_left, rect.top() + 40.0),
        Align2::LEFT_CENTER,
        secondary,
        theme::regular_font(10.5),
        if entry.enabled {
            ASTRAL_TEXT_MUTED
        } else {
            theme::dim()
        },
    );

    // Right-aligned action cluster. Equal pitch keeps the gaps between the
    // version switch, the toggle and the delete button identical.
    let update_rect = Rect::from_center_size(
        pos2(rect.right() - 123.0, rect.center().y),
        vec2(26.0, 26.0),
    );
    let can_switch = !entry.project_id.is_empty()
        && !entry.project_id.starts_with("local:")
        && !entry.version_id.is_empty();
    if can_switch {
        let update = ui.interact(
            update_rect,
            Id::new(("content_update", key.as_str())),
            Sense::click(),
        );
        if update.hovered() {
            ui.painter()
                .rect_filled(update_rect, Rounding::same(6.0), ASTRAL_CONTROL);
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        paint_icon(
            ui.painter(),
            update_rect.shrink(4.0),
            Icon::Refresh,
            if update.hovered() {
                theme::accent()
            } else {
                ASTRAL_ICON
            },
            1.5,
        );
        if update.clicked() {
            app.open_content_version_picker(&inst.id, entry);
        }
        update.on_hover_text(tr("Switch version"));
    }

    let switch_rect =
        Rect::from_center_size(pos2(rect.right() - 84.0, rect.center().y), vec2(40.0, 22.0));
    let switch = content_switch_at(
        ui,
        switch_rect,
        entry.enabled,
        ("content_switch", key.as_str()),
    );
    if switch.clicked() {
        app.toggle_content_entry(&inst.id, &entry.project_id, !entry.enabled);
    }
    switch.on_hover_text(if entry.enabled {
        tr("Disable")
    } else {
        tr("Enable")
    });

    let delete_rect =
        Rect::from_center_size(pos2(rect.right() - 46.0, rect.center().y), vec2(24.0, 24.0));
    let delete = ui.interact(
        delete_rect,
        Id::new(("content_delete", key.as_str())),
        Sense::click(),
    );
    if delete.hovered() {
        ui.painter()
            .rect_filled(delete_rect, Rounding::same(6.0), ASTRAL_CONTROL);
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    paint_astral_icon(
        app,
        ui,
        delete_rect.shrink(2.0),
        AstralIcon::Trash,
        if delete.hovered() {
            theme::red()
        } else {
            ASTRAL_ICON
        },
    );
    if delete.clicked() {
        app.request_content_delete(&inst.id, vec![entry.clone()]);
    }
    delete.on_hover_text(tr("Delete"));

    let more_rect =
        Rect::from_center_size(pos2(rect.right() - 20.0, rect.center().y), vec2(16.0, 24.0));
    let more = ui.interact(
        more_rect,
        Id::new(("content_more", key.as_str())),
        Sense::click(),
    );
    if more.hovered() {
        ui.painter()
            .rect_filled(more_rect, Rounding::same(6.0), ASTRAL_CONTROL);
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let dot_painter = ui.painter().with_clip_rect(more_rect);
    let dot_color = if more.hovered() {
        ASTRAL_WHITE
    } else {
        ASTRAL_ICON
    };
    for offset in [-6.0f32, 0.0, 6.0] {
        dot_painter.circle_filled(
            pos2(more_rect.center().x.round(), more_rect.center().y + offset),
            1.9,
            dot_color,
        );
    }
    if more.clicked() {
        let open = app
            .content_menu
            .as_ref()
            .map(|menu| menu.key == key && menu.instance_id == inst.id)
            .unwrap_or(false);
        app.content_menu = if open {
            None
        } else {
            Some(crate::app::ContentMenuState {
                instance_id: inst.id.clone(),
                key: key.clone(),
                entry: entry.clone(),
                anchor: more_rect,
                bounds: ui.clip_rect(),
            })
        };
    }

    let linked = !entry.project_id.is_empty() && !entry.project_id.starts_with("local:");
    let open_rect = Rect::from_min_max(
        pos2(rect.left() + 40.0, rect.top()),
        pos2(rect.right() - 140.0, rect.bottom()),
    );
    let open = ui.interact(
        open_rect,
        Id::new(("content_open", key.as_str())),
        Sense::click(),
    );
    if open.hovered() && linked {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if open.clicked() && linked {
        app.open_content_project(&inst.id, entry);
    }

    response.on_hover_text(entry.file_name.clone());
}

fn content_menu_overlay(app: &mut App, ui: &mut Ui, inst: &Instance) {
    let Some(menu) = app.content_menu.clone() else {
        return;
    };
    if menu.instance_id != inst.id {
        app.content_menu = None;
        return;
    }
    let linked = !menu.entry.project_id.is_empty() && !menu.entry.project_id.starts_with("local:");
    let bounds = menu.bounds;
    let margin = 6.0;
    let font = theme::regular_font(12.0);
    let mut labels = vec![tr("Show file"), tr("Copy name")];
    if linked {
        labels.push(tr("Project page"));
        labels.push(tr("Developer page"));
    }
    let text_width = labels
        .into_iter()
        .map(|label| {
            ui.fonts(|fonts| {
                fonts
                    .layout_no_wrap(label.to_owned(), font.clone(), theme::text())
                    .size()
                    .x
            })
        })
        .fold(0.0_f32, f32::max);
    let width = (text_width + 60.0)
        .clamp(176.0, 228.0)
        .min((bounds.width() - margin * 2.0).max(160.0));
    let row_height = 30.0;
    let padding = 6.0;
    let items = if linked { 4.0 } else { 2.0 };
    let height = items * row_height + padding * 2.0;
    let mut x = menu.anchor.right() - width;
    let min_x = bounds.left() + margin;
    let max_x = bounds.right() - width - margin;
    x = if max_x >= min_x {
        x.clamp(min_x, max_x)
    } else {
        min_x
    };
    let mut y = menu.anchor.bottom() + 6.0;
    if y + height > bounds.bottom() - margin {
        y = menu.anchor.top() - 6.0 - height;
    }
    let min_y = bounds.top() + margin;
    if y < min_y {
        y = min_y;
    }

    let mut action = None;
    let area = egui::Area::new(Id::new("content_more_menu"))
        .order(egui::Order::Foreground)
        .fixed_pos(pos2(x, y))
        .show(ui.ctx(), |ui| {
            egui::Frame::none()
                .fill(theme::panel())
                .stroke(Stroke::new(1.0, theme::border()))
                .rounding(Rounding::same(10.0))
                .inner_margin(Margin::same(padding))
                .shadow(egui::epaint::Shadow {
                    offset: vec2(0.0, 6.0),
                    blur: 18.0,
                    spread: 0.0,
                    color: Color32::from_black_alpha(110),
                })
                .show(ui, |ui| {
                    let item_width = width - padding * 2.0;
                    ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                    ui.set_width(item_width);
                    if content_menu_item(
                        app,
                        ui,
                        tr("Show file"),
                        SvgIcon::FolderOpen,
                        item_width,
                    )
                    .clicked()
                    {
                        action = Some(ContentMenuAction::ShowFile);
                    }
                    if content_menu_item(app, ui, tr("Copy name"), SvgIcon::Copy, item_width)
                        .clicked()
                    {
                        action = Some(ContentMenuAction::CopyName);
                    }
                    if linked
                        && content_menu_item(
                            app,
                            ui,
                            tr("Project page"),
                            SvgIcon::ExternalLink,
                            item_width,
                        )
                        .clicked()
                    {
                        action = Some(ContentMenuAction::Project);
                    }
                    if linked
                        && content_menu_item(
                            app,
                            ui,
                            tr("Developer page"),
                            SvgIcon::UserRound,
                            item_width,
                        )
                        .clicked()
                    {
                        action = Some(ContentMenuAction::Developer);
                    }
                });
        });
    let menu_rect = area.response.rect;
    let ctx = ui.ctx();
    if ctx.input(|i| i.raw_scroll_delta != egui::Vec2::ZERO) {
        app.content_menu = None;
        return;
    }
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        app.content_menu = None;
        return;
    }
    if ctx.input(|i| i.pointer.any_pressed()) {
        if let Some(pos) = ctx.input(|i| i.pointer.interact_pos()) {
            if !menu_rect.contains(pos) && !menu.anchor.contains(pos) {
                app.content_menu = None;
            }
        }
    }

    let Some(action) = action else {
        return;
    };
    app.content_menu = None;
    match action {
        ContentMenuAction::ShowFile => {
            let path = content_file_path(app, inst, &menu.entry);
            crate::model::reveal_path(&path);
        }
        ContentMenuAction::CopyName => {
            ctx.copy_text(menu.entry.title.clone());
            app.notify(tr("Name copied"));
        }
        ContentMenuAction::Project => {
            ctx.open_url(egui::OpenUrl::new_tab(installed_project_url(&menu.entry)));
        }
        ContentMenuAction::Developer => {
            ctx.open_url(egui::OpenUrl::new_tab(installed_developer_url(&menu.entry)));
        }
    }
}

#[derive(Clone, Copy)]
enum ContentMenuAction {
    ShowFile,
    CopyName,
    Project,
    Developer,
}

fn content_menu_item(
    app: &mut App,
    ui: &mut Ui,
    label: &str,
    icon: SvgIcon,
    width: f32,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 30.0), Sense::click());
    if resp.hovered() {
        ui.painter()
            .rect_filled(rect, Rounding::same(7.0), theme::card_hover());
    }
    let icon_rect =
        Rect::from_center_size(pos2(rect.left() + 20.0, rect.center().y), vec2(16.0, 16.0));
    paint_svg_icon(
        app,
        ui,
        icon_rect,
        icon,
        Some(if resp.hovered() {
            theme::text()
        } else {
            theme::muted()
        }),
    );
    ui.painter().text(
        pos2(rect.left() + 36.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        theme::regular_font(12.0),
        theme::text(),
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

fn content_file_path(
    app: &App,
    inst: &Instance,
    entry: &modrinth::ContentEntry,
) -> std::path::PathBuf {
    let folder = match entry.project_type.as_str() {
        "resourcepack" => "resourcepacks",
        "shader" => "shaderpacks",
        "datapack" => "datapacks",
        _ => "mods",
    };
    app.paths
        .instance_dir(inst)
        .join(folder)
        .join(&entry.file_name)
}

fn installed_project_url(entry: &modrinth::ContentEntry) -> String {
    if entry.project_id.starts_with("cf:") {
        format!(
            "https://www.curseforge.com/projects/{}",
            entry.project_id.trim_start_matches("cf:")
        )
    } else {
        format!("https://modrinth.com/project/{}", entry.project_id)
    }
}

fn installed_developer_url(entry: &modrinth::ContentEntry) -> String {
    let author = entry.author.trim().replace(' ', "%20");
    if entry.project_id.starts_with("cf:") {
        format!("https://www.curseforge.com/members/{author}/projects")
    } else {
        format!("https://modrinth.com/user/{author}")
    }
}

fn content_check(ui: &mut Ui, checked: bool) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::click());
    paint_content_check(ui.painter(), rect, checked);
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response
}

fn paint_content_check(painter: &egui::Painter, rect: Rect, checked: bool) {
    if checked {
        painter.rect_filled(rect, Rounding::same(4.0), theme::accent());
        painter.line_segment(
            [
                pos2(rect.left() + 4.0, rect.center().y + 0.2),
                pos2(rect.center().x - 0.8, rect.bottom() - 4.2),
            ],
            Stroke::new(1.8, theme::on_accent()),
        );
        painter.line_segment(
            [
                pos2(rect.center().x - 0.8, rect.bottom() - 4.2),
                pos2(rect.right() - 3.5, rect.top() + 4.0),
            ],
            Stroke::new(1.8, theme::on_accent()),
        );
    } else {
        painter.rect_filled(rect, Rounding::same(4.0), theme::card());
        painter.rect_stroke(rect, Rounding::same(4.0), Stroke::new(1.1, theme::border()));
    }
}

fn content_icon_texture(
    app: &mut App,
    ctx: &egui::Context,
    entry: &modrinth::ContentEntry,
) -> Option<egui::TextureId> {
    if let Some(path) = entry.icon_local.as_deref() {
        if let Some(texture) = app.texture_for(ctx, path) {
            return Some(texture);
        }
    }
    entry
        .icon_url
        .as_deref()
        .and_then(|url| app.icon_texture_for(ctx, url))
}

fn content_key(entry: &modrinth::ContentEntry) -> String {
    format!("{}:{}", entry.project_type, entry.file_name)
}

fn content_secondary_text(entry: &modrinth::ContentEntry) -> String {
    let kind = match entry.project_type.as_str() {
        "resourcepack" => tr("Resource pack"),
        "shader" => tr("Shader"),
        "datapack" => tr("Datapack"),
        _ => tr("Mod"),
    };
    let mut parts = Vec::new();
    if !entry.author.is_empty() {
        parts.push(entry.author.clone());
    }
    if !entry.version_number.is_empty() {
        parts.push(entry.version_number.clone());
    }
    if parts.is_empty() {
        kind.to_owned()
    } else {
        parts.join("  •  ")
    }
}

fn content_color(text: &str) -> Color32 {
    let seed = text.bytes().fold(0u32, |acc, byte| {
        acc.wrapping_mul(31).wrapping_add(byte as u32)
    });
    Color32::from_rgb(
        28 + (seed % 45) as u8,
        45 + ((seed >> 4) % 55) as u8,
        45 + ((seed >> 9) % 45) as u8,
    )
}

fn content_author_color(author: &str) -> Color32 {
    let seed = author.bytes().fold(0u32, |acc, byte| {
        acc.wrapping_mul(17).wrapping_add(byte as u32)
    });
    Color32::from_rgb(
        55 + (seed % 90) as u8,
        70 + ((seed >> 3) % 90) as u8,
        85 + ((seed >> 6) % 90) as u8,
    )
}

fn content_text_action(ui: &mut Ui, label: &str, color: Color32) -> Response {
    let button = egui::Button::new(
        RichText::new(label)
            .font(theme::semi_font(12.5))
            .color(color),
    )
    .frame(false);
    ui.add(button)
}

#[derive(Clone)]
enum FileRowAction {
    Select(String),
    Enter(String),
    Open(String),
    Rename(String),
    Delete(String),
}

fn files_tab(app: &mut App, ui: &mut Ui, inst: &Instance, page_bottom: f32) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        if files_square_svg_button(app, ui, SvgIcon::ArrowUp, !app.files_path.is_empty())
            .on_hover_text(tr("Up"))
            .clicked()
        {
            app.files_up();
        }
        let reserved = 8.0 + 170.0 + 8.0 + 34.0 + 8.0 + 134.0 + 8.0 + 34.0;
        let crumb_w = (ui.available_width() - reserved).max(120.0);
        files_breadcrumb(app, ui, inst, crumb_w);
        ui.add_sized(
            [170.0, 34.0],
            egui::TextEdit::singleline(&mut app.files_search)
                .hint_text(tr("Search files…"))
                .vertical_align(Align::Center)
                .margin(Margin::symmetric(10.0, 7.0)),
        );
        if files_square_svg_button(app, ui, SvgIcon::Restart, true)
            .on_hover_text(tr("Refresh"))
            .clicked()
        {
            app.files_reload();
        }
        if secondary_icon_button(ui, tr("New folder"), Icon::Plus).clicked() {
            app.files_new_folder = Some(String::new());
        }
        if files_square_button(ui, Icon::Folder, true)
            .on_hover_text(tr("Open in Explorer"))
            .clicked()
        {
            open_folder(&app.files_dir(inst));
        }
    });

    app.ensure_files(inst);
    let items: Vec<FileItem> = app
        .files_cache
        .as_ref()
        .map(|(_, items, _)| items.clone())
        .unwrap_or_default();
    let query = app.files_search.trim().to_lowercase();
    let filtered: Vec<FileItem> = if query.is_empty() {
        items
    } else {
        items
            .into_iter()
            .filter(|item| item.name.to_lowercase().contains(&query))
            .collect()
    };

    ui.add_space(8.0);

    let (header, _) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::hover());
    let actions_w = 76.0;
    let size_right = header.right() - actions_w;
    let modified_right = size_right - 76.0;
    let name_right = modified_right - 118.0;
    let name_rect = Rect::from_min_max(
        pos2(header.left() + 10.0, header.top()),
        pos2((header.left() + 190.0).min(name_right), header.bottom()),
    );
    let modified_rect = Rect::from_min_max(
        pos2(
            (modified_right - 118.0).max(name_rect.right()),
            header.top(),
        ),
        pos2(modified_right, header.bottom()),
    );
    let size_rect = Rect::from_min_max(
        pos2(size_right - 76.0, header.top()),
        pos2(size_right, header.bottom()),
    );
    let name_resp = ui.interact(name_rect, Id::new("files_sort_name"), Sense::click());
    let modified_resp = ui.interact(
        modified_rect,
        Id::new("files_sort_modified"),
        Sense::click(),
    );
    let size_resp = ui.interact(size_rect, Id::new("files_sort_size"), Sense::click());
    let mut new_sort = None;
    for (sort, resp) in [
        (FileSort::Name, &name_resp),
        (FileSort::Modified, &modified_resp),
        (FileSort::Size, &size_resp),
    ] {
        if resp.clicked() {
            new_sort = Some(sort);
        }
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
    }
    let active = app.files_sort;
    let arrow = if app.files_sort_desc { " ↓" } else { " ↑" };
    let painter = ui.painter();
    let label_color = |sort: FileSort| {
        if sort == active {
            theme::text()
        } else {
            theme::muted()
        }
    };
    painter.text(
        pos2(name_rect.left(), header.center().y),
        Align2::LEFT_CENTER,
        format!(
            "{}{}",
            tr("File name"),
            if active == FileSort::Name { arrow } else { "" }
        ),
        theme::semi_font(11.0),
        label_color(FileSort::Name),
    );
    painter.text(
        pos2(header.left() + 74.0, header.center().y),
        Align2::LEFT_CENTER,
        format!("{} {}", filtered.len(), tr("items")),
        theme::regular_font(10.0),
        theme::dim(),
    );
    painter.text(
        pos2(modified_right, header.center().y),
        Align2::RIGHT_CENTER,
        format!(
            "{}{}",
            tr("Modified"),
            if active == FileSort::Modified {
                arrow
            } else {
                ""
            }
        ),
        theme::semi_font(11.0),
        label_color(FileSort::Modified),
    );
    painter.text(
        pos2(size_right, header.center().y),
        Align2::RIGHT_CENTER,
        format!(
            "{}{}",
            tr("Size"),
            if active == FileSort::Size { arrow } else { "" }
        ),
        theme::semi_font(11.0),
        label_color(FileSort::Size),
    );

    let list_top = header.bottom() + 6.0;
    let list_h = (page_bottom - 24.0 - list_top).max(120.0);
    let list_w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(list_w, list_h), Sense::hover());
    let rect = Rect::from_min_max(
        pos2(rect.min.x.round(), rect.min.y.round()),
        pos2((rect.min.x + list_w).round(), (rect.min.y + list_h).round()),
    );
    let painter = ui.painter().with_clip_rect(rect);
    painter.rect_filled(rect, Rounding::same(10.0), theme::card());
    painter.rect_stroke(
        rect,
        Rounding::same(10.0),
        Stroke::new(1.0, theme::border_soft()),
    );
    let inner = Rect::from_min_max(rect.min + vec2(6.0, 6.0), rect.max - vec2(6.0, 6.0));
    let mut action: Option<FileRowAction> = None;
    if filtered.is_empty() {
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            tr("This folder is empty"),
            theme::regular_font(12.0),
            theme::muted(),
        );
    } else {
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(inner)
                .layout(Layout::top_down(Align::Min)),
        );
        child.set_clip_rect(inner);
        let scroll_id = ("files_list", app.files_path.clone());
        ScrollArea::vertical()
            .id_salt(scroll_id)
            .auto_shrink([false, false])
            .show_rows(&mut child, 34.0, filtered.len(), |ui, range| {
                for index in range {
                    let item = &filtered[index];
                    let selected = app.files_selected.as_deref() == Some(item.name.as_str());
                    files_row(app, ui, item, selected, &mut action);
                }
            });
    }

    if let Some(sort) = new_sort {
        if app.files_sort == sort {
            app.files_sort_desc = !app.files_sort_desc;
        } else {
            app.files_sort = sort;
            app.files_sort_desc = false;
        }
        app.files_reload();
    }

    match action {
        Some(FileRowAction::Select(name)) => app.files_selected = Some(name),
        Some(FileRowAction::Enter(name)) => app.files_enter(&name),
        Some(FileRowAction::Open(name)) => {
            let path = app.files_dir(inst).join(&name);
            crate::model::open_path(&path);
        }
        Some(FileRowAction::Rename(name)) => {
            app.files_rename = Some((name.clone(), name));
        }
        Some(FileRowAction::Delete(name)) => app.files_delete = Some(name),
        None => {}
    }
}

fn files_row(
    app: &mut App,
    ui: &mut Ui,
    item: &FileItem,
    selected: bool,
    action: &mut Option<FileRowAction>,
) {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::click());
    let rect = Rect::from_min_size(
        pos2(rect.min.x.round(), rect.min.y.round()),
        vec2(rect.width().round(), 34.0),
    );
    let painter = ui.painter().with_clip_rect(rect);
    if selected {
        painter.rect_filled(rect, Rounding::same(7.0), ASTRAL_ROW_SELECTED);
    } else if resp.hovered() {
        painter.rect_filled(rect, Rounding::same(7.0), theme::card_hover());
    }
    paint_icon(
        &painter,
        Rect::from_center_size(pos2(rect.left() + 18.0, rect.center().y), vec2(17.0, 17.0)),
        if item.is_dir {
            Icon::Folder
        } else {
            Icon::File
        },
        if item.is_dir {
            theme::accent()
        } else {
            theme::muted()
        },
        1.5,
    );
    let actions_w = 76.0;
    let size_right = rect.right() - actions_w;
    let modified_right = size_right - 76.0;
    let name_right = modified_right - 118.0;
    let name_clip = Rect::from_min_max(
        pos2(rect.left() + 34.0, rect.top()),
        pos2(name_right.max(rect.left() + 60.0), rect.bottom()),
    );
    painter.with_clip_rect(name_clip).text(
        pos2(rect.left() + 34.0, rect.center().y),
        Align2::LEFT_CENTER,
        &item.name,
        theme::regular_font(12.5),
        theme::text(),
    );
    if item.modified > 0 {
        painter.text(
            pos2(modified_right, rect.center().y),
            Align2::RIGHT_CENTER,
            crate::model::format_relative(item.modified),
            theme::regular_font(10.0),
            theme::dim(),
        );
    }
    if !item.is_dir {
        painter.text(
            pos2(size_right, rect.center().y),
            Align2::RIGHT_CENTER,
            format_bytes(item.size),
            theme::regular_font(10.5),
            theme::muted(),
        );
    }

    if resp.hovered() || selected {
        let rename_rect =
            Rect::from_center_size(pos2(rect.right() - 42.0, rect.center().y), vec2(26.0, 26.0));
        let delete_rect =
            Rect::from_center_size(pos2(rect.right() - 14.0, rect.center().y), vec2(26.0, 26.0));
        if files_row_svg_button(app, ui, rename_rect, SvgIcon::Pencil).clicked() {
            *action = Some(FileRowAction::Rename(item.name.clone()));
            return;
        }
        if files_row_vector_button(ui, delete_rect, Icon::Trash).clicked() {
            *action = Some(FileRowAction::Delete(item.name.clone()));
            return;
        }
    }

    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if resp.double_clicked() {
        *action = Some(if item.is_dir {
            FileRowAction::Enter(item.name.clone())
        } else {
            FileRowAction::Open(item.name.clone())
        });
    } else if resp.clicked() {
        *action = Some(FileRowAction::Select(item.name.clone()));
    }
}

fn files_square_button(ui: &mut Ui, icon: Icon, enabled: bool) -> Response {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(vec2(34.0, 34.0), sense);
    let fill = if !enabled {
        theme::card_active()
    } else if resp.hovered() {
        theme::card_hover()
    } else {
        theme::card()
    };
    rounded_border(ui.painter(), rect, 8.0, fill, theme::border());
    paint_icon(
        ui.painter(),
        Rect::from_center_size(rect.center(), vec2(15.0, 15.0)),
        icon,
        if enabled {
            theme::text()
        } else {
            theme::muted()
        },
        1.5,
    );
    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

fn files_square_svg_button(app: &mut App, ui: &mut Ui, icon: SvgIcon, enabled: bool) -> Response {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(vec2(34.0, 34.0), sense);
    let fill = if !enabled {
        theme::card_active()
    } else if resp.hovered() {
        theme::card_hover()
    } else {
        theme::card()
    };
    rounded_border(ui.painter(), rect, 8.0, fill, theme::border());
    let painter = ui.painter().with_clip_rect(rect);
    paint_svg_in_painter(
        app,
        &painter,
        rect.shrink(9.0),
        icon,
        if enabled {
            theme::text()
        } else {
            theme::muted()
        },
    );
    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

fn files_row_svg_button(app: &mut App, ui: &mut Ui, rect: Rect, icon: SvgIcon) -> Response {
    let resp = ui.interact(
        rect,
        Id::new(("files_row_svg", rect.min.x as i32, rect.min.y as i32)),
        Sense::click(),
    );
    if resp.hovered() {
        ui.painter()
            .rect_filled(rect, Rounding::same(6.0), theme::card_active());
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let painter = ui.painter().with_clip_rect(rect);
    paint_svg_in_painter(
        app,
        &painter,
        rect.shrink(6.0),
        icon,
        if resp.hovered() {
            ASTRAL_WHITE
        } else {
            theme::muted()
        },
    );
    resp
}

fn files_row_vector_button(ui: &mut Ui, rect: Rect, icon: Icon) -> Response {
    let resp = ui.interact(
        rect,
        Id::new(("files_row_icon", rect.min.x as i32, rect.min.y as i32)),
        Sense::click(),
    );
    if resp.hovered() {
        ui.painter()
            .rect_filled(rect, Rounding::same(6.0), theme::card_active());
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let painter = ui.painter().with_clip_rect(rect);
    paint_icon(
        &painter,
        rect.shrink(6.0),
        icon,
        if resp.hovered() {
            theme::red()
        } else {
            theme::muted()
        },
        1.5,
    );
    resp
}

fn files_breadcrumb(app: &mut App, ui: &mut Ui, inst: &Instance, width: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(width, 34.0), Sense::hover());
    let rect = Rect::from_min_size(
        pos2(rect.min.x.round(), rect.min.y.round()),
        vec2(width.round(), 34.0),
    );
    let mut segments: Vec<(String, String)> = vec![(inst.name.clone(), String::new())];
    let mut acc = String::new();
    for part in app.files_path.split('/').filter(|part| !part.is_empty()) {
        if !acc.is_empty() {
            acc.push('/');
        }
        acc.push_str(part);
        segments.push((part.to_owned(), acc.clone()));
    }
    let font = theme::semi_font(11.5);
    let mut x = rect.left() + 10.0;
    let mut target: Option<String> = None;
    let mut rects: Vec<(Rect, String, bool)> = Vec::new();
    for (index, (label, path)) in segments.iter().enumerate() {
        if index > 0 {
            x += 7.0;
        }
        let text_width = ui
            .fonts(|fonts| {
                fonts
                    .layout_no_wrap(label.clone(), font.clone(), theme::text())
                    .size()
                    .x
            })
            .round();
        let seg_rect =
            Rect::from_min_size(pos2(x.round(), rect.top()), vec2(text_width, rect.height()));
        let resp = ui.interact(
            seg_rect,
            Id::new(("files_crumb", index, path.as_str())),
            Sense::click(),
        );
        if resp.clicked() {
            target = Some(path.clone());
        }
        if resp.hovered() && index + 1 != segments.len() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        rects.push((seg_rect, label.clone(), index + 1 == segments.len()));
        x += text_width + 6.0;
    }
    let painter = ui.painter().with_clip_rect(rect);
    painter.rect_filled(rect, Rounding::same(9.0), theme::card());
    for (index, (seg_rect, label, last)) in rects.iter().enumerate() {
        if index > 0 {
            painter.text(
                pos2(seg_rect.left() - 7.0, rect.center().y),
                Align2::LEFT_CENTER,
                "/",
                font.clone(),
                theme::dim(),
            );
        }
        painter.text(
            pos2(seg_rect.left(), rect.center().y),
            Align2::LEFT_CENTER,
            label,
            font.clone(),
            if *last { theme::text() } else { theme::muted() },
        );
    }
    if let Some(path) = target {
        app.files_navigate_to(&path);
    }
}

fn files_danger_button(ui: &mut Ui, label: &str) -> Response {
    let width = ui
        .fonts(|fonts| {
            fonts
                .layout_no_wrap(label.to_owned(), theme::semi_font(12.5), Color32::WHITE)
                .size()
                .x
        })
        .round()
        + 34.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(width.max(80.0), 34.0), Sense::click());
    let fill = if resp.hovered() {
        Color32::from_rgb(255, 120, 120)
    } else {
        theme::red()
    };
    ui.painter().rect_filled(rect, Rounding::same(9.0), fill);
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        theme::semi_font(12.5),
        Color32::WHITE,
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

fn files_modal_overlay(app: &mut App, ctx: &egui::Context) {
    let Some(inst) = app.selected_instance() else {
        return;
    };
    if let Some(mut value) = app.files_new_folder.clone() {
        let mut confirm = false;
        let mut cancel = false;
        let mut close = false;
        modal_overlay(app, ctx, 430.0, 210.0, |ui, app| {
            close = modal_header(
                app,
                ui,
                tr("New folder"),
                Some(HeaderIcon::Vector(Icon::Folder)),
            );
            ui.horizontal(|ui| {
                ui.add_space(24.0);
                ui.vertical(|ui| {
                    ui.set_width((ui.available_width() - 24.0).max(160.0));
                    ui.add_space(10.0);
                    field_label(ui, tr("Folder name"));
                    let resp = ui.add_sized(
                        [ui.available_width(), 34.0],
                        egui::TextEdit::singleline(&mut value)
                            .vertical_align(Align::Center)
                            .margin(Margin::symmetric(10.0, 7.0)),
                    );
                    if resp.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        confirm = true;
                    }
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        if accent_button(ui, tr("Create"), !value.trim().is_empty()).clicked() {
                            confirm = true;
                        }
                        if secondary_button(ui, tr("Cancel")).clicked() {
                            cancel = true;
                        }
                    });
                });
            });
        });
        if confirm {
            match app.files_create_folder(&inst, &value) {
                Ok(()) => {
                    app.files_new_folder = None;
                    app.notify(tr("Folder created"));
                }
                Err(error) => app.notify_error(error),
            }
        } else if cancel || close {
            app.files_new_folder = None;
        } else {
            app.files_new_folder = Some(value);
        }
        return;
    }
    if let Some((from, mut value)) = app.files_rename.clone() {
        let mut confirm = false;
        let mut cancel = false;
        let mut close = false;
        modal_overlay(app, ctx, 430.0, 210.0, |ui, app| {
            close = modal_header(app, ui, tr("Rename"), Some(HeaderIcon::Vector(Icon::File)));
            ui.horizontal(|ui| {
                ui.add_space(24.0);
                ui.vertical(|ui| {
                    ui.set_width((ui.available_width() - 24.0).max(160.0));
                    ui.add_space(10.0);
                    field_label(ui, tr("New name"));
                    let resp = ui.add_sized(
                        [ui.available_width(), 34.0],
                        egui::TextEdit::singleline(&mut value)
                            .vertical_align(Align::Center)
                            .margin(Margin::symmetric(10.0, 7.0)),
                    );
                    if resp.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        confirm = true;
                    }
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        if accent_button(ui, tr("Save"), !value.trim().is_empty()).clicked() {
                            confirm = true;
                        }
                        if secondary_button(ui, tr("Cancel")).clicked() {
                            cancel = true;
                        }
                    });
                });
            });
        });
        if confirm {
            match app.files_rename_entry(&inst, &from, &value) {
                Ok(()) => {
                    app.files_rename = None;
                    app.notify(tr("Renamed"));
                }
                Err(error) => app.notify_error(error),
            }
        } else if cancel || close {
            app.files_rename = None;
        } else {
            app.files_rename = Some((from, value));
        }
        return;
    }
    if let Some(target) = app.files_delete.clone() {
        let mut confirm = false;
        let mut cancel = false;
        let mut close = false;
        modal_overlay(app, ctx, 440.0, 220.0, |ui, app| {
            close = modal_header(
                app,
                ui,
                tr("Delete"),
                Some(HeaderIcon::Astral(AstralIcon::Trash)),
            );
            ui.horizontal(|ui| {
                ui.add_space(24.0);
                ui.vertical(|ui| {
                    ui.set_width((ui.available_width() - 24.0).max(200.0));
                    ui.add_space(12.0);
                    ui.label(
                        RichText::new(format!("{} «{}»?", tr("Delete"), target))
                            .font(theme::semi_font(13.0))
                            .color(theme::text()),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(tr("This action cannot be undone."))
                            .font(theme::regular_font(11.5))
                            .color(theme::muted()),
                    );
                    ui.add_space(16.0);
                    ui.horizontal(|ui| {
                        if files_danger_button(ui, tr("Delete")).clicked() {
                            confirm = true;
                        }
                        if secondary_button(ui, tr("Cancel")).clicked() {
                            cancel = true;
                        }
                    });
                });
            });
        });
        if confirm {
            match app.files_delete_entry(&inst, &target) {
                Ok(()) => {
                    app.files_delete = None;
                    app.notify(tr("Deleted"));
                }
                Err(error) => {
                    app.files_delete = None;
                    app.notify_error(error);
                }
            }
        } else if cancel || close {
            app.files_delete = None;
        }
    }
}

fn worlds_tab(app: &mut App, ui: &mut Ui, inst: &Instance) {
    ui.horizontal(|ui| {
        if ui.button(tr("Open saves folder")).clicked() {
            open_folder(&app.paths.instance_dir(inst).join("saves"));
        }
    });
    ui.add_space(10.0);
    let worlds = mc::world_list(inst, &app.paths);
    if worlds.is_empty() {
        ui.label(
            RichText::new(tr("No worlds yet — create one in-game."))
                .font(theme::regular_font(12.0))
                .color(theme::muted()),
        );
        return;
    }
    for world in worlds {
        let confirm = app
            .world_delete_confirm
            .as_ref()
            .map(|(id, name)| id == &inst.id && name == &world)
            .unwrap_or(false);
        egui::Frame::none()
            .fill(theme::card())
            .rounding(Rounding::same(9.0))
            .stroke(Stroke::new(1.0, theme::border_soft()))
            .inner_margin(Margin::symmetric(12.0, 8.0))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    paint_icon(
                        ui.painter(),
                        Rect::from_min_size(ui.cursor().min, vec2(20.0, 20.0)),
                        Icon::Folder,
                        theme::accent(),
                        1.5,
                    );
                    ui.add_space(28.0);
                    ui.label(
                        RichText::new(&world)
                            .font(theme::regular_font(13.0))
                            .color(theme::text()),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if confirm {
                            if secondary_button(ui, tr("Cancel")).clicked() {
                                app.world_delete_confirm = None;
                            }
                            if secondary_button(ui, tr("Delete forever")).clicked() {
                                app.delete_world(&inst.id, &world);
                                app.world_delete_confirm = None;
                            }
                        } else {
                            if secondary_button(ui, tr("Delete")).clicked() {
                                app.world_delete_confirm = Some((inst.id.clone(), world.clone()));
                            }
                            if secondary_button(ui, tr("Open")).clicked() {
                                open_folder(
                                    &app.paths.instance_dir(inst).join("saves").join(&world),
                                );
                            }
                            if secondary_button(ui, tr("▶ Play")).clicked() {
                                app.play_world(&inst.id, &world);
                            }
                        }
                    });
                });
            });
        ui.add_space(7.0);
    }
}

struct ServerView {
    instance_id: String,
    running: bool,
    blocked: bool,
    address: String,
    gamemode: String,
    uptime: u64,
    cpu: f32,
    mem_mb: f64,
    net_in: f64,
    net_out: f64,
    disk_used: u64,
    disk_total: u64,
    cpu_hist: Vec<f32>,
    mem_hist: Vec<f32>,
    net_in_hist: Vec<f32>,
    net_out_hist: Vec<f32>,
    logs: Vec<String>,
}

fn server_view(app: &mut App, inst: &Instance, folder: &std::path::Path) -> ServerView {
    let mut view = ServerView {
        instance_id: inst.id.clone(),
        running: false,
        blocked: false,
        address: String::new(),
        gamemode: String::new(),
        uptime: 0,
        cpu: 0.0,
        mem_mb: 0.0,
        net_in: 0.0,
        net_out: 0.0,
        disk_used: 0,
        disk_total: 0,
        cpu_hist: Vec::new(),
        mem_hist: Vec::new(),
        net_in_hist: Vec::new(),
        net_out_hist: Vec::new(),
        logs: Vec::new(),
    };

    if let Some(server) = app
        .server
        .as_mut()
        .filter(|server| server.instance_id == inst.id)
    {
        server.sample();
        view.running = true;
        view.uptime = server.started.elapsed().as_secs();
        view.address = server.metrics.address.clone();
        view.gamemode = server.metrics.gamemode.clone();
        view.cpu = server.metrics.cpu;
        view.mem_mb = server.metrics.mem_mb;
        view.net_in = server.metrics.net_in;
        view.net_out = server.metrics.net_out;
        view.disk_used = server.metrics.disk_used;
        view.disk_total = server.metrics.disk_total;
        for point in &server.metrics.history {
            view.cpu_hist.push(point.cpu);
            view.mem_hist.push(point.mem_mb);
            view.net_in_hist.push(point.net_in);
            view.net_out_hist.push(point.net_out);
        }
        view.logs = server.output(600);
        return view;
    }

    view.blocked = app.server.is_some();
    let (address, gamemode) = crate::server::server_summary(folder);
    view.address = address;
    view.gamemode = gamemode;
    if let Some((id, logs)) = app.server_logs_cache.as_ref() {
        if id == &inst.id {
            view.logs = logs.clone();
        }
    }
    let fresh = app
        .server_disk
        .as_ref()
        .map(|(id, _, _, at)| id == &inst.id && at.elapsed().as_secs() < 5)
        .unwrap_or(false);
    if fresh {
        if let Some((_, used, total, _)) = app.server_disk.as_ref() {
            view.disk_used = *used;
            view.disk_total = *total;
        }
    } else {
        let used = crate::server::folder_size(folder);
        let total = crate::win::disk_space(folder)
            .map(|(total, _free)| total)
            .unwrap_or(0);
        app.server_disk = Some((inst.id.clone(), used, total, std::time::Instant::now()));
        view.disk_used = used;
        view.disk_total = total;
    }
    view
}

fn server_tab(app: &mut App, ui: &mut Ui, inst: &Instance, page_bottom: f32) {
    let config = crate::server::ServerConfig::load(&app.paths, inst);
    let folder = config.folder_path(&app.paths, inst);
    let view = server_view(app, inst, &folder);

    const CHARTS_H: f32 = 160.0;
    let row_top = ui.cursor().top();
    let row_h = ((page_bottom - 24.0 - CHARTS_H - 12.0 - row_top).floor()).max(140.0);
    let total = ui.available_width();
    let usable = (total - 24.0).max(360.0);
    let base = (usable / 3.0).floor();
    let rem = (usable - base * 3.0).round();
    let chart_widths = [base, base, base + rem];
    let metrics_w = chart_widths[2];
    let console_w = chart_widths[0] + 12.0 + chart_widths[1];
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 12.0;
        server_console(app, ui, console_w, row_h, &view);
        server_metrics_column(app, ui, metrics_w, row_h, &inst, &view, &config);
    });

    ui.add_space(5.0);
    server_charts(app, ui, &view, &config, CHARTS_H, chart_widths);

    if view.running {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(700));
    }
}

#[allow(dead_code)]
fn server_action_button(
    ui: &mut Ui,
    label: &str,
    width: f32,
    fill: Color32,
    fg: Color32,
    border: bool,
    enabled: bool,
    salt: &str,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(
        vec2(width, 34.0),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let fill = if !enabled {
        theme::card_active()
    } else if resp.hovered() {
        if fill == theme::accent() {
            theme::accent_hover()
        } else if fill == theme::red() {
            Color32::from_rgb(255, 120, 120)
        } else if fill == theme::card() {
            theme::card_hover()
        } else {
            fill
        }
    } else {
        fill
    };
    let fg = if enabled { fg } else { theme::muted() };
    if border {
        rounded_border(ui.painter(), rect, 9.0, fill, theme::border());
    } else {
        ui.painter().rect_filled(rect, Rounding::same(9.0), fill);
    }
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        theme::semi_font(13.0),
        fg,
    );
    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let _ = salt;
    resp
}

fn server_console(app: &mut App, ui: &mut Ui, width: f32, height: f32, view: &ServerView) {
    let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    let painter = ui.painter().with_clip_rect(rect);
    painter.rect_filled(rect, Rounding::same(10.0), server_console_bg());

    let log_rect = Rect::from_min_max(
        rect.min + vec2(12.0, 10.0),
        pos2(rect.right() - 12.0, rect.bottom() - 44.0),
    );
    let mut log_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(log_rect)
            .layout(Layout::top_down(Align::Min)),
    );
    log_ui.set_clip_rect(log_rect);
    ScrollArea::vertical()
        .id_salt(("server_console", &view.instance_id))
        .auto_shrink([false, false])
        .stick_to_bottom(true)
        .show(&mut log_ui, |ui| {
            ui.set_width(log_rect.width());
            if view.logs.is_empty() {
                ui.add_space(4.0);
                ui.label(
                    RichText::new(tr(
                        "Server console is empty. Start the server to see logs here.",
                    ))
                    .font(theme::regular_font(12.0))
                    .color(theme::muted()),
                );
            } else {
                ui.add(
                    egui::Label::new(server_log_job(&view.logs))
                        .wrap_mode(egui::TextWrapMode::Extend),
                );
            }
        });

    let divider_y = rect.bottom() - 42.0;
    painter.hline(
        rect.x_range().shrink(12.0),
        divider_y,
        Stroke::new(1.0, theme::border_soft()),
    );
    let input_rect = Rect::from_min_max(
        pos2(rect.left() + 14.0, divider_y + 6.0),
        pos2(rect.right() - 14.0, rect.bottom() - 7.0),
    );
    let mut input_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(input_rect)
            .layout(Layout::left_to_right(Align::Center)),
    );
    input_ui.set_clip_rect(input_rect);
    input_ui.horizontal_centered(|ui| {
        ui.label(
            RichText::new("›")
                .font(theme::mono_font(15.0))
                .color(theme::accent()),
        );
        let edit = ui.add_sized(
            [ui.available_width().max(60.0), 24.0],
            egui::TextEdit::singleline(&mut app.server_command)
                .frame(false)
                .vertical_align(Align::Center)
                .margin(Margin::ZERO)
                .hint_text(tr("Type a command…"))
                .font(theme::mono_font(12.0)),
        );
        if edit.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            let command = app.server_command.trim().to_owned();
            if !command.is_empty() {
                if view.running {
                    app.send_server_command(&command);
                    app.server_command.clear();
                }
                edit.request_focus();
            }
        }
    });
}

fn server_log_job(lines: &[String]) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = f32::INFINITY;
    let font = theme::mono_font(11.5);
    for line in lines {
        let level = ["ERROR", "FATAL", "WARN", "INFO"]
            .iter()
            .find_map(|level| line.find(level).map(|pos| (pos, *level)));
        if let Some((pos, level)) = level {
            let color = match level {
                "ERROR" | "FATAL" => theme::red(),
                "WARN" => theme::yellow(),
                _ => Color32::from_rgb(96, 165, 250),
            };
            job.append(
                &line[..pos],
                0.0,
                egui::TextFormat {
                    font_id: font.clone(),
                    color: theme::dim(),
                    ..Default::default()
                },
            );
            job.append(
                level,
                0.0,
                egui::TextFormat {
                    font_id: font.clone(),
                    color,
                    ..Default::default()
                },
            );
            job.append(
                &line[pos + level.len()..],
                0.0,
                egui::TextFormat {
                    font_id: font.clone(),
                    color: theme::text(),
                    ..Default::default()
                },
            );
        } else {
            job.append(
                line,
                0.0,
                egui::TextFormat {
                    font_id: font.clone(),
                    color: theme::text(),
                    ..Default::default()
                },
            );
        }
        job.append(
            "\n",
            0.0,
            egui::TextFormat {
                font_id: font.clone(),
                color: theme::text(),
                ..Default::default()
            },
        );
    }
    job
}

fn server_metrics_column(
    app: &mut App,
    ui: &mut Ui,
    width: f32,
    height: f32,
    inst: &Instance,
    view: &ServerView,
    _config: &crate::server::ServerConfig,
) {
    ui.vertical(|ui| {
        ui.set_width(width);
        ui.set_height(height);
        ui.spacing_mut().item_spacing.y = 5.0;
        let controls_h = 34.0;
        let card_h = ((height - controls_h * 2.0 - 20.0) / 3.0)
            .floor()
            .clamp(26.0, 140.0);
        let last_card_h = (height - controls_h * 2.0 - 20.0 - card_h * 2.0).max(26.0);
        server_controls(app, ui, inst, width, controls_h, view);
        server_settings_row(app, ui, inst, width, controls_h);
        server_address_card(app, ui, width, card_h, &view.address);
        server_info_card(
            app,
            ui,
            width,
            card_h,
            SvgIcon::Clock,
            tr("Uptime"),
            &format_uptime(view.uptime),
        );
        server_info_card(
            app,
            ui,
            width,
            last_card_h,
            SvgIcon::HardDrive,
            tr("Disk"),
            &format!(
                "{} / {}",
                format_bytes(view.disk_used.max(1)),
                format_bytes(view.disk_total.max(1))
            ),
        );
    });
}

fn server_controls(
    app: &mut App,
    ui: &mut Ui,
    inst: &Instance,
    width: f32,
    height: f32,
    view: &ServerView,
) {
    let (area, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    let gap = 5.0;
    let btn_h = height;
    let top = area.top().round();
    let icon_w = height;
    let primary_w = (width - icon_w - gap).max(60.0);
    let mut x = area.left().round();
    let mut next = |w: f32| {
        let rect = Rect::from_min_size(pos2(x, top), vec2(w, btn_h));
        x += w + gap;
        rect
    };

    let waiting = app
        .server_stop_at
        .map(|started| started.elapsed().as_secs_f32())
        .unwrap_or(0.0);
    let (label, fill, fg, enabled) = if !view.running {
        (
            tr("Start"),
            theme::accent(),
            theme::on_accent(),
            !view.blocked,
        )
    } else if app.server_stop_at.is_some() {
        if waiting >= 5.0 {
            (tr("Kill"), theme::red(), Color32::WHITE, true)
        } else {
            (tr("Stopping…"), theme::card_active(), theme::muted(), false)
        }
    } else {
        (tr("Stop"), theme::red(), Color32::WHITE, true)
    };
    if server_small_button(
        ui,
        next(primary_w),
        label,
        fill,
        fg,
        false,
        enabled,
        "server_primary",
    )
    .clicked()
    {
        if !view.running {
            app.start_server(&inst.id);
        } else if app.server_stop_at.is_some() {
            app.kill_server();
        } else {
            app.stop_server();
        }
    }
    if server_icon_button(
        app,
        ui,
        next(icon_w),
        SvgIcon::Restart,
        view.running,
        "server_restart",
    )
    .clicked()
    {
        app.restart_server(&inst.id);
    }
}

fn server_settings_row(app: &mut App, ui: &mut Ui, inst: &Instance, width: f32, height: f32) {
    let (area, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    let rect = Rect::from_min_size(
        pos2(area.left().round(), area.top().round()),
        vec2(width.round(), height.round()),
    );
    let resp = ui.interact(
        rect,
        Id::new(("server_settings_row", rect.min.x as i32, rect.min.y as i32)),
        Sense::click(),
    );
    let fill = if resp.hovered() {
        theme::card_hover()
    } else {
        theme::card()
    };
    rounded_border(ui.painter(), rect, 8.0, fill, theme::border());
    paint_astral_icon(
        app,
        ui,
        Rect::from_center_size(
            pos2((rect.left() + 20.0).round(), (rect.center().y).round()),
            vec2(18.0, 18.0),
        ),
        AstralIcon::Settings,
        if resp.hovered() {
            ASTRAL_WHITE
        } else {
            ASTRAL_PRIMARY
        },
    );
    ui.painter().text(
        pos2((rect.left() + 38.0).round(), (rect.center().y).round()),
        Align2::LEFT_CENTER,
        tr("Settings"),
        theme::semi_font(11.5),
        theme::text(),
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if resp.clicked() {
        app.open_server_settings(&inst.id);
    }
}

fn server_small_button(
    ui: &mut Ui,
    rect: Rect,
    label: &str,
    fill: Color32,
    fg: Color32,
    border: bool,
    enabled: bool,
    salt: &str,
) -> Response {
    let rect = Rect::from_min_size(
        pos2(rect.min.x.round(), rect.min.y.round()),
        vec2(rect.width().round(), rect.height().round()),
    );
    let resp = ui.interact(
        rect,
        Id::new((salt, rect.min.x as i32, rect.min.y as i32)),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let fill = if !enabled {
        theme::card_active()
    } else if resp.hovered() {
        if fill == theme::accent() {
            theme::accent_hover()
        } else if fill == theme::red() {
            Color32::from_rgb(255, 120, 120)
        } else if fill == theme::card() {
            theme::card_hover()
        } else {
            fill
        }
    } else {
        fill
    };
    if border {
        rounded_border(ui.painter(), rect, 8.0, fill, theme::border());
    } else {
        ui.painter().rect_filled(rect, Rounding::same(8.0), fill);
    }
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        theme::semi_font(11.0),
        if enabled { fg } else { theme::muted() },
    );
    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

fn server_icon_button(
    app: &mut App,
    ui: &mut Ui,
    rect: Rect,
    icon: SvgIcon,
    enabled: bool,
    salt: &str,
) -> Response {
    let rect = Rect::from_min_size(
        pos2(rect.min.x.round(), rect.min.y.round()),
        vec2(rect.width().round(), rect.height().round()),
    );
    let resp = ui.interact(
        rect,
        Id::new((salt, rect.min.x as i32, rect.min.y as i32)),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let fill = if !enabled {
        theme::card_active()
    } else if resp.hovered() {
        theme::card_hover()
    } else {
        theme::card()
    };
    rounded_border(ui.painter(), rect, 8.0, fill, theme::border());
    let painter = ui.painter().with_clip_rect(rect);
    paint_svg_in_painter(
        app,
        &painter,
        rect.shrink(8.0),
        icon,
        if enabled {
            theme::text()
        } else {
            theme::muted()
        },
    );
    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

fn server_info_card(
    app: &mut App,
    ui: &mut Ui,
    width: f32,
    height: f32,
    icon: SvgIcon,
    label: &str,
    value: &str,
) {
    let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    let rect = Rect::from_min_max(
        pos2(rect.min.x.round(), rect.min.y.round()),
        pos2((rect.min.x + width).round(), (rect.min.y + height).round()),
    );
    let painter = ui.painter().with_clip_rect(rect);
    painter.rect_filled(rect, Rounding::same(9.0), theme::card());
    let center_y = ((rect.top() + rect.bottom()) * 0.5).round();
    let tile = Rect::from_center_size(
        pos2((rect.left() + 27.0).round(), center_y),
        vec2(30.0, 30.0),
    );
    painter.rect_filled(tile, Rounding::same(8.0), ASTRAL_BG);
    paint_svg_in_painter(app, &painter, tile.shrink(7.5), icon, ASTRAL_PRIMARY);
    let text_x = (rect.left() + 50.0).round();
    painter.text(
        pos2(text_x, (center_y - 8.0).round()),
        Align2::LEFT_CENTER,
        label,
        theme::regular_font(9.5),
        theme::muted(),
    );
    painter.text(
        pos2(text_x, (center_y + 8.0).round()),
        Align2::LEFT_CENTER,
        value,
        theme::semi_font(12.5),
        theme::text(),
    );
}

fn server_address_card(app: &mut App, ui: &mut Ui, width: f32, height: f32, address: &str) {
    let (rect, resp) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    let rect = Rect::from_min_max(
        pos2(rect.min.x.round(), rect.min.y.round()),
        pos2((rect.min.x + width).round(), (rect.min.y + height).round()),
    );
    let painter = ui.painter().with_clip_rect(rect);
    let fill = theme::card();
    painter.rect_filled(rect, Rounding::same(9.0), fill);
    let center_y = ((rect.top() + rect.bottom()) * 0.5).round();
    let tile = Rect::from_center_size(
        pos2((rect.left() + 27.0).round(), center_y),
        vec2(30.0, 30.0),
    );
    painter.rect_filled(tile, Rounding::same(8.0), ASTRAL_BG);
    paint_svg_in_painter(
        app,
        &painter,
        tile.shrink(7.5),
        SvgIcon::Wifi,
        ASTRAL_PRIMARY,
    );
    let text_x = (rect.left() + 50.0).round();
    painter.text(
        pos2(text_x, (center_y - 8.0).round()),
        Align2::LEFT_CENTER,
        tr("Address"),
        theme::regular_font(9.5),
        theme::muted(),
    );
    painter.text(
        pos2(text_x, (center_y + 8.0).round()),
        Align2::LEFT_CENTER,
        address,
        theme::semi_font(12.5),
        theme::text(),
    );

    let copied_at = app.address_copied_at;
    let elapsed = copied_at
        .map(|at| at.elapsed().as_secs_f32())
        .unwrap_or(f32::MAX);
    let animating = elapsed < 0.7;
    let (icon, icon_color, icon_size) = if animating {
        let t = (elapsed / 0.7).clamp(0.0, 1.0);
        let scale = 1.0 + 0.45 * (1.0 - t) * (std::f32::consts::PI * t).sin();
        (SvgIcon::Check, theme::accent(), 13.0 * scale)
    } else {
        (
            SvgIcon::Copy,
            if resp.hovered() {
                ASTRAL_WHITE
            } else {
                theme::muted()
            },
            13.0,
        )
    };
    paint_svg_in_painter(
        app,
        &painter,
        Rect::from_center_size(
            pos2((rect.right() - 16.0).round(), center_y),
            vec2(icon_size, icon_size),
        ),
        icon,
        icon_color,
    );
    if animating {
        ui.ctx().request_repaint();
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let resp = resp.on_hover_text(tr("Click to copy"));
    if resp.clicked() {
        ui.ctx().copy_text(address.to_owned());
        app.address_copied_at = Some(std::time::Instant::now());
        app.notify(tr("Address copied"));
    }
}

fn server_charts(
    app: &mut App,
    ui: &mut Ui,
    view: &ServerView,
    config: &crate::server::ServerConfig,
    height: f32,
    widths: [f32; 3],
) {
    let gap = 12.0;
    let memory_max = (config.memory_mb.max(1024) as f32) / 1024.0;
    let net_max = view
        .net_in_hist
        .iter()
        .chain(view.net_out_hist.iter())
        .fold(0.05f32, |acc, value| acc.max(*value))
        * 1.25;
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        server_chart(
            app,
            ui,
            vec2(widths[0], height),
            &format!("CPU • {:.2}%", view.cpu),
            &[(&view.cpu_hist, theme::accent())],
            100.0,
            "100.00%",
            "0.00%",
            None,
        );
        server_chart(
            app,
            ui,
            vec2(widths[1], height),
            &format!(
                "{} • {:.2} / {:.1} GiB",
                tr("Memory"),
                view.mem_mb / 1024.0,
                memory_max
            ),
            &[(&view.mem_hist, theme::accent())],
            memory_max.max(0.1),
            &format!("{memory_max:.1} GiB"),
            "0 MiB",
            None,
        );
        let net_in = Color32::from_rgb(250, 204, 21);
        let net_out = Color32::from_rgb(34, 211, 238);
        let net_top = if net_max < 10.0 {
            format!("{net_max:.2} MiB/s")
        } else {
            format!("{net_max:.0} MiB/s")
        };
        server_chart(
            app,
            ui,
            vec2(widths[2], height),
            &format!(
                "{} • {:.2} / {:.2} MiB/s",
                tr("Network"),
                view.net_in / 1_048_576.0,
                view.net_out / 1_048_576.0
            ),
            &[(&view.net_in_hist, net_in), (&view.net_out_hist, net_out)],
            net_max,
            &net_top,
            "0 MiB/s",
            Some((
                SvgIcon::CloudDownload,
                net_in,
                SvgIcon::CloudUpload,
                net_out,
            )),
        );
    });
}

fn server_chart(
    app: &mut App,
    ui: &mut Ui,
    size: egui::Vec2,
    title: &str,
    series: &[(&[f32], Color32)],
    max: f32,
    top_label: &str,
    bottom_label: &str,
    legend: Option<(SvgIcon, Color32, SvgIcon, Color32)>,
) {
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let rect = Rect::from_min_max(
        pos2(rect.min.x.round(), rect.min.y.round()),
        pos2((rect.min.x + size.x).round(), (rect.min.y + size.y).round()),
    );
    let painter = ui.painter().with_clip_rect(rect);
    painter.rect_filled(rect, Rounding::same(10.0), theme::card());
    painter.rect_stroke(
        rect,
        Rounding::same(10.0),
        Stroke::new(1.0, theme::border_soft()),
    );
    let compact = size.y < 120.0;
    painter.text(
        pos2(
            (rect.left() + 12.0).round(),
            (rect.top() + if compact { 10.0 } else { 12.0 }).round(),
        ),
        Align2::LEFT_CENTER,
        title,
        theme::semi_font(if compact { 10.0 } else { 10.5 }),
        theme::text(),
    );
    if let Some((left_icon, left_color, right_icon, right_color)) = legend {
        let y = (rect.top() + if compact { 11.0 } else { 13.0 }).round();
        let size = 12.0;
        let x_right = (rect.right() - 12.0 - size * 0.5).round();
        let x_left = x_right - size - 6.0;
        paint_svg_in_painter(
            app,
            &painter,
            Rect::from_center_size(pos2(x_left, y), vec2(size, size)),
            left_icon,
            left_color,
        );
        paint_svg_in_painter(
            app,
            &painter,
            Rect::from_center_size(pos2(x_right, y), vec2(size, size)),
            right_icon,
            right_color,
        );
    }

    let graph = Rect::from_min_max(
        pos2(
            (rect.left() + 58.0).round(),
            (rect.top() + if compact { 26.0 } else { 34.0 }).round(),
        ),
        pos2(
            (rect.right() - 14.0).round(),
            (rect.bottom() - if compact { 9.0 } else { 18.0 }).round(),
        ),
    );
    for i in 0..=2 {
        let t = i as f32 / 2.0;
        painter.hline(
            graph.x_range(),
            (graph.bottom() - graph.height() * t).round(),
            Stroke::new(1.0, theme::border_soft()),
        );
    }
    painter.text(
        pos2((rect.left() + 14.0).round(), graph.top()),
        Align2::LEFT_CENTER,
        top_label,
        theme::regular_font(10.0),
        theme::dim(),
    );
    painter.text(
        pos2((rect.left() + 14.0).round(), graph.bottom()),
        Align2::LEFT_CENTER,
        bottom_label,
        theme::regular_font(10.0),
        theme::dim(),
    );
    for (data, color) in series {
        if data.len() >= 2 {
            let points = chart_points(data, graph, max);
            let fill = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 26);
            let mut mesh = Mesh::default();
            for point in &points {
                mesh.colored_vertex(*point, fill);
            }
            for point in &points {
                mesh.colored_vertex(pos2(point.x, graph.bottom()), fill);
            }
            let count = points.len() as u32;
            for index in 0..count.saturating_sub(1) {
                mesh.add_triangle(index, index + 1, count + index);
                mesh.add_triangle(index + 1, count + index + 1, count + index);
            }
            painter.add(Shape::mesh(mesh));
            painter.add(Shape::line(points, Stroke::new(1.6, *color)));
        } else if let Some(last) = data.last() {
            let y = graph.bottom() - graph.height() * (last / max.max(0.001)).clamp(0.0, 1.0);
            painter.circle_filled(pos2(graph.right(), y), 2.0, *color);
        }
    }
}

fn chart_points(data: &[f32], rect: Rect, max: f32) -> Vec<egui::Pos2> {
    let max = max.max(0.001);
    let count = data.len();
    data.iter()
        .enumerate()
        .map(|(index, value)| {
            let t = if count <= 1 {
                1.0
            } else {
                index as f32 / (count - 1) as f32
            };
            pos2(
                rect.left() + rect.width() * t,
                rect.bottom() - rect.height() * (*value / max).clamp(0.0, 1.0),
            )
        })
        .collect()
}

fn format_uptime(secs: u64) -> String {
    format!(
        "{:02}h {:02}m {:02}s",
        secs / 3600,
        (secs / 60) % 60,
        secs % 60
    )
}

fn translate_gamemode(value: &str) -> String {
    match value.to_ascii_lowercase().as_str() {
        "survival" => tr("Survival").to_owned(),
        "creative" => tr("Creative").to_owned(),
        "adventure" => tr("Adventure").to_owned(),
        "spectator" => tr("Spectator").to_owned(),
        _ => value.to_owned(),
    }
}

fn server_console_bg() -> Color32 {
    if theme::is_light() {
        Color32::from_rgb(248, 249, 252)
    } else {
        Color32::from_rgb(10, 10, 12)
    }
}

const LOG_FAB_RADIUS: f32 = 18.0;
const LOG_FAB_HOLE: f32 = 21.0;

fn logs_tab(app: &mut App, ui: &mut Ui, inst: &Instance, page_bottom: f32) {
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_secs(1));
    let clear_from = app
        .logs_clear
        .as_ref()
        .filter(|(id, _)| id == &inst.id)
        .map(|(_, at)| *at);
    let log_text = match clear_from {
        Some(from) => mc::tail_log_from(inst, &app.paths, 400, from),
        None => mc::tail_log(inst, &app.paths, 400),
    };
    let job = log_layout(&log_text);

    let top = ui.cursor().top();
    let height = (page_bottom - 24.0 - top).max(120.0);
    egui::Frame::none()
        .fill(Color32::from_rgb(12, 12, 15))
        .stroke(Stroke::new(1.0, theme::border_soft()))
        .rounding(Rounding::same(10.0))
        .inner_margin(Margin::same(0.0))
        .show(ui, |ui| {
            let base = ui.style().as_ref().clone();
            let mut style = page_scroll_style(&base);
            style.visuals.clip_rect_margin = 0.0;
            ui.set_style(style);
            ui.set_width(ui.available_width());
            ui.set_min_height(height);

            let area =
                Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), height));
            let gutter = ui.style().spacing.scroll.allocated_width();
            let band = page_scroll_track();
            let line = Stroke::new(1.0, theme::border());
            let fab_center = pos2(
                area.right() - LOG_FAB_HOLE - 1.0,
                area.bottom() - LOG_FAB_HOLE - 1.0,
            );
            let ring_outer = LOG_FAB_HOLE + gutter;
            let painter = ui.painter();
            painter.rect_filled(
                Rect::from_min_max(
                    pos2(area.right() - gutter, area.top() + 1.0),
                    pos2(area.right() - 1.0, area.bottom() - 1.0),
                ),
                Rounding {
                    ne: 9.0,
                    se: 9.0,
                    ..Default::default()
                },
                band,
            );
            painter.rect_filled(
                Rect::from_min_max(
                    pos2(area.left() + 1.0, area.bottom() - gutter),
                    pos2(area.right() - gutter, area.bottom() - 1.0),
                ),
                Rounding {
                    sw: 9.0,
                    ..Default::default()
                },
                band,
            );

            // Keep the handles away from the rounded corners so they never
            // spill outside the console border.
            let bar_area = Rect::from_min_max(
                pos2(area.left() + 10.0, area.top() + 10.0),
                pos2(area.right() - 10.0, area.bottom() - 10.0),
            );
            let mut scroll = ScrollArea::both()
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
                .scroll_bar_rect(bar_area)
                .auto_shrink([false, false])
                .max_height(height)
                .stick_to_bottom(true);
            if app.logs_scroll_bottom {
                scroll = scroll.vertical_scroll_offset(f32::INFINITY);
            }
            scroll.show(ui, |ui| {
                egui::Frame::none()
                    .inner_margin(Margin {
                        left: 12.0,
                        right: 12.0,
                        top: 12.0,
                        bottom: 12.0,
                    })
                    .show(ui, |ui| {
                        ui.add(egui::Label::new(job).wrap_mode(egui::TextWrapMode::Extend));
                    });
            });
            app.logs_scroll_bottom = false;

            // Draw the frame on top so it wraps the FAB with the same band
            // thickness as the scrollbar rails.
            let painter = ui.painter();
            let line_dx =
                (fab_center.x - (area.right() - gutter)).clamp(-LOG_FAB_HOLE, LOG_FAB_HOLE);
            let line_dy =
                (fab_center.y - (area.bottom() - gutter)).clamp(-LOG_FAB_HOLE, LOG_FAB_HOLE);
            let x_hit = (LOG_FAB_HOLE * LOG_FAB_HOLE - line_dx * line_dx)
                .max(0.0)
                .sqrt();
            let y_hit = (LOG_FAB_HOLE * LOG_FAB_HOLE - line_dy * line_dy)
                .max(0.0)
                .sqrt();
            let theta_h = line_dy.atan2(-y_hit);
            let theta_end = (-x_hit).atan2(line_dx) + std::f32::consts::TAU;
            let steps = 48usize;
            let mut mesh = egui::Mesh::default();
            for i in 0..steps {
                let t0 = i as f32 / steps as f32;
                let t1 = (i + 1) as f32 / steps as f32;
                let a0 = theta_h + (theta_end - theta_h) * t0;
                let a1 = theta_h + (theta_end - theta_h) * t1;
                let d0 = vec2(a0.cos(), a0.sin());
                let d1 = vec2(a1.cos(), a1.sin());
                let base = mesh.vertices.len() as u32;
                mesh.colored_vertex(fab_center + d0 * LOG_FAB_HOLE, band);
                mesh.colored_vertex(fab_center + d0 * ring_outer, band);
                mesh.colored_vertex(fab_center + d1 * LOG_FAB_HOLE, band);
                mesh.colored_vertex(fab_center + d1 * ring_outer, band);
                mesh.add_triangle(base, base + 1, base + 2);
                mesh.add_triangle(base + 1, base + 3, base + 2);
            }
            painter.add(egui::Shape::mesh(mesh));
            painter.line_segment(
                [
                    pos2(area.right() - gutter, area.top() + 1.0),
                    pos2(area.right() - gutter, fab_center.y - x_hit),
                ],
                line,
            );
            painter.line_segment(
                [
                    pos2(area.left() + 1.0, area.bottom() - gutter),
                    pos2(fab_center.x - y_hit, area.bottom() - gutter),
                ],
                line,
            );
            let mut arc = Vec::with_capacity(steps + 1);
            for i in 0..=steps {
                let t = i as f32 / steps as f32;
                let angle = theta_h + (theta_end - theta_h) * t;
                arc.push(fab_center + vec2(angle.cos(), angle.sin()) * LOG_FAB_HOLE);
            }
            painter.add(egui::Shape::line(arc, line));
            painter.circle_filled(fab_center, LOG_FAB_HOLE, Color32::from_rgb(12, 12, 15));
            painter.circle_stroke(
                fab_center,
                LOG_FAB_HOLE,
                Stroke::new(1.0, theme::border()),
            );

            logs_actions_overlay(app, ui, inst, fab_center, &log_text);
        });
}

fn logs_actions_overlay(
    app: &mut App,
    ui: &Ui,
    inst: &Instance,
    fab_center: egui::Pos2,
    log_text: &str,
) {
    let ctx = ui.ctx().clone();
    let fab_radius = LOG_FAB_RADIUS;
    let open = app.logs_fab_open;
    let anim = ctx.animate_bool_with_time(
        Id::new(("logs_fab_anim", inst.id.as_str())),
        open,
        0.22,
    );
    let actions = [
        (SvgIcon::Copy, tr("Copy log"), 180.0_f32, "copy"),
        (SvgIcon::FolderOpen, tr("Show log file"), 210.0, "reveal"),
        (SvgIcon::Eraser, tr("Clear console"), 240.0, "clear"),
        (SvgIcon::ArrowDown, tr("Scroll to bottom"), 270.0, "bottom"),
    ];
    let box_size = 156.0;
    let origin = fab_center - vec2(box_size, box_size);
    let area_size = vec2(box_size + fab_radius + 8.0, box_size + fab_radius + 8.0);
    // Keep the fan clear of both scrollbar rails.
    let fan_center = fab_center;
    let mut clicked: Option<&str> = None;
    let mut fab_clicked = false;
    let mut hit_rects: Vec<Rect> = Vec::new();

    egui::Area::new(Id::new(("logs_fab_area", inst.id.as_str())))
        .order(egui::Order::Foreground)
        .fixed_pos(origin)
        .show(&ctx, |ui| {
            ui.set_min_size(area_size);
            for (index, (icon, label, angle, id)) in actions.iter().enumerate() {
                let local = ((anim - index as f32 * 0.13) / 0.61).clamp(0.0, 1.0);
                let reveal = local * local * (3.0 - 2.0 * local);
                if reveal <= 0.01 {
                    continue;
                }
                let radians = angle.to_radians();
                let direction = vec2(radians.cos(), radians.sin());
                let center = fan_center + direction * (24.0 + reveal * 52.0);
                let scale = 0.65 + 0.35 * reveal;
                let radius = 17.0 * scale;
                let rect = Rect::from_center_size(center, vec2(radius * 2.0, radius * 2.0));
                let response = ui
                    .interact(
                        rect,
                        Id::new(("logs_fab_action", inst.id.as_str(), *id)),
                        Sense::click(),
                    )
                    .on_hover_text(*label);
                let hovered = response.hovered();
                let fill = if hovered { theme::accent() } else { theme::card() };
                let border = if hovered {
                    theme::accent()
                } else {
                    theme::border()
                };
                let icon_color = if hovered {
                    theme::on_accent()
                } else {
                    theme::text()
                };
                let painter = ui.painter();
                painter.circle_filled(center, radius, fill.gamma_multiply(reveal));
                painter.circle_stroke(
                    center,
                    radius,
                    Stroke::new(1.0, border.gamma_multiply(reveal)),
                );
                paint_svg_in_painter(
                    app,
                    painter,
                    Rect::from_center_size(center, vec2(16.0 * scale, 16.0 * scale)),
                    *icon,
                    icon_color.gamma_multiply(reveal),
                );
                if hovered {
                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if response.clicked() {
                    clicked = Some(*id);
                }
                hit_rects.push(rect);
            }

            let fab_rect =
                Rect::from_center_size(fab_center, vec2(fab_radius * 2.0, fab_radius * 2.0));
            let fab = ui
                .interact(
                    fab_rect,
                    Id::new(("logs_fab", inst.id.as_str())),
                    Sense::click(),
                )
                .on_hover_text(if open { tr("Close") } else { tr("Console actions") });
            let hovered = fab.hovered();
            let painter = ui.painter();
            painter.circle_filled(
                fab_center,
                fab_radius,
                if hovered {
                    theme::accent_hover()
                } else {
                    page_scroll_handle()
                },
            );
            painter.circle_stroke(
                fab_center,
                fab_radius,
                Stroke::new(
                    1.0,
                    if hovered {
                        theme::accent()
                    } else {
                        theme::border()
                    },
                ),
            );
            paint_svg_in_painter(
                app,
                painter,
                Rect::from_center_size(fab_center, vec2(18.0, 18.0)),
                if open { SvgIcon::X } else { SvgIcon::Plus },
                if hovered {
                    theme::on_accent()
                } else {
                    theme::text()
                },
            );
            if hovered {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if fab.clicked() {
                fab_clicked = true;
            }
            hit_rects.push(fab_rect);
        });

    if fab_clicked {
        app.logs_fab_open = !open;
    }

    if let Some(action) = clicked {
        app.logs_fab_open = false;
        match action {
            "copy" => {
                ctx.copy_text(log_text.to_owned());
                app.notify(tr("Log copied to clipboard"));
            }
            "reveal" => {
                let path = app
                    .paths
                    .instance_dir(inst)
                    .join("logs")
                    .join("latest.log");
                if path.exists() {
                    crate::model::reveal_path(&path);
                } else {
                    open_folder(&app.paths.instance_logs(inst));
                }
            }
            "clear" => {
                app.logs_clear =
                    mc::log_len(inst, &app.paths).map(|len| (inst.id.clone(), len));
                app.logs_scroll_bottom = true;
            }
            "bottom" => {
                app.logs_scroll_bottom = true;
            }
            _ => {}
        }
    }

    if app.logs_fab_open {
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            app.logs_fab_open = false;
        } else if ctx.input(|i| i.pointer.any_pressed()) {
            if let Some(pos) = ctx.input(|i| i.pointer.interact_pos()) {
                if !hit_rects.iter().any(|rect| rect.contains(pos)) {
                    app.logs_fab_open = false;
                }
            }
        }
    }
}

fn log_layout(log_text: &str) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = f32::INFINITY;
    for line in log_text.lines() {
        let lower = line.to_ascii_lowercase();
        let color = if lower.contains("error")
            || lower.contains("fatal")
            || lower.contains("exception")
            || lower.contains("caused by")
            || lower.contains("failed")
        {
            theme::red()
        } else if lower.contains("warn") {
            Color32::from_rgb(231, 190, 92)
        } else if lower.contains("info") {
            Color32::from_rgb(139, 195, 244)
        } else if lower.contains("debug") || lower.contains("trace") {
            theme::dim()
        } else {
            theme::muted()
        };
        job.append(
            line,
            0.0,
            egui::TextFormat {
                font_id: theme::mono_font(11.0),
                color,
                ..Default::default()
            },
        );
        job.append(
            "\n",
            0.0,
            egui::TextFormat {
                font_id: theme::mono_font(11.0),
                color,
                ..Default::default()
            },
        );
    }
    job
}

fn share_tab(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 150.0), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, Rounding::same(12.0), theme::card());
    painter.rect_stroke(
        rect,
        Rounding::same(12.0),
        Stroke::new(1.0, theme::border_soft()),
    );
    paint_icon(
        painter,
        Rect::from_center_size(
            pos2(rect.center().x, rect.center().y - 26.0),
            vec2(30.0, 30.0),
        ),
        Icon::Share,
        theme::muted(),
        1.5,
    );
    painter.text(
        pos2(rect.center().x, rect.center().y + 12.0),
        Align2::CENTER_CENTER,
        tr("Sharing is not implemented yet"),
        theme::semi_font(15.0),
        theme::text(),
    );
    painter.text(
        pos2(rect.center().x, rect.center().y + 34.0),
        Align2::CENTER_CENTER,
        tr("This is a 0.1 MVP — content sync comes later"),
        theme::regular_font(12.0),
        theme::muted(),
    );
}

// ---------------------------------------------------------------------------
// Modal windows (Astral-like)
// ---------------------------------------------------------------------------

fn modal_overlay(
    app: &mut App,
    ctx: &egui::Context,
    width: f32,
    height: f32,
    add: impl FnOnce(&mut Ui, &mut App),
) {
    let screen = ctx.screen_rect();

    egui::Area::new(Id::new("modal_dim"))
        .order(egui::Order::Middle)
        .fixed_pos(screen.min)
        .interactable(true)
        .show(ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(screen.size(), Sense::click());
            ui.painter()
                .rect_filled(rect, Rounding::ZERO, Color32::from_black_alpha(180));
        });

    let w = width.min((screen.width() - 48.0).max(420.0));
    let h = height.min((screen.height() - 28.0).max(380.0));

    egui::Area::new(Id::new("modal_window"))
        .order(egui::Order::Foreground)
        .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .show(ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
            ui.painter()
                .rect_filled(rect, Rounding::same(14.0), theme::panel());
            ui.painter().rect_stroke(
                rect,
                Rounding::same(14.0),
                Stroke::new(1.0, theme::border()),
            );
            let inner = rect.shrink(1.0);
            let mut child = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(inner)
                    .layout(Layout::top_down(Align::Min)),
            );
            child.set_clip_rect(rect);
            add(&mut child, app);
        });
}

#[derive(Clone, Copy)]
enum HeaderIcon {
    Vector(Icon),
    Astral(AstralIcon),
}

fn modal_header(app: &mut App, ui: &mut Ui, title: &str, icon: Option<HeaderIcon>) -> bool {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 58.0), Sense::hover());
    let painter = ui.painter().clone();
    painter.hline(
        rect.x_range(),
        rect.bottom() - 0.5,
        Stroke::new(1.0, theme::border_soft()),
    );
    let cy = rect.center().y;
    let mut x = rect.left() + 24.0;
    if let Some(icon) = icon {
        let icon_rect = Rect::from_center_size(pos2(x + 9.0, cy), vec2(18.0, 18.0));
        match icon {
            HeaderIcon::Vector(icon) => {
                paint_icon(&painter, icon_rect, icon, theme::text(), 1.6);
            }
            HeaderIcon::Astral(icon) => {
                paint_astral_icon(app, ui, icon_rect, icon, theme::text());
            }
        }
        x += 30.0;
    }
    painter.text(
        pos2(x, cy),
        Align2::LEFT_CENTER,
        title,
        theme::bold_font(19.0),
        theme::text(),
    );

    let close_rect = Rect::from_center_size(pos2(rect.right() - 32.0, cy), vec2(30.0, 30.0));
    let resp = ui.interact(close_rect, Id::new(("modal_close", title)), Sense::click());
    painter.circle_filled(
        close_rect.center(),
        14.0,
        if resp.hovered() {
            theme::card_hover()
        } else {
            theme::card()
        },
    );
    paint_icon(
        &painter,
        close_rect.shrink(9.0),
        Icon::Close,
        if resp.hovered() {
            theme::text()
        } else {
            theme::muted()
        },
        1.5,
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

fn modal_hpadding(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.add_space(24.0);
        ui.vertical(|ui| {
            ui.set_width((ui.available_width() - 24.0).max(240.0));
            add(ui);
        });
    });
}

fn rounded_border(
    painter: &egui::Painter,
    rect: Rect,
    radius: f32,
    fill: Color32,
    border: Color32,
) {
    painter.rect_filled(rect, Rounding::same(radius), border);
    painter.rect_filled(
        rect.shrink(1.0),
        Rounding::same((radius - 1.0).max(0.0)),
        fill,
    );
}

fn secondary_button(ui: &mut Ui, label: &str) -> Response {
    let width = ui
        .fonts(|f| f.layout_no_wrap(label.to_owned(), theme::semi_font(12.5), theme::text()))
        .size()
        .x
        + 28.0;
    let (rect, _) = ui.allocate_exact_size(vec2(width.max(74.0), 34.0), Sense::hover());
    secondary_button_at(ui, rect, label)
}

fn secondary_button_at(ui: &mut Ui, rect: Rect, label: &str) -> Response {
    let resp = ui.interact(
        rect,
        Id::new(("secondary", label, rect.min.x as i32, rect.min.y as i32)),
        Sense::click(),
    );
    let fill = if resp.hovered() {
        theme::card_hover()
    } else {
        theme::card()
    };
    rounded_border(ui.painter(), rect, 8.0, fill, theme::border());
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        theme::semi_font(12.5),
        theme::text(),
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

fn secondary_icon_button(ui: &mut Ui, label: &str, icon: Icon) -> Response {
    let width = ui
        .fonts(|f| f.layout_no_wrap(label.to_owned(), theme::semi_font(12.0), theme::text()))
        .size()
        .x
        + 54.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(width.max(120.0), 34.0), Sense::click());
    let fill = if resp.hovered() {
        theme::card_hover()
    } else {
        theme::card()
    };
    rounded_border(ui.painter(), rect, 8.0, fill, theme::border());
    paint_icon(
        ui.painter(),
        Rect::from_center_size(pos2(rect.left() + 18.0, rect.center().y), vec2(15.0, 15.0)),
        icon,
        theme::text(),
        1.5,
    );
    ui.painter().text(
        pos2(rect.left() + 32.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        theme::semi_font(12.0),
        theme::text(),
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

fn chip(ui: &mut Ui, label: &str, selected: bool) -> Response {
    let galley = ui.fonts(|f| {
        f.layout_no_wrap(
            label.to_owned(),
            theme::semi_font(12.5),
            if selected {
                theme::on_accent()
            } else {
                theme::text()
            },
        )
    });
    let width = galley.size().x + if selected { 44.0 } else { 30.0 };
    let (rect, resp) = ui.allocate_exact_size(vec2(width.max(74.0), 34.0), Sense::click());
    let fill = if selected {
        theme::accent()
    } else if resp.hovered() {
        theme::card_hover()
    } else {
        theme::card()
    };
    if selected {
        ui.painter().rect_filled(rect, Rounding::same(8.0), fill);
    } else {
        rounded_border(ui.painter(), rect, 8.0, fill, theme::border());
    }
    let mut x = rect.center().x - galley.size().x / 2.0;
    if selected {
        x += 8.0;
        paint_icon(
            ui.painter(),
            Rect::from_center_size(pos2(rect.left() + 15.0, rect.center().y), vec2(12.0, 12.0)),
            Icon::Check,
            theme::on_accent(),
            1.8,
        );
    }
    ui.painter().galley(
        pos2(x, rect.center().y - galley.size().y / 2.0),
        galley,
        theme::text(),
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

fn create_modal_overlay(app: &mut App, ctx: &egui::Context) {
    let (width, height) = match app.create_step {
        CreateStep::Choose => (560.0, 508.0),
        CreateStep::Custom => (560.0, 640.0),
    };
    modal_overlay(app, ctx, width, height, |ui, app| {
        if modal_header(app, ui, tr("Create instance"), None) {
            app.close_modal();
            return;
        }
        match app.create_step {
            CreateStep::Choose => create_choose(ui, app),
            CreateStep::Custom => create_custom(ui, app),
        }
    });
}

fn create_choose(ui: &mut Ui, app: &mut App) {
    modal_hpadding(ui, |ui| {
        ui.add_space(18.0);
        ui.label(
            RichText::new(tr("Choose instance type"))
                .font(theme::semi_font(15.0))
                .color(theme::text()),
        );
        ui.add_space(12.0);

        if create_type_card(
            ui,
            Icon::Cube,
            tr("Custom setup"),
            tr("Start from scratch by picking a loader and game version."),
        )
        .clicked()
        {
            app.create_step = CreateStep::Custom;
            app.create.error = None;
        }
        ui.add_space(9.0);
        if create_type_card(
            ui,
            Icon::Box,
            tr("Install modpack"),
            tr("Browse Modrinth modpacks and install one as a new instance."),
        )
        .clicked()
        {
            app.open_modpack_catalog();
        }
        ui.add_space(9.0);
        if create_type_card(
            ui,
            Icon::Import,
            tr("Import instance"),
            tr("Import a Prism/MultiMC instance folder."),
        )
        .clicked()
        {
            app.import_prism_instance();
        }

        ui.add_space(16.0);
        ui.label(
            RichText::new(tr(
                "An instance is a Minecraft setup with a specific loader, version, and mods.",
            ))
            .font(theme::regular_font(11.5))
            .color(theme::muted()),
        );
        ui.add_space(8.0);
    });
}

fn create_type_card(ui: &mut Ui, icon: Icon, title: &str, description: &str) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 92.0), Sense::click());
    let painter = ui.painter();
    painter.rect_filled(
        rect,
        Rounding::same(10.0),
        if resp.hovered() {
            theme::card_hover()
        } else {
            theme::card()
        },
    );
    painter.rect_stroke(
        rect,
        Rounding::same(10.0),
        Stroke::new(1.0, theme::border_soft()),
    );

    let icon_rect = Rect::from_min_size(rect.min + vec2(18.0, 23.0), vec2(46.0, 46.0));
    painter.rect_filled(
        icon_rect,
        Rounding::same(10.0),
        Color32::from_rgb(35, 35, 42),
    );
    paint_icon(painter, icon_rect.shrink(12.0), icon, theme::text(), 1.5);
    painter.text(
        pos2(icon_rect.right() + 16.0, rect.top() + 30.0),
        Align2::LEFT_CENTER,
        title,
        theme::semi_font(14.0),
        theme::text(),
    );
    let desc = painter.layout(
        description.to_owned(),
        theme::regular_font(11.5),
        theme::muted(),
        rect.width() - 100.0,
    );
    painter.galley(
        pos2(icon_rect.right() + 16.0, rect.top() + 48.0),
        desc,
        theme::muted(),
    );

    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

fn create_custom(ui: &mut Ui, app: &mut App) {
    let footer_h = 70.0;
    let content_h = (ui.available_height() - footer_h).max(200.0);

    ui.allocate_ui_with_layout(
        vec2(ui.available_width(), content_h),
        Layout::top_down(Align::Min),
        |ui| {
            ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.add_space(14.0);
                    modal_hpadding(ui, |ui| {
                        create_icon_block(ui, app);
                        ui.add_space(12.0);

                        field_label(ui, tr("Name"));
                        ui.add_sized(
                            [ui.available_width(), 36.0],
                            egui::TextEdit::singleline(&mut app.create.name)
                                .hint_text(tr("My Minecraft instance"))
                                .vertical_align(Align::Center)
                                .margin(Margin::symmetric(10.0, 8.0)),
                        );
                        ui.add_space(10.0);

                        field_label(ui, tr("Loader"));
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing.x = 7.0;
                            for loader in Loader::all() {
                                let selected = app.create.loader == loader;
                                if chip(ui, loader.name(), selected).clicked() {
                                    app.set_loader(loader);
                                }
                            }
                        });
                        ui.add_space(10.0);

                        field_label(ui, tr("Game version"));
                        let versions = {
                            let mut list = app.mc_versions.clone();
                            if !list.iter().any(|v| v == &app.create.mc) {
                                list.insert(0, app.create.mc.clone());
                            }
                            list
                        };
                        egui::ComboBox::from_id_salt("create_mc_version")
                            .selected_text(app.create.mc.clone())
                            .width(ui.available_width())
                            .show_ui(ui, |ui| {
                                egui::ScrollArea::vertical()
                                    .max_height(360.0)
                                    .show(ui, |ui| {
                                        for version in versions {
                                            let label = version.clone();
                                            if ui
                                                .selectable_value(
                                                    &mut app.create.mc,
                                                    version,
                                                    label,
                                                )
                                                .clicked()
                                            {
                                                app.on_mc_changed();
                                            }
                                        }
                                    });
                            });
                        ui.add_space(10.0);

                        if app.create.loader != Loader::Vanilla {
                            field_label(ui, tr("Loader version"));
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 7.0;
                                if app.create.loader == Loader::Fabric
                                    && chip(
                                        ui,
                                        tr("Stable"),
                                        app.create.version_mode == VersionMode::Stable,
                                    )
                                    .clicked()
                                {
                                    app.create.version_mode = VersionMode::Stable;
                                    app.create.loader_version.clear();
                                    app.create.error = None;
                                }
                                if chip(
                                    ui,
                                    tr("Latest"),
                                    app.create.version_mode == VersionMode::Latest,
                                )
                                .clicked()
                                {
                                    app.create.version_mode = VersionMode::Latest;
                                    app.create.loader_version.clear();
                                    app.create.error = None;
                                }
                                if chip(
                                    ui,
                                    tr("Other"),
                                    app.create.version_mode == VersionMode::Other,
                                )
                                .clicked()
                                {
                                    app.create.version_mode = VersionMode::Other;
                                    app.fetch_loader_versions();
                                }
                            });
                            if app.create.version_mode == VersionMode::Other {
                                ui.add_space(7.0);
                                let versions = app.loader_versions.clone();
                                if versions.is_empty() {
                                    ui.add_sized(
                                        [ui.available_width(), 34.0],
                                        egui::TextEdit::singleline(&mut app.create.loader_version)
                                            .hint_text(tr("Loader version"))
                                            .vertical_align(Align::Center)
                                            .margin(Margin::symmetric(10.0, 8.0)),
                                    );
                                } else {
                                    let selected = if app.create.loader_version.is_empty() {
                                        tr("Select version").to_owned()
                                    } else {
                                        app.create.loader_version.clone()
                                    };
                                    egui::ComboBox::from_id_salt("create_loader_version")
                                        .selected_text(selected)
                                        .width(ui.available_width())
                                        .show_ui(ui, |ui| {
                                            egui::ScrollArea::vertical().max_height(260.0).show(
                                                ui,
                                                |ui| {
                                                    for version in versions {
                                                        if ui
                                                            .selectable_value(
                                                                &mut app.create.loader_version,
                                                                version.clone(),
                                                                version,
                                                            )
                                                            .clicked()
                                                        {
                                                            app.create.error = None;
                                                        }
                                                    }
                                                },
                                            );
                                        });
                                }
                            }
                        }

                        if let Some(error) = &app.create.error {
                            ui.add_space(10.0);
                            ui.label(
                                RichText::new(error)
                                    .font(theme::regular_font(11.5))
                                    .color(theme::red()),
                            );
                        }
                        ui.add_space(14.0);
                    });
                });
        },
    );

    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), footer_h), Sense::hover());
    let painter = ui.painter().clone();
    painter.hline(
        rect.x_range(),
        rect.top() + 0.5,
        Stroke::new(1.0, theme::border_soft()),
    );

    let create_rect = Rect::from_center_size(
        pos2(rect.right() - 24.0 - 86.0, rect.center().y),
        vec2(172.0, 38.0),
    );
    let back_rect = Rect::from_center_size(
        pos2(create_rect.left() - 10.0 - 50.0, rect.center().y),
        vec2(100.0, 38.0),
    );

    let create = accent_button_at(
        ui,
        create_rect,
        tr("+  Create instance"),
        true,
        theme::accent(),
        theme::on_accent(),
        Some(("create_footer", &app.create.name)),
    );
    if create.clicked() {
        app.create_instance();
    }
    let back = secondary_button_at(ui, back_rect, tr("‹  Back"));
    if back.clicked() {
        app.create_step = CreateStep::Choose;
        app.create.error = None;
        app.create.icon_picker = false;
    }
}

fn create_icon_block(ui: &mut Ui, app: &mut App) {
    ui.horizontal(|ui| {
        let (icon_rect, _) = ui.allocate_exact_size(vec2(76.0, 76.0), Sense::hover());
        let painter = ui.painter().clone();
        painter.rect_filled(
            icon_rect,
            Rounding::same(12.0),
            Color32::from_rgb(24, 24, 30),
        );
        painter.rect_stroke(
            icon_rect,
            Rounding::same(12.0),
            Stroke::new(1.0, theme::border()),
        );
        let mut painted = false;
        if let Some(path) = app.create.icon_path.clone() {
            if let Some(texture) = app.texture_for(ui.ctx(), &path) {
                painter.image(
                    texture,
                    icon_rect.shrink(6.0),
                    Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                    Color32::WHITE,
                );
                painted = true;
            }
        }
        if !painted {
            match app.create.icon_seed {
                Some(seed) => paint_thumb(&painter, icon_rect.shrink(6.0), seed),
                None => paint_icon(
                    &painter,
                    icon_rect.shrink(21.0),
                    Icon::Cube,
                    theme::text(),
                    1.4,
                ),
            }
        }

        ui.add_space(12.0);
        ui.vertical(|ui| {
            if secondary_icon_button(ui, tr("Select icon"), Icon::Upload).clicked() {
                app.pick_icon(true);
            }
            ui.add_space(4.0);
            if secondary_icon_button(ui, tr("Remove icon"), Icon::Close).clicked() {
                app.create.icon_seed = None;
                app.create.icon_path = None;
                app.create.icon_picker = false;
            }
        });
    });
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        for index in 0..8u64 {
            let (rect, resp) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::click());
            paint_thumb(ui.painter(), rect, index);
            if app.create.icon_seed == Some(index) && app.create.icon_path.is_none() {
                ui.painter().rect_stroke(
                    rect.expand(2.0),
                    Rounding::same(10.0),
                    Stroke::new(1.8, theme::accent()),
                );
            }
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if resp.clicked() {
                app.create.icon_seed = Some(index);
                app.create.icon_path = None;
                app.create.icon_picker = false;
            }
        }
    });
}

// ---------------------------------------------------------------------------
// Settings modal
// ---------------------------------------------------------------------------

fn account_modal_overlay(app: &mut App, ctx: &egui::Context) {
    modal_overlay(app, ctx, 430.0, 300.0, |ui, app| {
        if modal_header(
            app,
            ui,
            tr("Add account"),
            Some(HeaderIcon::Vector(Icon::Cup)),
        ) {
            app.account_modal = false;
            return;
        }
        ui.add_space(18.0);
        modal_hpadding(ui, |ui| {
            ui.horizontal(|ui| {
                let (avatar, _) = ui.allocate_exact_size(vec2(52.0, 52.0), Sense::hover());
                paint_avatar(ui.painter(), avatar, app.account_buf.trim());
                ui.add_space(12.0);
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(tr("Offline account"))
                            .font(theme::semi_font(14.0))
                            .color(theme::text()),
                    );
                    ui.label(
                        RichText::new(tr("No password needed. The nickname is used in-game."))
                            .font(theme::regular_font(11.0))
                            .color(theme::muted()),
                    );
                });
            });
            ui.add_space(16.0);
            field_label(ui, tr("Nickname"));
            ui.add_sized(
                [ui.available_width(), 36.0],
                egui::TextEdit::singleline(&mut app.account_buf)
                    .hint_text(tr("3-16 chars: a-z, 0-9, _"))
                    .vertical_align(Align::Center)
                    .margin(Margin::symmetric(10.0, 8.0)),
            );
            ui.add_space(14.0);
            let valid = is_valid_username(app.account_buf.trim());
            ui.horizontal(|ui| {
                if accent_button(ui, tr("Add account"), valid).clicked() {
                    app.save_account();
                }
                if secondary_button(ui, tr("Cancel")).clicked() {
                    app.account_modal = false;
                }
                if !valid {
                    ui.label(
                        RichText::new(tr("3-16 chars: a-z, 0-9, _"))
                            .font(theme::regular_font(10.5))
                            .color(theme::dim()),
                    );
                }
            });
        });
    });
}

fn content_version_modal(app: &mut App, ctx: &egui::Context) {
    let screen = ctx.screen_rect();
    let modal_width = ((screen.width() * 0.95 - 160.0).min(928.0)).max(820.0);
    modal_overlay(app, ctx, modal_width, 660.0, |ui, app| {
        let Some(picker) = app.content_version_picker.clone() else {
            return;
        };
        let full = ui.max_rect();
        let header_height = 90.0;
        let footer_height = 72.0;
        let header_rect = Rect::from_min_size(full.min, vec2(full.width(), header_height));
        let footer_rect =
            Rect::from_min_max(pos2(full.left(), full.bottom() - footer_height), full.max);
        let body_rect = Rect::from_min_max(
            pos2(full.left(), header_rect.bottom()),
            pos2(full.right(), footer_rect.top()),
        );
        let left_width = 300.0;
        let left_rect = Rect::from_min_size(body_rect.min, vec2(left_width, body_rect.height()));
        let right_rect = Rect::from_min_max(
            pos2(left_rect.right() + 1.0, body_rect.top()),
            body_rect.max,
        );

        ui.painter()
            .rect_filled(right_rect, Rounding::ZERO, Color32::BLACK);
        ui.painter()
            .rect_filled(left_rect, Rounding::ZERO, ASTRAL_BG);
        ui.painter().hline(
            header_rect.x_range(),
            header_rect.bottom() - 0.5,
            Stroke::new(1.0, ASTRAL_SURFACE_5),
        );
        ui.painter().vline(
            left_rect.right() - 0.5,
            body_rect.y_range(),
            Stroke::new(1.0, ASTRAL_SURFACE_4),
        );
        ui.painter().hline(
            footer_rect.x_range(),
            footer_rect.top() + 0.5,
            Stroke::new(1.0, ASTRAL_SURFACE_4),
        );

        let icon_rect = Rect::from_min_size(
            pos2(header_rect.left() + 24.0, header_rect.center().y - 24.0),
            vec2(48.0, 48.0),
        );
        let texture = picker
            .icon_url
            .as_deref()
            .and_then(|url| app.icon_texture_for(ui.ctx(), url));
        if let Some(texture) = texture {
            egui::Image::new(egui::load::SizedTexture::new(texture, icon_rect.size()))
                .rounding(Rounding::same(8.0))
                .paint_at(ui, icon_rect);
        } else {
            ui.painter()
                .rect_filled(icon_rect, Rounding::same(8.0), content_color(&picker.title));
            ui.painter().text(
                icon_rect.center(),
                Align2::CENTER_CENTER,
                picker
                    .title
                    .chars()
                    .next()
                    .unwrap_or('?')
                    .to_uppercase()
                    .to_string(),
                theme::bold_font(20.0),
                ASTRAL_WHITE,
            );
        }
        ui.painter().rect_stroke(
            icon_rect,
            Rounding::same(8.0),
            Stroke::new(1.0, ASTRAL_SURFACE_5),
        );
        ui.painter().text(
            pos2(icon_rect.right() + 12.0, header_rect.center().y),
            Align2::LEFT_CENTER,
            tr("Switch version"),
            theme::bold_font(18.0),
            ASTRAL_WHITE,
        );

        let close_rect = Rect::from_center_size(
            pos2(header_rect.right() - 40.0, header_rect.center().y),
            vec2(32.0, 32.0),
        );
        let close = ui.interact(close_rect, Id::new("content_version_close"), Sense::click());
        ui.painter().circle_filled(
            close_rect.center(),
            16.0,
            if close.hovered() {
                ASTRAL_SURFACE_5
            } else {
                ASTRAL_SURFACE_4
            },
        );
        paint_icon(
            ui.painter(),
            close_rect.shrink(9.0),
            Icon::Close,
            ASTRAL_PRIMARY,
            1.5,
        );
        if close.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if close.clicked() {
            app.content_version_picker = None;
            return;
        }

        let mut search = picker.version_search.clone();
        let mut show_incompatible = picker.show_incompatible;
        let mut selected_id = picker.selected_version_id.clone();

        // Left column. This mirrors the Astral/Modrinth content updater:
        // surface-3 background, 40px search field, 40px rows, 28px channel
        // indicator, and the fade + "Show incompatible" control at the bottom.
        {
            let mut lui = ui.new_child(
                egui::UiBuilder::new()
                    .id_salt("version_left")
                    .max_rect(left_rect)
                    .layout(Layout::top_down(Align::Min)),
            );
            lui.set_clip_rect(left_rect);

            let search_rect = Rect::from_min_size(
                pos2(left_rect.left() + 16.0, left_rect.top() + 16.0),
                vec2(left_rect.width() - 32.0, 40.0),
            );
            lui.painter()
                .rect_filled(search_rect, Rounding::same(20.0), ASTRAL_SURFACE_4);
            let placeholder_color = blend_color(ASTRAL_SECONDARY, 0.6, ASTRAL_SURFACE_4);
            paint_icon(
                lui.painter(),
                Rect::from_center_size(
                    pos2(search_rect.left() + 16.0, search_rect.center().y),
                    vec2(20.0, 20.0),
                ),
                Icon::Search,
                placeholder_color,
                1.4,
            );
            if search.is_empty() {
                lui.painter().text(
                    pos2(search_rect.left() + 40.0, search_rect.center().y),
                    Align2::LEFT_CENTER,
                    tr("Search version…"),
                    theme::regular_font(16.0),
                    placeholder_color,
                );
            }
            let text_rect = Rect::from_min_max(
                pos2(search_rect.left() + 40.0, search_rect.top() + 8.0),
                pos2(search_rect.right() - 14.0, search_rect.bottom() - 8.0),
            );
            lui.put(
                text_rect,
                egui::TextEdit::singleline(&mut search)
                    .id_source("content_version_search")
                    .frame(false)
                    .margin(Margin::ZERO)
                    .vertical_align(Align::Center)
                    .text_color(ASTRAL_PRIMARY)
                    .font(theme::regular_font(16.0))
                    .desired_width(text_rect.width()),
            );

            let list_rect = Rect::from_min_max(
                pos2(left_rect.left() + 16.0, search_rect.bottom() + 8.0),
                pos2(left_rect.right() - 16.0, left_rect.bottom()),
            );
            let mut list_ui = lui.new_child(
                egui::UiBuilder::new()
                    .id_salt("version_list")
                    .max_rect(list_rect)
                    .layout(Layout::top_down(Align::Min)),
            );
            list_ui.set_clip_rect(list_rect);
            ScrollArea::vertical()
                .id_salt("content_version_list")
                .max_height(list_rect.height())
                .auto_shrink([false, false])
                .show(&mut list_ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 6.0;
                    let query = search.trim().to_lowercase();
                    for version in &picker.versions {
                        if !show_incompatible && !picker.compatible(version) {
                            continue;
                        }
                        if !query.is_empty()
                            && !version.version_number.to_lowercase().contains(&query)
                            && !version.name.to_lowercase().contains(&query)
                        {
                            continue;
                        }
                        let current = version.id == picker.current_version_id;
                        let selected = version.id == selected_id;
                        let (rect, response) = ui
                            .allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::click());
                        let hovered = response.hovered();
                        if selected {
                            ui.painter().rect_filled(
                                rect,
                                Rounding::same(12.0),
                                blend_color(ASTRAL_GREEN, 0.25, ASTRAL_BG),
                            );
                        } else if hovered {
                            ui.painter()
                                .rect_filled(rect, Rounding::same(12.0), ASTRAL_SURFACE_4);
                        }
                        let badge = version_badge_colors(version);
                        let circle = Rect::from_center_size(
                            pos2(rect.left() + 30.0, rect.center().y),
                            vec2(28.0, 28.0),
                        );
                        ui.painter().circle_filled(
                            circle.center(),
                            14.0,
                            Color32::from_rgba_unmultiplied(
                                badge.1.r(),
                                badge.1.g(),
                                badge.1.b(),
                                51,
                            ),
                        );
                        ui.painter().text(
                            circle.center(),
                            Align2::CENTER_CENTER,
                            badge.0,
                            theme::bold_font(12.0),
                            badge.1,
                        );
                        let text_left = rect.left() + 52.0;
                        let text_right = if current {
                            rect.right() - 96.0
                        } else {
                            rect.right() - 12.0
                        };
                        ui.painter()
                            .with_clip_rect(Rect::from_min_max(
                                pos2(text_left, rect.top()),
                                pos2(text_right, rect.bottom()),
                            ))
                            .text(
                                pos2(text_left, rect.center().y),
                                Align2::LEFT_CENTER,
                                &version.version_number,
                                theme::semi_font(16.0),
                                if picker.compatible(version) {
                                    ASTRAL_WHITE
                                } else {
                                    ASTRAL_SECONDARY
                                },
                            );
                        if current {
                            let pill_text = tr("Current");
                            let pill_width = ui.fonts(|fonts| {
                                fonts
                                    .layout_no_wrap(
                                        pill_text.to_owned(),
                                        theme::regular_font(14.0),
                                        ASTRAL_PRIMARY,
                                    )
                                    .size()
                                    .x
                            }) + 20.0;
                            let pill = Rect::from_min_size(
                                pos2(rect.right() - pill_width - 12.0, rect.center().y - 12.0),
                                vec2(pill_width, 24.0),
                            );
                            ui.painter()
                                .rect_filled(pill, Rounding::same(12.0), ASTRAL_SURFACE_4);
                            ui.painter().rect_stroke(
                                pill,
                                Rounding::same(12.0),
                                Stroke::new(1.0, ASTRAL_SURFACE_5),
                            );
                            ui.painter().text(
                                pill.center(),
                                Align2::CENTER_CENTER,
                                pill_text,
                                theme::regular_font(14.0),
                                ASTRAL_PRIMARY,
                            );
                        }
                        if hovered {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if response.clicked() {
                            selected_id = version.id.clone();
                        }
                    }
                    ui.add_space(64.0);
                });

            // Fade the list into the bottom control, like the web UI's
            // gradient overlay.
            let fade_rect = Rect::from_min_max(
                pos2(left_rect.left(), left_rect.bottom() - 96.0),
                left_rect.max,
            );
            paint_fade_to(lui.painter(), fade_rect, ASTRAL_BG, 0.7);

            let toggle_text = if show_incompatible {
                tr("Hide incompatible")
            } else {
                tr("Show incompatible")
            };
            let toggle_width = 24.0
                + 8.0
                + lui.fonts(|fonts| {
                    fonts
                        .layout_no_wrap(
                            toggle_text.to_owned(),
                            theme::regular_font(16.0),
                            ASTRAL_SECONDARY,
                        )
                        .size()
                        .x
                });
            let toggle_rect = Rect::from_min_size(
                pos2(
                    left_rect.center().x - toggle_width / 2.0,
                    left_rect.bottom() - 44.0,
                ),
                vec2(toggle_width, 32.0),
            );
            let toggle = lui.interact(
                toggle_rect,
                Id::new("content_version_incompatible"),
                Sense::click(),
            );
            paint_eye_icon(
                lui.painter(),
                Rect::from_center_size(
                    pos2(toggle_rect.left() + 12.0, toggle_rect.center().y),
                    vec2(24.0, 24.0),
                ),
                if show_incompatible {
                    theme::accent()
                } else {
                    ASTRAL_PRIMARY
                },
            );
            if show_incompatible {
                lui.painter().line_segment(
                    [
                        pos2(toggle_rect.left() + 1.0, toggle_rect.center().y + 10.0),
                        pos2(toggle_rect.left() + 23.0, toggle_rect.center().y - 10.0),
                    ],
                    Stroke::new(1.4, ASTRAL_PRIMARY),
                );
            }
            lui.painter().text(
                pos2(toggle_rect.left() + 32.0, toggle_rect.center().y),
                Align2::LEFT_CENTER,
                toggle_text,
                theme::regular_font(16.0),
                ASTRAL_PRIMARY,
            );
            if toggle.hovered() {
                lui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if toggle.clicked() {
                show_incompatible = !show_incompatible;
            }
        }

        // Right column. The 90px header matches the web UI: title/date row,
        // changelog/meta row, then a single divider above the body.
        let detail = picker
            .versions
            .iter()
            .find(|version| version.id == selected_id)
            .or_else(|| {
                picker
                    .versions
                    .iter()
                    .find(|version| picker.compatible(version))
            })
            .or_else(|| picker.versions.first());
        {
            let mut rui = ui.new_child(
                egui::UiBuilder::new()
                    .id_salt("version_right")
                    .max_rect(right_rect)
                    .layout(Layout::top_down(Align::Min)),
            );
            rui.set_clip_rect(right_rect);

            if picker.loading {
                rui.add_space(28.0);
                rui.horizontal(|ui| {
                    ui.add_space(16.0);
                    ui.add(egui::Spinner::new().size(20.0));
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(tr("Loading…"))
                            .font(theme::regular_font(16.0))
                            .color(ASTRAL_SECONDARY),
                    );
                });
            } else if let Some(error) = &picker.error {
                rui.add_space(20.0);
                rui.horizontal(|ui| {
                    ui.add_space(16.0);
                    ui.label(
                        RichText::new(error)
                            .font(theme::regular_font(16.0))
                            .color(ASTRAL_RED),
                    );
                });
            } else if let Some(version) = detail {
                let title_center = right_rect.top() + 30.0;
                let title_left = right_rect.left() + 16.0;
                let title_galley = rui.fonts(|fonts| {
                    fonts.layout_no_wrap(
                        version.version_number.clone(),
                        theme::semi_font(20.0),
                        ASTRAL_WHITE,
                    )
                });
                let title_width = title_galley.size().x;
                rui.painter().galley(
                    pos2(title_left, title_center - title_galley.size().y / 2.0),
                    title_galley,
                    ASTRAL_WHITE,
                );
                let badge = version_badge_colors(version);
                let label = match version.version_type.as_str() {
                    "beta" => tr("Beta"),
                    "alpha" => tr("Alpha"),
                    _ => tr("Release"),
                };
                version_badge_chip_at(
                    &rui,
                    title_left + title_width + 8.0,
                    title_center,
                    label,
                    badge.1,
                    version_badge_chip_fill(version),
                );
                rui.painter().text(
                    pos2(right_rect.right() - 16.0, title_center),
                    Align2::RIGHT_CENTER,
                    format_version_date(&version.date_published),
                    theme::regular_font(16.0),
                    ASTRAL_PRIMARY,
                );

                let label_center = right_rect.top() + 62.0;
                paint_icon(
                    rui.painter(),
                    Rect::from_center_size(
                        pos2(right_rect.left() + 28.0, label_center),
                        vec2(24.0, 24.0),
                    ),
                    Icon::File,
                    ASTRAL_PRIMARY,
                    1.4,
                );
                let label_left = right_rect.left() + 48.0;
                rui.painter().text(
                    pos2(label_left, label_center),
                    Align2::LEFT_CENTER,
                    tr("Changelog"),
                    theme::regular_font(16.0),
                    ASTRAL_PRIMARY,
                );
                let label_width = rui.fonts(|fonts| {
                    fonts
                        .layout_no_wrap(
                            tr("Changelog").to_owned(),
                            theme::regular_font(16.0),
                            ASTRAL_PRIMARY,
                        )
                        .size()
                        .x
                });
                let dot_x = label_left + label_width + 10.0;
                rui.painter()
                    .circle_filled(pos2(dot_x, label_center), 3.0, ASTRAL_SURFACE_5);
                if let Some(loader) = version_loader_label(version) {
                    rui.painter().text(
                        pos2(dot_x + 10.0, label_center),
                        Align2::LEFT_CENTER,
                        loader,
                        theme::regular_font(16.0),
                        ASTRAL_PRIMARY,
                    );
                }

                let divider_y = right_rect.top() + 90.0;
                rui.painter().hline(
                    (right_rect.left())..=(right_rect.right()),
                    divider_y,
                    Stroke::new(1.0, ASTRAL_SURFACE_4),
                );

                let changelog_rect = Rect::from_min_max(
                    pos2(right_rect.left() + 16.0, right_rect.top() + 107.0),
                    pos2(right_rect.right() - 12.0, right_rect.bottom()),
                );
                let mut changelog_ui = rui.new_child(
                    egui::UiBuilder::new()
                        .id_salt("version_changelog")
                        .max_rect(changelog_rect)
                        .layout(Layout::top_down(Align::Min)),
                );
                changelog_ui.set_clip_rect(changelog_rect);
                ScrollArea::vertical()
                    .id_salt("content_version_changelog")
                    .max_height(changelog_rect.height())
                    .auto_shrink([false, false])
                    .show(&mut changelog_ui, |ui| {
                        ui.set_width((changelog_rect.width() - 10.0).max(180.0));
                        let text = version
                            .changelog
                            .as_deref()
                            .unwrap_or("")
                            .chars()
                            .take(30_000)
                            .collect::<String>();
                        if text.trim().is_empty() {
                            ui.label(
                                RichText::new(tr("No changelog provided."))
                                    .font(theme::regular_font(16.0))
                                    .color(ASTRAL_SECONDARY),
                            );
                        } else {
                            let text = text
                                .lines()
                                .map(|line| {
                                    if let Some(rest) = line.strip_prefix("- ") {
                                        format!("• {rest}")
                                    } else {
                                        line.to_owned()
                                    }
                                })
                                .collect::<Vec<_>>()
                                .join("\n");
                            let mut job = egui::text::LayoutJob::default();
                            job.wrap.max_width = ui.available_width();
                            job.append(
                                &text,
                                0.0,
                                egui::TextFormat {
                                    font_id: theme::regular_font(16.0),
                                    color: ASTRAL_PRIMARY,
                                    line_height: Some(28.0),
                                    ..Default::default()
                                },
                            );
                            ui.add(egui::Label::new(job).wrap());
                        }
                        ui.add_space(56.0);
                    });

                let fade_rect = Rect::from_min_max(
                    pos2(right_rect.left(), right_rect.bottom() - 56.0),
                    pos2(right_rect.right() - 12.0, right_rect.bottom()),
                );
                paint_fade_to(rui.painter(), fade_rect, Color32::BLACK, 1.0);
            } else {
                rui.add_space(24.0);
                rui.horizontal(|ui| {
                    ui.add_space(16.0);
                    ui.label(
                        RichText::new(tr("No compatible versions found."))
                            .font(theme::regular_font(16.0))
                            .color(ASTRAL_SECONDARY),
                    );
                });
            }
        }

        // Footer across the whole modal.
        let footer_version = picker
            .versions
            .iter()
            .find(|version| version.id == selected_id)
            .or_else(|| {
                picker
                    .versions
                    .iter()
                    .find(|version| picker.compatible(version))
            })
            .or_else(|| picker.versions.first())
            .cloned();
        {
            let warn_width = (full.width() * 0.55).clamp(360.0, 495.0);
            let warn_rect = Rect::from_min_size(
                pos2(footer_rect.left() + 16.0, footer_rect.top() + 12.0),
                vec2(warn_width, 48.0),
            );
            let mut wui = ui.new_child(
                egui::UiBuilder::new()
                    .id_salt("version_footer_warning")
                    .max_rect(warn_rect)
                    .layout(Layout::left_to_right(Align::Center)),
            );
            wui.set_clip_rect(footer_rect);
            let (warn_icon, _) = wui.allocate_exact_size(vec2(24.0, 24.0), Sense::hover());
            paint_warn_icon(wui.painter(), warn_icon);
            wui.add_space(8.0);
            wui.add_sized(
                [(warn_width - 32.0).max(200.0), 44.0],
                egui::Label::new(
                    RichText::new(tr(
                        "Updating can break your instance. Review version changelogs and back up first.",
                    ))
                    .font(theme::regular_font(16.0))
                    .color(ASTRAL_ORANGE),
                )
                .wrap(),
            );

            let buttons_rect = Rect::from_min_max(
                pos2(footer_rect.right() - 340.0, footer_rect.top()),
                footer_rect.max,
            );
            let mut fui = ui.new_child(
                egui::UiBuilder::new()
                    .id_salt("version_footer_buttons")
                    .max_rect(buttons_rect)
                    .layout(Layout::right_to_left(Align::Center)),
            );
            fui.set_clip_rect(footer_rect);
            fui.add_space(16.0);
            if let Some(version) = footer_version.as_ref() {
                let label = format!("{} {}", tr("Switch to"), version.version_number);
                if footer_action_button(&mut fui, &label, Some(Icon::Download), true).clicked() {
                    if let Some(version) = footer_version.clone() {
                        app.install_content_version(version);
                    }
                }
            }
            fui.add_space(8.0);
            if footer_action_button(&mut fui, tr("Cancel"), Some(Icon::Close), false).clicked() {
                app.content_version_picker = None;
            }
        }

        if let Some(current) = app.content_version_picker.as_mut() {
            current.version_search = search;
            current.show_incompatible = show_incompatible;
            current.selected_version_id = selected_id;
        }
    });
}

fn content_delete_item(app: &mut App, ui: &mut Ui, entry: &modrinth::ContentEntry, icon_size: f32) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(icon_size, icon_size), Sense::hover());
        let painter = ui.painter().clone();
        painter.rect_filled(rect, Rounding::same(8.0), content_color(&entry.title));
        if let Some(texture) = content_icon_texture(app, ui.ctx(), entry) {
            egui::Image::new(egui::load::SizedTexture::new(texture, rect.size()))
                .rounding(Rounding::same(8.0))
                .paint_at(ui, rect);
        } else {
            painter.text(
                rect.center(),
                Align2::CENTER_CENTER,
                entry
                    .title
                    .chars()
                    .next()
                    .unwrap_or('?')
                    .to_uppercase()
                    .to_string(),
                theme::bold_font(icon_size * 0.42),
                theme::text(),
            );
        }
        painter.rect_stroke(rect, Rounding::same(8.0), Stroke::new(1.0, ASTRAL_CONTROL));
        ui.add_space(12.0);
        ui.vertical(|ui| {
            ui.label(
                RichText::new(&entry.title)
                    .font(theme::semi_font(14.0))
                    .color(theme::text()),
            );
            if !entry.author.trim().is_empty() {
                ui.label(
                    RichText::new(format!("{} {}", tr("by"), entry.author))
                        .font(theme::regular_font(11.0))
                        .color(theme::muted()),
                );
            }
        });
    });
}

fn content_delete_overlay(app: &mut App, ctx: &egui::Context) {
    let Some(request) = app.content_delete.clone() else {
        return;
    };
    let single = request.entries.len() == 1;
    let mut confirm = false;
    let mut cancel = false;
    let height = if single { 300.0 } else { 380.0 };
    modal_overlay(app, ctx, 480.0, height, |ui, app| {
        if modal_header(
            app,
            ui,
            tr("Delete content"),
            Some(HeaderIcon::Vector(Icon::Trash)),
        ) {
            cancel = true;
            return;
        }
        ui.add_space(14.0);
        modal_hpadding(ui, |ui| {
            if single {
                ui.label(
                    RichText::new(tr("Are you sure?"))
                        .font(theme::semi_font(15.0))
                        .color(theme::text()),
                );
                ui.add_space(10.0);
                content_delete_item(app, ui, &request.entries[0], 48.0);
            } else {
                ui.label(
                    RichText::new(tr("Are you sure?"))
                        .font(theme::semi_font(15.0))
                        .color(theme::text()),
                );
                ui.add_space(6.0);
                ui.label(
                    RichText::new(format!("{}: {}", tr("Selected"), request.entries.len()))
                        .font(theme::regular_font(12.0))
                        .color(theme::muted()),
                );
                ui.add_space(10.0);
                for entry in request.entries.iter().take(3) {
                    content_delete_item(app, ui, entry, 32.0);
                    ui.add_space(6.0);
                }
                if request.entries.len() > 3 {
                    ui.label(
                        RichText::new(format!("{} {}", tr("and more"), request.entries.len() - 3))
                            .font(theme::regular_font(11.0))
                            .color(theme::muted()),
                    );
                }
            }
            ui.add_space(12.0);
            ui.label(
                RichText::new(tr("This action cannot be undone."))
                    .font(theme::regular_font(11.5))
                    .color(theme::dim()),
            );
            ui.add_space(18.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(112.0, 34.0), Sense::hover());
                if accent_button_at(
                    ui,
                    rect,
                    tr("Delete"),
                    true,
                    theme::red(),
                    Color32::WHITE,
                    Some(("confirm_content_delete", "")),
                )
                .clicked()
                {
                    confirm = true;
                }
                ui.add_space(8.0);
                if secondary_button(ui, tr("Cancel")).clicked() {
                    cancel = true;
                }
            });
        });
    });
    if confirm {
        app.confirm_content_delete();
    } else if cancel {
        app.cancel_content_delete();
    }
}

fn paint_fade_to(painter: &egui::Painter, rect: Rect, color: Color32, solid_from: f32) {
    let height = rect.height().max(1.0);
    let steps = height.round().max(1.0) as usize;
    let solid_from = solid_from.clamp(0.05, 1.0);
    for index in 0..steps {
        let t = index as f32 / steps as f32;
        let alpha = (t / solid_from).min(1.0);
        let step = Rect::from_min_size(
            pos2(rect.left(), rect.top() + index as f32),
            vec2(rect.width(), 1.0),
        );
        painter.rect_filled(
            step,
            Rounding::ZERO,
            Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), (alpha * 255.0) as u8),
        );
    }
}

fn version_badge_colors(version: &modrinth::Version) -> (String, Color32) {
    match version.version_type.as_str() {
        "beta" => ("B".to_owned(), ASTRAL_ORANGE),
        "alpha" => ("A".to_owned(), ASTRAL_RED),
        _ => ("R".to_owned(), ASTRAL_GREEN),
    }
}

fn version_badge_chip_fill(version: &modrinth::Version) -> Color32 {
    match version.version_type.as_str() {
        "beta" => blend_color(ASTRAL_ORANGE, 0.25, Color32::BLACK),
        "alpha" => blend_color(ASTRAL_RED, 0.25, Color32::BLACK),
        _ => blend_color(ASTRAL_GREEN, 0.25, Color32::BLACK),
    }
}

fn version_badge_chip_at(
    ui: &Ui,
    left: f32,
    center_y: f32,
    label: &str,
    color: Color32,
    fill: Color32,
) {
    let galley =
        ui.fonts(|fonts| fonts.layout_no_wrap(label.to_owned(), theme::regular_font(14.0), color));
    let rect = Rect::from_min_size(
        pos2(left, center_y - 12.0),
        vec2(galley.size().x + 20.0, 24.0),
    );
    ui.painter().rect_filled(rect, Rounding::same(12.0), fill);
    ui.painter()
        .rect_stroke(rect, Rounding::same(12.0), Stroke::new(1.0, color));
    ui.painter().galley(
        pos2(
            rect.center().x - galley.size().x / 2.0,
            rect.center().y - galley.size().y / 2.0,
        ),
        galley,
        color,
    );
}

fn version_loader_label(version: &modrinth::Version) -> Option<String> {
    if version.loaders.is_empty() {
        return None;
    }
    let loaders = version
        .loaders
        .iter()
        .map(|loader| {
            let lower = loader.to_ascii_lowercase();
            match lower.as_str() {
                "iris" => "Iris".to_owned(),
                "optifine" => "OptiFine".to_owned(),
                "neoforge" => "NeoForge".to_owned(),
                "forge" => "Forge".to_owned(),
                "fabric" => "Fabric".to_owned(),
                "quilt" => "Quilt".to_owned(),
                _ => {
                    let mut chars = lower.chars();
                    match chars.next() {
                        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                        None => lower,
                    }
                }
            }
        })
        .collect::<Vec<_>>()
        .join(", ");
    match version.game_versions.first() {
        Some(mc) if !mc.is_empty() => Some(format!("{loaders} {mc}")),
        _ => Some(loaders),
    }
}

fn format_version_date(iso: &str) -> String {
    if iso.len() < 10 {
        return iso.to_owned();
    }
    let year = &iso[0..4];
    let month = iso[5..7].parse::<usize>().unwrap_or(0);
    let day = iso[8..10].trim_start_matches('0');
    const MONTHS_EN: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    const MONTHS_RU: [&str; 12] = [
        "января",
        "февраля",
        "марта",
        "апреля",
        "мая",
        "июня",
        "июля",
        "августа",
        "сентября",
        "октября",
        "ноября",
        "декабря",
    ];
    if !(1..=12).contains(&month) {
        return iso.to_owned();
    }
    match crate::i18n::lang() {
        crate::i18n::Lang::Ru => format!("{day} {} {year}", MONTHS_RU[month - 1]),
        crate::i18n::Lang::En => format!("{} {day}, {year}", MONTHS_EN[month - 1]),
    }
}

fn paint_eye_icon(painter: &egui::Painter, rect: Rect, color: Color32) {
    let center = rect.center();
    let half_width = rect.width() * 0.46;
    let half_height = rect.height() * 0.3;
    let steps = 20;
    let mut points = Vec::with_capacity(steps * 2);
    for index in 0..=steps {
        let t = -1.0 + 2.0 * index as f32 / steps as f32;
        let lift = (1.0 - t * t).max(0.0).sqrt();
        points.push(pos2(
            center.x + t * half_width,
            center.y - half_height * lift,
        ));
    }
    for index in (0..=steps).rev() {
        let t = -1.0 + 2.0 * index as f32 / steps as f32;
        let lift = (1.0 - t * t).max(0.0).sqrt();
        points.push(pos2(
            center.x + t * half_width,
            center.y + half_height * lift,
        ));
    }
    painter.add(Shape::closed_line(points, Stroke::new(1.4, color)));
    painter.circle_stroke(
        center,
        (rect.height() * 0.16).max(2.0),
        Stroke::new(1.4, color),
    );
}

fn paint_warn_icon(painter: &egui::Painter, rect: Rect) {
    let c = rect.center();
    let r = rect.width().min(rect.height()) * 0.5;
    painter.add(Shape::convex_polygon(
        vec![
            c + vec2(0.0, -r * 0.85),
            c + vec2(r * 0.85, r * 0.7),
            c + vec2(-r * 0.85, r * 0.7),
        ],
        Color32::TRANSPARENT,
        Stroke::new(1.4, ASTRAL_ORANGE),
    ));
    painter.line_segment(
        [c + vec2(0.0, -r * 0.25), c + vec2(0.0, r * 0.25)],
        Stroke::new(1.4, ASTRAL_ORANGE),
    );
    painter.circle_filled(c + vec2(0.0, r * 0.45), 1.1, ASTRAL_ORANGE);
}

fn footer_action_button(ui: &mut Ui, label: &str, icon: Option<Icon>, primary: bool) -> Response {
    let font = theme::regular_font(16.0);
    let text_width = ui.fonts(|fonts| {
        fonts
            .layout_no_wrap(label.to_owned(), font.clone(), ASTRAL_PRIMARY)
            .size()
            .x
    });
    let width = text_width + 32.0 + if icon.is_some() { 28.0 } else { 0.0 };
    let (rect, response) = ui.allocate_exact_size(vec2(width.max(88.0), 40.0), Sense::click());
    let fill = if primary {
        if response.hovered() {
            theme::accent_hover()
        } else {
            ASTRAL_GREEN
        }
    } else if response.hovered() {
        ASTRAL_SURFACE_4
    } else {
        ASTRAL_BG
    };
    let fg = if primary {
        theme::on_accent()
    } else {
        ASTRAL_PRIMARY
    };
    ui.painter().rect_filled(rect, Rounding::same(8.0), fill);
    if !primary {
        ui.painter().rect_stroke(
            rect,
            Rounding::same(8.0),
            Stroke::new(1.0, ASTRAL_SURFACE_5),
        );
    }
    let mut text_x = rect.left() + 16.0;
    if let Some(icon) = icon {
        paint_icon(
            ui.painter(),
            Rect::from_center_size(pos2(rect.left() + 24.0, rect.center().y), vec2(20.0, 20.0)),
            icon,
            fg,
            1.5,
        );
        text_x += 28.0;
    }
    ui.painter().text(
        pos2(text_x, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        font,
        fg,
    );
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response
}

fn settings_modal_overlay(app: &mut App, ctx: &egui::Context) {
    modal_overlay(app, ctx, 960.0, 624.0, |ui, app| {
        if modal_header(
            app,
            ui,
            tr("Settings"),
            Some(HeaderIcon::Astral(AstralIcon::Settings)),
        ) {
            app.close_modal();
            return;
        }
        let body_h = ui.available_height();
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(vec2(228.0, body_h), Layout::top_down(Align::Min), |ui| {
                settings_nav(app, ui)
            });
            let x = ui.cursor().left();
            let top = ui.cursor().top();
            let painter = ui.painter().clone();
            painter.vline(
                x,
                top..=top + body_h,
                Stroke::new(1.0, theme::border_soft()),
            );
            ui.add_space(1.0);
            ui.allocate_ui_with_layout(
                vec2(ui.available_width(), body_h),
                Layout::top_down(Align::Min),
                |ui| {
                    ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.add_space(22.0);
                            ui.horizontal(|ui| {
                                ui.add_space(28.0);
                                ui.vertical(|ui| {
                                    ui.set_width((ui.available_width() - 28.0).max(280.0));
                                    settings_content(app, ui);
                                    ui.add_space(22.0);
                                });
                            });
                        });
                },
            );
        });
    });
}

fn settings_nav(app: &mut App, ui: &mut Ui) {
    ui.add_space(12.0);
    let items = [
        (
            SettingsTab::Appearance,
            tr("Appearance"),
            Icon::Palette,
            false,
        ),
        (SettingsTab::Language, tr("Language"), Icon::Globe, true),
        (SettingsTab::Privacy, tr("Privacy"), Icon::Shield, false),
        (
            SettingsTab::Java,
            tr("Java installations"),
            Icon::Cup,
            false,
        ),
        (
            SettingsTab::Defaults,
            tr("Default instance options"),
            Icon::Sliders,
            false,
        ),
        (
            SettingsTab::Resources,
            tr("Resource management"),
            Icon::Archive,
            false,
        ),
    ];

    for (tab, label, icon, beta) in items {
        let selected = app.settings_tab == tab;
        ui.horizontal(|ui| {
            ui.add_space(12.0);
            let (rect, resp) = ui.allocate_exact_size(
                vec2((ui.available_width() - 12.0).max(100.0), 36.0),
                Sense::click(),
            );
            let fill = if selected {
                Color32::from_rgb(21, 64, 40)
            } else if resp.hovered() {
                theme::card_hover()
            } else {
                Color32::TRANSPARENT
            };
            ui.painter().rect_filled(rect, Rounding::same(8.0), fill);
            paint_icon(
                ui.painter(),
                Rect::from_center_size(pos2(rect.left() + 17.0, rect.center().y), vec2(16.0, 16.0)),
                icon,
                if selected {
                    theme::accent()
                } else {
                    theme::muted()
                },
                1.5,
            );
            ui.painter().text(
                pos2(rect.left() + 34.0, rect.center().y),
                Align2::LEFT_CENTER,
                label,
                if selected {
                    theme::semi_font(12.5)
                } else {
                    theme::regular_font(12.5)
                },
                if selected {
                    theme::accent()
                } else {
                    theme::text()
                },
            );
            if beta {
                let badge = Rect::from_min_size(
                    pos2(rect.right() - 48.0, rect.center().y - 9.0),
                    vec2(38.0, 18.0),
                );
                ui.painter()
                    .rect_filled(badge, Rounding::same(9.0), Color32::from_rgb(20, 61, 38));
                ui.painter().text(
                    badge.center(),
                    Align2::CENTER_CENTER,
                    "Beta",
                    theme::semi_font(9.5),
                    theme::accent(),
                );
            }
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if resp.clicked() {
                app.settings_tab = tab;
            }
        });
        ui.add_space(2.0);
    }

    ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            ui.add_space(16.0);
            let (logo_rect, _) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::hover());
            paint_logo(ui.painter(), logo_rect);
            ui.add_space(8.0);
            ui.vertical(|ui| {
                ui.label(
                    RichText::new(format!("Ferrum Launcher {}", env!("CARGO_PKG_VERSION")))
                        .font(theme::semi_font(10.5))
                        .color(theme::text()),
                );
                ui.label(
                    RichText::new(&app.os_version)
                        .font(theme::regular_font(9.5))
                        .color(theme::muted()),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(14.0);
                let (rect, resp) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::click());
                paint_icon(ui.painter(), rect, Icon::Download, theme::muted(), 1.4);
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if resp.clicked() {
                    app.notify(tr("Updates are not implemented yet"));
                }
            });
        });
        ui.add_space(6.0);
    });
}

fn settings_title(ui: &mut Ui, title: &str, _subtitle: &str) {
    ui.label(
        RichText::new(title)
            .font(theme::semi_font(18.0))
            .color(theme::text()),
    );
    ui.add_space(16.0);
}

fn settings_content(app: &mut App, ui: &mut Ui) {
    match app.settings_tab {
        SettingsTab::Appearance => settings_appearance(app, ui),
        SettingsTab::Language => settings_language(app, ui),
        SettingsTab::Privacy => settings_privacy(app, ui),
        SettingsTab::Java => settings_java(app, ui),
        SettingsTab::Defaults => settings_defaults(app, ui),
        SettingsTab::Resources => settings_resources(app, ui),
    }
}

fn settings_appearance(app: &mut App, ui: &mut Ui) {
    settings_title(
        ui,
        tr("Color theme"),
        tr("Select your preferred color theme for Ferrum Launcher."),
    );

    let avail = ui.available_width();
    let gap = 12.0;
    let card_w = ((avail - gap * 2.0) / 3.0).min(210.0);

    let current = app.theme_choice;
    let ctx = ui.ctx().clone();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        if theme_card(
            ui,
            ThemeChoice::Dark,
            tr("Dark"),
            card_w,
            current == ThemeChoice::Dark,
        ) {
            app.set_theme(ThemeChoice::Dark, &ctx);
        }
        if theme_card(
            ui,
            ThemeChoice::Light,
            tr("Light"),
            card_w,
            current == ThemeChoice::Light,
        ) {
            app.set_theme(ThemeChoice::Light, &ctx);
        }
        if theme_card(
            ui,
            ThemeChoice::Oled,
            tr("OLED"),
            card_w,
            current == ThemeChoice::Oled,
        ) {
            app.set_theme(ThemeChoice::Oled, &ctx);
        }
    });
    ui.add_space(12.0);
    ui.horizontal(|ui| {
        if theme_card(
            ui,
            ThemeChoice::System,
            tr("Sync with system"),
            card_w,
            current == ThemeChoice::System,
        ) {
            app.set_theme(ThemeChoice::System, &ctx);
        }
    });

    ui.add_space(22.0);
    ui.label(
        RichText::new(tr("Advanced rendering"))
            .font(theme::semi_font(15.0))
            .color(theme::text()),
    );
    ui.add_space(8.0);
    settings_toggle_row(
        ui,
        tr("GPU-accelerated rendering"),
        tr("Use the glow renderer for smoother scrolling and animations."),
        &mut app.advanced_rendering,
    );

    ui.add_space(22.0);
    ui.label(
        RichText::new(tr("Window"))
            .font(theme::semi_font(15.0))
            .color(theme::text()),
    );
    ui.add_space(8.0);
    let minimize_before = app.data.minimize_to_tray;
    settings_toggle_row(
        ui,
        tr("Minimize to tray"),
        tr("Hide the launcher to the system tray instead of the taskbar."),
        &mut app.data.minimize_to_tray,
    );
    if minimize_before != app.data.minimize_to_tray {
        if !app.data.minimize_to_tray {
            app.hide_tray();
        }
        app.save();
    }
}

fn theme_card(
    ui: &mut Ui,
    choice: ThemeChoice,
    label: &str,
    width: f32,
    is_selected: bool,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 190.0), Sense::click());
    let painter = ui.painter();
    painter.rect_filled(
        rect,
        Rounding::same(10.0),
        if resp.hovered() {
            theme::card_hover()
        } else {
            theme::card()
        },
    );
    painter.rect_stroke(
        rect,
        Rounding::same(10.0),
        Stroke::new(
            if is_selected { 1.5 } else { 1.0 },
            if is_selected {
                theme::accent()
            } else {
                theme::border_soft()
            },
        ),
    );

    let preview = Rect::from_min_max(
        rect.min + vec2(10.0, 10.0),
        pos2(rect.right() - 10.0, rect.top() + 118.0),
    );
    paint_theme_preview(painter, preview, choice);

    let radio = pos2(rect.left() + 20.0, rect.bottom() - 30.0);
    painter.circle_stroke(
        radio,
        7.0,
        Stroke::new(
            1.2,
            if is_selected {
                theme::accent()
            } else {
                theme::muted()
            },
        ),
    );
    if is_selected {
        painter.circle_filled(radio, 4.0, theme::accent());
    }
    painter.text(
        pos2(rect.left() + 34.0, rect.bottom() - 30.0),
        Align2::LEFT_CENTER,
        label,
        if is_selected {
            theme::semi_font(12.5)
        } else {
            theme::regular_font(12.5)
        },
        if is_selected {
            theme::accent()
        } else {
            theme::text()
        },
    );

    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

fn paint_theme_preview(painter: &egui::Painter, rect: Rect, choice: ThemeChoice) {
    let (bg, panel, side, line) = match choice {
        ThemeChoice::Light => (
            Color32::from_rgb(238, 238, 242),
            Color32::from_rgb(252, 252, 255),
            Color32::from_rgb(225, 225, 232),
            Color32::from_rgb(185, 185, 195),
        ),
        ThemeChoice::Dark => (
            Color32::from_rgb(18, 18, 22),
            Color32::from_rgb(31, 31, 37),
            Color32::from_rgb(23, 23, 28),
            Color32::from_rgb(70, 70, 82),
        ),
        _ => (
            Color32::from_rgb(4, 4, 5),
            Color32::from_rgb(16, 16, 20),
            Color32::from_rgb(9, 9, 11),
            Color32::from_rgb(48, 48, 58),
        ),
    };
    painter.rect_filled(rect, Rounding::same(7.0), bg);
    let inner = rect.shrink(10.0);
    painter.rect_filled(inner, Rounding::same(5.0), panel);
    let side_rect = Rect::from_min_size(inner.min, vec2(inner.width() * 0.22, inner.height()));
    painter.rect_filled(side_rect, Rounding::same(5.0), side);
    let line_start = inner.left() + inner.width() * 0.32;
    for i in 0..3 {
        let y = inner.top() + 14.0 + i as f32 * 12.0;
        painter.rect_filled(
            Rect::from_min_size(
                pos2(line_start, y),
                vec2(inner.width() * (0.5 - i as f32 * 0.1), 5.0),
            ),
            Rounding::same(2.5),
            line,
        );
    }
    if choice == ThemeChoice::System {
        let half = Rect::from_min_max(rect.center_top(), pos2(rect.right(), rect.bottom()));
        painter.rect_filled(
            half,
            Rounding {
                nw: 0.0,
                ne: 7.0,
                sw: 0.0,
                se: 7.0,
            },
            Color32::from_rgb(238, 238, 242),
        );
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            "auto",
            theme::semi_font(10.0),
            theme::muted(),
        );
    }
}

fn settings_toggle_row(ui: &mut Ui, title: &str, _subtitle: &str, value: &mut bool) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::hover());
    ui.painter().text(
        pos2(rect.left(), rect.center().y),
        Align2::LEFT_CENTER,
        title,
        theme::regular_font(12.5),
        theme::text(),
    );
    let switch =
        Rect::from_center_size(pos2(rect.right() - 20.0, rect.center().y), vec2(38.0, 22.0));
    if switch_at(ui, switch, *value, ("settings_switch", title)).clicked() {
        *value = !*value;
    }
}

fn settings_language(app: &mut App, ui: &mut Ui) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(tr("Language"))
                .font(theme::semi_font(18.0))
                .color(theme::text()),
        );
        let (badge, _) = ui.allocate_exact_size(vec2(38.0, 18.0), Sense::hover());
        ui.painter()
            .rect_filled(badge, Rounding::same(9.0), Color32::from_rgb(20, 61, 38));
        ui.painter().text(
            badge.center(),
            Align2::CENTER_CENTER,
            "Beta",
            theme::semi_font(9.5),
            theme::accent(),
        );
    });
    ui.add_space(4.0);
    ui.label(
        RichText::new(tr("Choose the language used by the launcher."))
            .font(theme::regular_font(12.0))
            .color(theme::muted()),
    );
    ui.add_space(16.0);

    for (lang, label) in [
        (i18n::Lang::En, tr("English (United States)")),
        (i18n::Lang::Ru, "Русский"),
    ] {
        let selected = i18n::lang() == lang;
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 54.0), Sense::click());
        ui.painter().rect_filled(
            rect,
            Rounding::same(9.0),
            if resp.hovered() {
                theme::card_hover()
            } else {
                theme::card()
            },
        );
        ui.painter().rect_stroke(
            rect,
            Rounding::same(9.0),
            Stroke::new(
                1.0,
                if selected {
                    theme::accent()
                } else {
                    theme::border_soft()
                },
            ),
        );
        ui.painter().text(
            pos2(rect.left() + 16.0, rect.center().y),
            Align2::LEFT_CENTER,
            label,
            if selected {
                theme::semi_font(13.0)
            } else {
                theme::regular_font(13.0)
            },
            if selected {
                theme::accent()
            } else {
                theme::text()
            },
        );
        if selected {
            paint_icon(
                ui.painter(),
                Rect::from_center_size(
                    pos2(rect.right() - 22.0, rect.center().y),
                    vec2(16.0, 16.0),
                ),
                Icon::Check,
                theme::accent(),
                1.7,
            );
        }
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if resp.clicked() {
            app.set_language(lang, ui.ctx());
        }
        ui.add_space(7.0);
    }
}

fn settings_privacy(app: &mut App, ui: &mut Ui) {
    settings_title(
        ui,
        tr("Privacy"),
        tr("Control what Ferrum Launcher is allowed to send."),
    );
    let before = (app.data.telemetry, app.data.crash_reports);
    settings_toggle_row(
        ui,
        tr("Anonymous telemetry"),
        tr("Send anonymous usage statistics. Disabled by default."),
        &mut app.data.telemetry,
    );
    settings_toggle_row(
        ui,
        tr("Crash reports"),
        tr("Keep local crash logs for troubleshooting."),
        &mut app.data.crash_reports,
    );
    if (app.data.telemetry, app.data.crash_reports) != before {
        app.save();
    }
}

fn settings_java(app: &mut App, ui: &mut Ui) {
    settings_title(
        ui,
        tr("Java installations"),
        tr("Pick the Java runtime used for new launches."),
    );

    let selected_path = app.data.java_path.clone();
    let list = app.java_list.clone();
    if list.is_empty() {
        ui.label(
            RichText::new(tr(
                "No Java installations were found. Install a JDK/JRE and rescan.",
            ))
            .font(theme::regular_font(12.0))
            .color(theme::red()),
        );
    }
    for java in &list {
        let is_selected = selected_path
            .as_deref()
            .map(|p| java.path.display().to_string() == p)
            .unwrap_or(false)
            || (selected_path.is_none()
                && app
                    .java
                    .as_ref()
                    .map(|j| j.path == java.path)
                    .unwrap_or(false));
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 58.0), Sense::click());
        ui.painter().rect_filled(
            rect,
            Rounding::same(9.0),
            if resp.hovered() {
                theme::card_hover()
            } else {
                theme::card()
            },
        );
        ui.painter().rect_stroke(
            rect,
            Rounding::same(9.0),
            Stroke::new(
                1.0,
                if is_selected {
                    theme::accent()
                } else {
                    theme::border_soft()
                },
            ),
        );
        paint_icon(
            ui.painter(),
            Rect::from_center_size(pos2(rect.left() + 24.0, rect.center().y), vec2(18.0, 18.0)),
            Icon::Cup,
            if is_selected {
                theme::accent()
            } else {
                theme::muted()
            },
            1.5,
        );
        ui.painter().text(
            pos2(rect.left() + 44.0, rect.center().y - 9.0),
            Align2::LEFT_CENTER,
            format!("Java {}  •  {}", java.major, java.version),
            theme::semi_font(12.5),
            theme::text(),
        );
        ui.painter().text(
            pos2(rect.left() + 44.0, rect.center().y + 10.0),
            Align2::LEFT_CENTER,
            short_path(&java.path),
            theme::mono_font(9.5),
            theme::muted(),
        );
        if is_selected {
            paint_icon(
                ui.painter(),
                Rect::from_center_size(
                    pos2(rect.right() - 22.0, rect.center().y),
                    vec2(16.0, 16.0),
                ),
                Icon::Check,
                theme::accent(),
                1.7,
            );
        }
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if resp.clicked() {
            app.select_java(&java.path);
        }
        ui.add_space(7.0);
    }

    ui.add_space(8.0);
    if secondary_button(ui, tr("Rescan")).clicked() {
        app.rescan_java();
    }
}

fn settings_defaults(app: &mut App, ui: &mut Ui) {
    settings_title(
        ui,
        tr("Default instance options"),
        tr("Defaults applied to new instances and offline launches."),
    );

    field_label(ui, tr("Offline nickname"));
    ui.horizontal(|ui| {
        ui.add_sized(
            [260.0, 34.0],
            egui::TextEdit::singleline(&mut app.account_buf)
                .hint_text(tr("3–16 chars: a-z, 0-9, _"))
                .vertical_align(Align::Center)
                .margin(Margin::symmetric(10.0, 8.0)),
        );
        if accent_button(
            ui,
            tr("Save nickname"),
            is_valid_username(app.account_buf.trim()),
        )
        .clicked()
        {
            app.save_account();
        }
    });
    ui.add_space(4.0);
    ui.label(
        RichText::new(format!(
            "Current: {}  •  UUID {}",
            app.data.account,
            crate::model::offline_uuid(&app.data.account)
        ))
        .font(theme::mono_font(10.0))
        .color(theme::muted()),
    );

    ui.add_space(18.0);
    field_label(ui, tr("Default memory"));
    let mut memory = app.data.memory_mb;
    if ui
        .add(
            egui::Slider::new(&mut memory, 1024..=16384)
                .step_by(512.0)
                .suffix(" MB"),
        )
        .changed()
    {
        app.data.memory_mb = memory;
        app.save();
    }
}
fn settings_resources(app: &mut App, ui: &mut Ui) {
    settings_title(
        ui,
        tr("Resource management"),
        tr("Where Ferrum stores Minecraft versions, libraries, assets, and instances."),
    );

    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 62.0), Sense::hover());
    ui.painter()
        .rect_filled(rect, Rounding::same(9.0), theme::card());
    ui.painter().rect_stroke(
        rect,
        Rounding::same(9.0),
        Stroke::new(1.0, theme::border_soft()),
    );
    paint_icon(
        ui.painter(),
        Rect::from_center_size(pos2(rect.left() + 24.0, rect.center().y), vec2(18.0, 18.0)),
        Icon::Folder,
        theme::accent(),
        1.5,
    );
    ui.painter().text(
        pos2(rect.left() + 44.0, rect.center().y),
        Align2::LEFT_CENTER,
        app.paths.root.display().to_string(),
        theme::mono_font(11.0),
        theme::text(),
    );

    ui.add_space(10.0);
    ui.horizontal(|ui| {
        if secondary_button(ui, tr("Open data folder")).clicked() {
            open_folder(&app.paths.root);
        }
        if secondary_button(ui, tr("Open instances")).clicked() {
            open_folder(&app.paths.instances);
        }
        if secondary_button(ui, tr("Open logs")).clicked() {
            open_folder(&app.paths.root.join("launcher_logs"));
        }
    });
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        if secondary_button(ui, tr("Change data folder")).clicked() {
            app.change_data_dir();
        }
        if secondary_button(ui, tr("Restart launcher")).clicked() {
            app.restart_launcher();
        }
    });

    ui.add_space(16.0);
    field_label(ui, tr("CurseForge API key"));
    ui.horizontal(|ui| {
        let width = (ui.available_width() - 120.0).max(160.0);
        ui.add_sized(
            [width, 34.0],
            egui::TextEdit::singleline(&mut app.data.curseforge_api_key)
                .password(true)
                .hint_text("$2a$10$…")
                .vertical_align(Align::Center)
                .margin(Margin::symmetric(10.0, 7.0)),
        );
        if secondary_button(ui, tr("Save")).clicked() {
            app.save();
            app.notify(tr("Settings saved"));
        }
    });

    ui.add_space(16.0);
    let versions = app
        .paths
        .versions
        .read_dir()
        .map(|d| d.flatten().count())
        .unwrap_or(0);
    let objects = app
        .paths
        .assets
        .join("objects")
        .read_dir()
        .map(|d| d.flatten().count())
        .unwrap_or(0);
    let instances = app.data.instances.len();
    for (label, value) in [
        (tr("Minecraft versions"), versions.to_string()),
        (tr("Asset object groups"), objects.to_string()),
        (tr("Instances"), instances.to_string()),
    ] {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(label)
                    .font(theme::regular_font(12.0))
                    .color(theme::muted()),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new(value)
                        .font(theme::semi_font(12.0))
                        .color(theme::text()),
                );
            });
        });
    }
}

// ---------------------------------------------------------------------------
// Instance settings modal (per-instance overrides)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
enum InstanceSettingsAction {
    None,
    Duplicate(String),
    Delete(String),
}

fn memory_slider(ui: &mut Ui, value: &mut u32, max_mb: u32) {
    let min: u32 = 1024;
    let max: u32 = max_mb.max(4096);
    let step: u32 = 512;
    let width = ui.available_width().max(200.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 42.0), Sense::click_and_drag());
    let rect = Rect::from_min_size(
        pos2(rect.min.x.round(), rect.min.y.round()),
        vec2(width.round(), 42.0),
    );
    let track = Rect::from_min_max(
        pos2(rect.left() + 8.0, rect.top() + 7.0),
        pos2(rect.right() - 8.0, rect.top() + 11.0),
    );
    if resp.clicked() || resp.dragged() {
        if let Some(p) = resp.interact_pointer_pos() {
            let t = ((p.x - track.left()) / track.width()).clamp(0.0, 1.0);
            let raw = (min as f32 + t * (max - min) as f32) as u32;
            *value = (((raw + step / 2) / step) * step).clamp(min, max);
        }
    }
    let t = ((*value).saturating_sub(min) as f32) / (max - min) as f32;
    let painter = ui.painter();
    painter.rect_filled(track, Rounding::same(2.0), ASTRAL_CONTROL);
    if t > 0.0 {
        let fill = Rect::from_min_max(
            track.min,
            pos2(track.left() + track.width() * t, track.bottom()),
        );
        painter.rect_filled(fill, Rounding::same(2.0), theme::accent());
    }
    let hx = (track.left() + track.width() * t).round();
    painter.circle_filled(pos2(hx, track.center().y), 6.5, theme::accent());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    for gb in [2u32, 4, 6, 8, 12, 16, 24, 32, 48, 64, 96, 128, 192, 256] {
        let mb = gb * 1024;
        if mb > max {
            continue;
        }
        let mt = (mb - min) as f32 / (max - min) as f32;
        let x = (track.left() + track.width() * mt).round();
        painter.vline(
            x,
            (track.bottom() + 2.0)..=(track.bottom() + 5.0),
            Stroke::new(1.0, theme::border_soft()),
        );
        let label_x = x.clamp(rect.left() + 14.0, rect.right() - 14.0);
        let color = if *value == mb {
            theme::accent()
        } else {
            theme::dim()
        };
        painter.text(
            pos2(label_x, rect.bottom() - 8.0),
            Align2::CENTER_CENTER,
            format!("{gb} GB"),
            theme::regular_font(8.5),
            color,
        );
    }
}

fn server_settings_overlay(app: &mut App, ctx: &egui::Context) {
    if !app.server_settings_open {
        return;
    }
    let Some((inst_id, mut config)) = app.server_settings_draft.clone() else {
        return;
    };
    let max_mb = ((((crate::win::total_memory_mb() as u32) + 511) / 512) * 512).max(4096);
    config.memory_mb = config.memory_mb.clamp(1024, max_mb);
    let mut save = false;
    let mut cancel = false;
    let mut close = false;
    modal_overlay(app, ctx, 560.0, 560.0, |ui, app| {
        close = modal_header(
            app,
            ui,
            tr("Server settings"),
            Some(HeaderIcon::Astral(AstralIcon::Settings)),
        );
        let footer_h = 60.0;
        let body_h = (ui.available_height() - footer_h).max(220.0);
        ui.allocate_ui_with_layout(
            vec2(ui.available_width(), body_h),
            Layout::top_down(Align::Min),
            |ui| {
                ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.add_space(10.0);
                        ui.horizontal(|ui| {
                            ui.add_space(20.0);
                            ui.vertical(|ui| {
                                ui.set_width((ui.available_width() - 20.0).max(280.0));

                                field_label(ui, tr("Server folder"));
                                ui.horizontal(|ui| {
                                    let width = (ui.available_width() - 110.0).max(160.0);
                                    ui.add_sized(
                                        [width, 34.0],
                                        egui::TextEdit::singleline(&mut config.folder)
                                            .vertical_align(Align::Center)
                                            .margin(Margin::symmetric(10.0, 7.0)),
                                    );
                                    if secondary_button(ui, tr("Browse…")).clicked() {
                                        let start = config.folder.clone();
                                        let mut dialog = rfd::FileDialog::new();
                                        if !start.trim().is_empty() {
                                            dialog = dialog.set_directory(start);
                                        }
                                        if let Some(path) = dialog.pick_folder() {
                                            config.folder = path.display().to_string();
                                            if let Some(jar) = crate::server::detect_jar(&path) {
                                                config.jar = jar
                                                    .strip_prefix(&path)
                                                    .unwrap_or(&jar)
                                                    .display()
                                                    .to_string();
                                            }
                                        }
                                    }
                                });
                                ui.add_space(10.0);

                                field_label(ui, tr("Server jar / script"));
                                ui.horizontal(|ui| {
                                    let width = (ui.available_width() - 110.0).max(140.0);
                                    ui.add_sized(
                                        [width, 34.0],
                                        egui::TextEdit::singleline(&mut config.jar)
                                            .hint_text("server.jar / run.bat")
                                            .vertical_align(Align::Center)
                                            .margin(Margin::symmetric(10.0, 7.0)),
                                    );
                                    if secondary_button(ui, tr("Browse…")).clicked() {
                                        if let Some(path) = rfd::FileDialog::new()
                                            .add_filter(
                                                "Server jar / script",
                                                &["jar", "bat", "cmd", "sh"],
                                            )
                                            .pick_file()
                                        {
                                            config.jar = path.display().to_string();
                                        }
                                    }
                                });
                                ui.add_space(10.0);

                                field_label(ui, tr("Java path (optional)"));
                                ui.horizontal(|ui| {
                                    let width = (ui.available_width() - 110.0).max(160.0);
                                    ui.add_sized(
                                        [width, 34.0],
                                        egui::TextEdit::singleline(&mut config.java_path)
                                            .hint_text(tr("Auto-detect"))
                                            .vertical_align(Align::Center)
                                            .margin(Margin::symmetric(10.0, 7.0)),
                                    );
                                    if secondary_button(ui, tr("Browse…")).clicked() {
                                        if let Some(path) = rfd::FileDialog::new().pick_file() {
                                            config.java_path = path.display().to_string();
                                        }
                                    }
                                });
                                ui.add_space(12.0);

                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(tr("Memory"))
                                            .font(theme::semi_font(11.5))
                                            .color(theme::text()),
                                    );
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        ui.label(
                                            RichText::new(format!(
                                                "{:.1} GB",
                                                config.memory_mb as f32 / 1024.0
                                            ))
                                            .font(theme::semi_font(11.5))
                                            .color(theme::accent()),
                                        );
                                    });
                                });
                                ui.add_space(2.0);
                                memory_slider(ui, &mut config.memory_mb, max_mb);
                                ui.add_space(10.0);

                                field_label(ui, tr("JVM arguments (optional)"));
                                ui.add(
                                    egui::TextEdit::singleline(&mut config.jvm_args)
                                        .hint_text("-XX:+UseG1GC")
                                        .desired_width(f32::INFINITY),
                                );
                                ui.add_space(10.0);

                                field_label(ui, tr("Server arguments"));
                                ui.add(
                                    egui::TextEdit::singleline(&mut config.server_args)
                                        .hint_text("nogui")
                                        .desired_width(f32::INFINITY),
                                );
                                ui.add_space(18.0);
                            });
                        });
                    });
            },
        );

        let (rect, _) =
            ui.allocate_exact_size(vec2(ui.available_width(), footer_h), Sense::hover());
        ui.painter().hline(
            rect.x_range(),
            rect.top() + 0.5,
            Stroke::new(1.0, theme::border_soft()),
        );
        let save_rect = Rect::from_center_size(
            pos2(rect.right() - 24.0 - 42.0, rect.center().y),
            vec2(84.0, 36.0),
        );
        let cancel_rect = Rect::from_center_size(
            pos2(save_rect.left() - 10.0 - 42.0, rect.center().y),
            vec2(84.0, 36.0),
        );
        if accent_button_at(
            ui,
            save_rect,
            tr("Save"),
            true,
            theme::accent(),
            theme::on_accent(),
            Some(("server_settings_save", inst_id.as_str())),
        )
        .clicked()
        {
            save = true;
        }
        if secondary_button_at(ui, cancel_rect, tr("Cancel")).clicked() {
            cancel = true;
        }
    });

    if close || cancel {
        app.server_settings_open = false;
        app.server_settings_draft = None;
    } else if save {
        app.save_server_config(&inst_id, config);
    } else {
        app.server_settings_draft = Some((inst_id, config));
    }
}

fn instance_settings_overlay(app: &mut App, ctx: &egui::Context) {
    if app.instance_draft.is_none() {
        return;
    }
    modal_overlay(app, ctx, 800.0, 640.0, |ui, app| {
        if modal_header(
            app,
            ui,
            tr("Instance settings"),
            Some(HeaderIcon::Astral(AstralIcon::Settings)),
        ) {
            app.instance_draft = None;
            return;
        }
        let footer_h = 62.0;
        let body_h = (ui.available_height() - footer_h).max(220.0);
        let mut action = InstanceSettingsAction::None;
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(vec2(190.0, body_h), Layout::top_down(Align::Min), |ui| {
                instance_settings_nav(app, ui)
            });
            let x = ui.cursor().left();
            let top = ui.cursor().top();
            let painter = ui.painter().clone();
            painter.vline(
                x,
                top..=top + body_h,
                Stroke::new(1.0, theme::border_soft()),
            );
            ui.add_space(1.0);
            ui.allocate_ui_with_layout(
                vec2(ui.available_width(), body_h),
                Layout::top_down(Align::Min),
                |ui| {
                    ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.add_space(18.0);
                            ui.horizontal(|ui| {
                                ui.add_space(24.0);
                                ui.vertical(|ui| {
                                    ui.set_width((ui.available_width() - 24.0).max(280.0));
                                    action = instance_settings_content(app, ui);
                                    ui.add_space(18.0);
                                });
                            });
                        });
                },
            );
        });

        match action {
            InstanceSettingsAction::Duplicate(id) => {
                app.duplicate_instance(&id);
                return;
            }
            InstanceSettingsAction::Delete(id) => {
                app.delete_instance(&id);
                return;
            }
            InstanceSettingsAction::None => {}
        }

        let (rect, _) =
            ui.allocate_exact_size(vec2(ui.available_width(), footer_h), Sense::hover());
        let painter = ui.painter().clone();
        painter.hline(
            rect.x_range(),
            rect.top() + 0.5,
            Stroke::new(1.0, theme::border_soft()),
        );
        let save_rect = Rect::from_center_size(
            pos2(rect.right() - 24.0 - 42.0, rect.center().y),
            vec2(84.0, 36.0),
        );
        let cancel_rect = Rect::from_center_size(
            pos2(save_rect.left() - 10.0 - 42.0, rect.center().y),
            vec2(84.0, 36.0),
        );
        let draft_id = app
            .instance_draft
            .as_ref()
            .map(|draft| draft.id.clone())
            .unwrap_or_default();
        if accent_button_at(
            ui,
            save_rect,
            tr("Save"),
            true,
            theme::accent(),
            theme::on_accent(),
            Some(("instance_settings_save", draft_id.as_str())),
        )
        .clicked()
        {
            app.save_instance_settings();
        }
        if secondary_button_at(ui, cancel_rect, tr("Cancel")).clicked() {
            app.instance_draft = None;
        }
    });
}

fn instance_settings_nav(app: &mut App, ui: &mut Ui) {
    let Some(current) = app.instance_draft.as_ref().map(|draft| draft.tab) else {
        return;
    };
    let items = [
        (InstanceSettingsTab::General, tr("General"), None),
        (
            InstanceSettingsTab::JavaMemory,
            tr("Java & memory"),
            Some(Icon::Cup),
        ),
        (
            InstanceSettingsTab::Launch,
            tr("Launch"),
            Some(Icon::Sliders),
        ),
        (InstanceSettingsTab::Hooks, tr("Hooks"), Some(Icon::Share)),
        (InstanceSettingsTab::Danger, tr("Danger"), Some(Icon::Close)),
    ];
    ui.add_space(12.0);
    for (tab, label, icon) in items {
        let selected = current == tab;
        ui.horizontal(|ui| {
            ui.add_space(12.0);
            let (rect, resp) = ui.allocate_exact_size(
                vec2((ui.available_width() - 12.0).max(100.0), 36.0),
                Sense::click(),
            );
            let fill = if selected {
                Color32::from_rgb(21, 64, 40)
            } else if resp.hovered() {
                theme::card_hover()
            } else {
                Color32::TRANSPARENT
            };
            ui.painter().rect_filled(rect, Rounding::same(8.0), fill);
            let icon_color = if selected {
                theme::accent()
            } else if tab == InstanceSettingsTab::Danger {
                theme::red()
            } else {
                theme::muted()
            };
            let icon_rect =
                Rect::from_center_size(pos2(rect.left() + 17.0, rect.center().y), vec2(16.0, 16.0));
            match icon {
                Some(icon) => {
                    paint_icon(ui.painter(), icon_rect, icon, icon_color, 1.5);
                }
                None => {
                    paint_astral_icon(app, ui, icon_rect, AstralIcon::Settings, icon_color);
                }
            }
            ui.painter().text(
                pos2(rect.left() + 34.0, rect.center().y),
                Align2::LEFT_CENTER,
                label,
                if selected {
                    theme::semi_font(12.5)
                } else {
                    theme::regular_font(12.5)
                },
                if selected {
                    theme::accent()
                } else if tab == InstanceSettingsTab::Danger {
                    theme::red()
                } else {
                    theme::text()
                },
            );
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if resp.clicked() {
                if let Some(draft) = app.instance_draft.as_mut() {
                    draft.tab = tab;
                }
            }
        });
        ui.add_space(2.0);
    }

    ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
        ui.add_space(12.0);
    });
}

fn instance_settings_content(app: &mut App, ui: &mut Ui) -> InstanceSettingsAction {
    let ctx = ui.ctx().clone();
    let icon_path = app
        .instance_draft
        .as_ref()
        .and_then(|draft| draft.icon_path.clone());
    let icon_texture = icon_path
        .as_deref()
        .and_then(|path| app.texture_for(&ctx, path));
    let icon_seed = app
        .instance_draft
        .as_ref()
        .and_then(|draft| draft.icon_seed);
    let global_memory = app.data.memory_mb;
    let global_java = app.java.clone();
    let Some(draft) = app.instance_draft.as_mut() else {
        return InstanceSettingsAction::None;
    };

    let mut action = InstanceSettingsAction::None;
    match draft.tab {
        InstanceSettingsTab::General => {
            ui.label(
                RichText::new(tr("General"))
                    .font(theme::semi_font(18.0))
                    .color(theme::text()),
            );
            ui.add_space(16.0);

            ui.horizontal(|ui| {
                let (icon_rect, _) = ui.allocate_exact_size(vec2(76.0, 76.0), Sense::hover());
                let painter = ui.painter().clone();
                painter.rect_filled(icon_rect, Rounding::same(12.0), theme::card());
                painter.rect_stroke(
                    icon_rect,
                    Rounding::same(12.0),
                    Stroke::new(1.0, theme::border()),
                );
                if let Some(texture) = icon_texture {
                    painter.image(
                        texture,
                        icon_rect.shrink(4.0),
                        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                        Color32::WHITE,
                    );
                } else if let Some(seed) = icon_seed {
                    paint_thumb(&painter, icon_rect.shrink(4.0), seed);
                } else {
                    paint_icon(
                        &painter,
                        icon_rect.shrink(21.0),
                        Icon::Cube,
                        theme::text(),
                        1.4,
                    );
                }
                ui.add_space(12.0);
                ui.vertical(|ui| {
                    if secondary_icon_button(ui, tr("Select icon"), Icon::Upload).clicked() {
                        if let Some(path) = rfd::FileDialog::new()
                            .add_filter("Images", &["png", "jpg", "jpeg", "webp"])
                            .pick_file()
                        {
                            draft.icon_path = Some(path.display().to_string());
                        }
                    }
                    ui.add_space(4.0);
                    if secondary_icon_button(ui, tr("Remove icon"), Icon::Close).clicked() {
                        draft.icon_path = None;
                        draft.icon_seed = None;
                    }
                });
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                for index in 0..8u64 {
                    let (rect, resp) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::click());
                    paint_thumb(ui.painter(), rect, index);
                    if draft.icon_seed == Some(index) && draft.icon_path.is_none() {
                        ui.painter().rect_stroke(
                            rect.expand(2.0),
                            Rounding::same(10.0),
                            Stroke::new(1.8, theme::accent()),
                        );
                    }
                    if resp.clicked() {
                        draft.icon_seed = Some(index);
                        draft.icon_path = None;
                    }
                }
            });
            ui.add_space(16.0);
            field_label(ui, tr("Name"));
            ui.add_sized(
                [ui.available_width(), 36.0],
                egui::TextEdit::singleline(&mut draft.name)
                    .vertical_align(Align::Center)
                    .margin(Margin::symmetric(10.0, 8.0)),
            );
            ui.add_space(12.0);
            field_label(ui, tr("Group"));
            ui.add_sized(
                [ui.available_width(), 36.0],
                egui::TextEdit::singleline(&mut draft.group)
                    .hint_text(tr("Optional group name"))
                    .vertical_align(Align::Center)
                    .margin(Margin::symmetric(10.0, 8.0)),
            );
            if let Some(inst) = app.data.instance(&draft.id) {
                ui.add_space(14.0);
                ui.label(
                    RichText::new(format!(
                        "{}  •  Minecraft {}  •  {}",
                        inst.loader.name(),
                        inst.mc,
                        if inst.loader_version.is_empty() {
                            tr("not installed").to_owned()
                        } else {
                            inst.loader_version.clone()
                        }
                    ))
                    .font(theme::mono_font(10.5))
                    .color(theme::muted()),
                );
            }
        }
        InstanceSettingsTab::JavaMemory => {
            ui.label(
                RichText::new(tr("Java & memory"))
                    .font(theme::semi_font(18.0))
                    .color(theme::text()),
            );
            ui.add_space(14.0);

            settings_toggle_row(
                ui,
                tr("Override default memory"),
                &format!("Global default: {} MB", global_memory),
                &mut draft.memory_override,
            );
            if draft.memory_override {
                ui.add_space(4.0);
                ui.add(
                    egui::Slider::new(&mut draft.memory_mb, 1024..=16384)
                        .step_by(512.0)
                        .suffix(" MB"),
                );
            }

            ui.add_space(18.0);
            let global_java_label = global_java
                .as_ref()
                .map(|java| format!("Java {} • {}", java.major, short_path(&java.path)))
                .unwrap_or_else(|| tr("Auto-detect").to_owned());
            settings_toggle_row(
                ui,
                tr("Override Java runtime"),
                &global_java_label,
                &mut draft.java_override,
            );
            if draft.java_override {
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.add_sized(
                        [ui.available_width() - 130.0, 36.0],
                        egui::TextEdit::singleline(&mut draft.java_path)
                            .hint_text(tr("Path to java.exe"))
                            .vertical_align(Align::Center)
                            .margin(Margin::symmetric(10.0, 8.0)),
                    );
                    if secondary_button(ui, tr("Browse…")).clicked() {
                        if let Some(path) = rfd::FileDialog::new()
                            .add_filter("Java", &["exe"])
                            .pick_file()
                        {
                            draft.java_path = path.display().to_string();
                        }
                    }
                });
            }
        }
        InstanceSettingsTab::Launch => {
            ui.label(
                RichText::new(tr("Launch arguments"))
                    .font(theme::semi_font(18.0))
                    .color(theme::text()),
            );
            ui.add_space(14.0);

            field_label(ui, tr("JVM arguments"));
            ui.add(
                egui::TextEdit::multiline(&mut draft.jvm_args)
                    .hint_text("-XX:+UseG1GC …")
                    .desired_rows(2)
                    .desired_width(f32::INFINITY),
            );
            ui.add_space(10.0);
            field_label(ui, tr("Game arguments"));
            ui.add(
                egui::TextEdit::multiline(&mut draft.game_args)
                    .hint_text("--width 1920 --height 1080")
                    .desired_rows(2)
                    .desired_width(f32::INFINITY),
            );
            ui.add_space(10.0);
            field_label(ui, tr("Environment variables (KEY=VALUE)"));
            ui.add(
                egui::TextEdit::multiline(&mut draft.env_vars)
                    .hint_text("JAVA_TOOL_OPTIONS=…")
                    .desired_rows(2)
                    .desired_width(f32::INFINITY),
            );
            ui.add_space(14.0);
            field_label(ui, tr("Window resolution"));
            ui.horizontal(|ui| {
                ui.add_sized(
                    [90.0, 34.0],
                    egui::TextEdit::singleline(&mut draft.width)
                        .hint_text(tr("Width"))
                        .vertical_align(Align::Center)
                        .margin(Margin::symmetric(10.0, 7.0)),
                );
                ui.label(RichText::new("×").color(theme::muted()));
                ui.add_sized(
                    [90.0, 34.0],
                    egui::TextEdit::singleline(&mut draft.height)
                        .hint_text(tr("Height"))
                        .vertical_align(Align::Center)
                        .margin(Margin::symmetric(10.0, 7.0)),
                );
            });
            ui.add_space(6.0);
            settings_toggle_row(
                ui,
                tr("Fullscreen"),
                tr("Pass --fullscreen when launching this instance."),
                &mut draft.fullscreen,
            );
        }
        InstanceSettingsTab::Hooks => {
            ui.label(
                RichText::new(tr("Hooks"))
                    .font(theme::semi_font(18.0))
                    .color(theme::text()),
            );
            ui.add_space(14.0);

            field_label(ui, tr("Pre-launch"));
            ui.add(
                egui::TextEdit::singleline(&mut draft.hook_pre)
                    .hint_text("e.g. taskkill /IM Overwolf.exe /F")
                    .vertical_align(Align::Center)
                    .margin(Margin::symmetric(10.0, 8.0))
                    .desired_width(f32::INFINITY),
            );
            ui.add_space(10.0);
            field_label(ui, tr("Wrapper"));
            ui.add(
                egui::TextEdit::singleline(&mut draft.hook_wrapper)
                    .hint_text("e.g. \"C:\\Tools\\wrap.exe\"")
                    .vertical_align(Align::Center)
                    .margin(Margin::symmetric(10.0, 8.0))
                    .desired_width(f32::INFINITY),
            );
            ui.add_space(10.0);
            field_label(ui, tr("Post-exit"));
            ui.add(
                egui::TextEdit::singleline(&mut draft.hook_post)
                    .hint_text("e.g. shutdown /s /t 60")
                    .vertical_align(Align::Center)
                    .margin(Margin::symmetric(10.0, 8.0))
                    .desired_width(f32::INFINITY),
            );
        }
        InstanceSettingsTab::Danger => {
            ui.label(
                RichText::new(tr("Danger zone"))
                    .font(theme::semi_font(18.0))
                    .color(theme::red()),
            );
            ui.add_space(4.0);
            ui.label(
                RichText::new(tr(
                    "Duplicate the instance, or delete it together with its folder.",
                ))
                .font(theme::regular_font(11.5))
                .color(theme::muted()),
            );
            ui.add_space(18.0);
            if secondary_button(ui, tr("Duplicate instance")).clicked() {
                action = InstanceSettingsAction::Duplicate(draft.id.clone());
            }
            ui.add_space(18.0);
            ui.separator();
            ui.add_space(14.0);
            if !draft.confirm_delete {
                if accent_button_at(
                    ui,
                    Rect::from_min_size(ui.cursor().min, vec2(150.0, 36.0)),
                    tr("Delete instance"),
                    true,
                    theme::red(),
                    Color32::WHITE,
                    Some(("delete_instance", draft.id.as_str())),
                )
                .clicked()
                {
                    draft.confirm_delete = true;
                }
                ui.allocate_space(vec2(150.0, 36.0));
            } else {
                ui.label(
                    RichText::new(tr(
                        "Delete this instance and its saves/mods? This cannot be undone.",
                    ))
                    .font(theme::regular_font(12.0))
                    .color(theme::red()),
                );
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if accent_button_at(
                        ui,
                        Rect::from_min_size(ui.cursor().min, vec2(150.0, 36.0)),
                        tr("Yes, delete forever"),
                        true,
                        theme::red(),
                        Color32::WHITE,
                        Some(("confirm_delete", draft.id.as_str())),
                    )
                    .clicked()
                    {
                        action = InstanceSettingsAction::Delete(draft.id.clone());
                    }
                    let (after, _) = ui.allocate_exact_size(vec2(160.0, 36.0), Sense::hover());
                    let _ = after;
                    if secondary_button(ui, tr("Cancel")).clicked() {
                        draft.confirm_delete = false;
                    }
                });
            }
        }
    }
    action
}

fn _legacy_create_page(app: &mut App, ui: &mut Ui) {
    ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.add_space(PAD);
            ui.horizontal(|ui| {
                ui.add_space(PAD);
                ui.vertical(|ui| {
                    ui.set_width((ui.available_width() - PAD).min(640.0).max(200.0));
                    ui.label(
                        RichText::new(tr("Create instance"))
                            .font(theme::bold_font(28.0))
                            .color(theme::text()),
                    );
                    ui.label(
                        RichText::new(tr(
                            "Pick a version and loader. Minecraft is installed on first launch.",
                        ))
                        .font(theme::regular_font(13.0))
                        .color(theme::muted()),
                    );
                    ui.add_space(18.0);

                    egui::Frame::none()
                        .fill(theme::panel())
                        .rounding(Rounding::same(12.0))
                        .stroke(Stroke::new(1.0, theme::border_soft()))
                        .inner_margin(Margin::same(22.0))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            field_label(ui, "NAME");
                            ui.add_sized(
                                [ui.available_width(), 36.0],
                                egui::TextEdit::singleline(&mut app.create.name)
                                    .hint_text(tr("My Minecraft instance"))
                                    .vertical_align(Align::Center)
                                    .margin(Margin::symmetric(10.0, 8.0)),
                            );
                            ui.add_space(16.0);

                            field_label(ui, "MINECRAFT VERSION");
                            let before = app.create.mc.clone();
                            egui::ComboBox::from_id_salt("mc_version")
                                .selected_text(app.create.mc.clone())
                                .width(220.0)
                                .show_ui(ui, |ui| {
                                    for version in ["1.20.1", "1.21.1"] {
                                        ui.selectable_value(
                                            &mut app.create.mc,
                                            version.to_owned(),
                                            version,
                                        );
                                    }
                                });
                            if app.create.mc != before {
                                app.on_mc_changed();
                            }
                            ui.add_space(16.0);

                            field_label(ui, "LOADER");
                            ui.horizontal(|ui| {
                                for loader in Loader::all() {
                                    let selected = app.create.loader == loader;
                                    let galley = ui.fonts(|f| {
                                        f.layout_no_wrap(
                                            loader.name().to_owned(),
                                            theme::semi_font(12.5),
                                            if selected {
                                                theme::on_accent()
                                            } else {
                                                theme::text()
                                            },
                                        )
                                    });
                                    let (rect, resp) = ui.allocate_exact_size(
                                        vec2(galley.size().x + 32.0, 34.0),
                                        Sense::click(),
                                    );
                                    let fill = if selected {
                                        theme::accent()
                                    } else if resp.hovered() {
                                        theme::card_hover()
                                    } else {
                                        theme::card()
                                    };
                                    ui.painter().rect_filled(rect, Rounding::same(8.0), fill);
                                    ui.painter().galley(
                                        pos2(
                                            rect.center().x - galley.size().x / 2.0,
                                            rect.center().y - galley.size().y / 2.0,
                                        ),
                                        galley,
                                        theme::text(),
                                    );
                                    if resp.clicked() {
                                        app.create.loader = loader;
                                        app.create.loader_version = if loader == Loader::Forge
                                            && app.create.mc == "1.20.1"
                                        {
                                            "47.4.29".to_owned()
                                        } else {
                                            String::new()
                                        };
                                    }
                                }
                            });
                            ui.add_space(16.0);

                            if app.create.loader != Loader::Vanilla {
                                field_label(
                                    ui,
                                    match app.create.loader {
                                        Loader::Forge => "FORGE VERSION",
                                        Loader::NeoForge => "NEOFORGE VERSION",
                                        Loader::Quilt => "QUILT LOADER VERSION",
                                        _ => "FABRIC LOADER VERSION",
                                    },
                                );
                                ui.add_sized(
                                    [ui.available_width(), 36.0],
                                    egui::TextEdit::singleline(&mut app.create.loader_version)
                                        .hint_text("auto (recommended / latest stable)"),
                                );
                                ui.add_space(16.0);
                            }

                            let can_create = !app.create.name.trim().is_empty();
                            if accent_button(ui, tr("Create instance"), can_create).clicked() {
                                app.create_instance();
                            }
                        });

                    ui.add_space(22.0);
                });
            });
        });
}

fn field_label(ui: &mut Ui, text: &str) {
    ui.label(
        RichText::new(text)
            .font(theme::semi_font(12.5))
            .color(theme::text()),
    );
    ui.add_space(6.0);
}

fn settings_page(app: &mut App, ui: &mut Ui) {
    ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.add_space(PAD);
            ui.horizontal(|ui| {
                ui.add_space(PAD);
                ui.vertical(|ui| {
                    ui.set_width((ui.available_width() - PAD).min(680.0).max(200.0));
                    ui.label(
                        RichText::new(tr("Settings"))
                            .font(theme::bold_font(28.0))
                            .color(theme::text()),
                    );
                    ui.add_space(16.0);

                    settings_section(ui, "Account (offline mode)", app, |ui, app| {
                        ui.horizontal(|ui| {
                            ui.add_sized(
                                [260.0, 34.0],
                                egui::TextEdit::singleline(&mut app.account_buf)
                                    .hint_text(tr("3–16 chars: a-z, 0-9, _"))
                .vertical_align(Align::Center)
                .margin(Margin::symmetric(10.0, 8.0)),
                            );
                            if accent_button(ui, tr("Save nickname"), is_valid_username(app.account_buf.trim()))
                                .clicked()
                            {
                                app.save_account();
                            }
                        });
                        ui.label(
                            RichText::new(format!(
                                "Current: {} • UUID {}",
                                app.data.account,
                                crate::model::offline_uuid(&app.data.account)
                            ))
                            .font(theme::mono_font(10.5))
                            .color(theme::dim()),
                        );
                        ui.label(
                            RichText::new("No online sign-in: the launcher uses a local username and an offline UUID.")
                                .font(theme::regular_font(11.0))
                                .color(theme::muted()),
                        );
                    });

                    settings_section(ui, "Java & performance", app, |ui, app| {
                        let mut memory = app.data.memory_mb;
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("Memory")
                                    .font(theme::regular_font(12.5))
                                    .color(theme::text()),
                            );
                            if ui
                                .add(
                                    egui::Slider::new(&mut memory, 1024..=16384)
                                        .step_by(512.0)
                                        .suffix(" MB"),
                                )
                                .changed()
                            {
                                app.data.memory_mb = memory;
                                app.save();
                            }
                        });

                        ui.add_space(8.0);
                        match &app.java {
                            Some(java) => {
                                ui.label(
                                    RichText::new(format!(
                                        "Java {} • {}",
                                        java.major,
                                        java.path.display()
                                    ))
                                    .font(theme::mono_font(10.5))
                                    .color(theme::muted()),
                                );
                            }
                            None => {
                                ui.label(
                                    RichText::new("Java 17+ was not found. Install a JDK/JRE.")
                                        .font(theme::regular_font(12.0))
                                        .color(theme::red()),
                                );
                            }
                        }
                        ui.horizontal(|ui| {
                            if ui.button("Rescan Java").clicked() {
                                app.rescan_java();
                            }
                            if let Some(java) = &app.java {
                                if java.major < 21
                                    && app
                                        .data
                                        .instances
                                        .iter()
                                        .any(|i| i.mc.starts_with("1.21"))
                                {
                                    ui.label(
                                        RichText::new("Minecraft 1.21 needs Java 21+")
                                            .font(theme::regular_font(11.0))
                                            .color(theme::yellow()),
                                    );
                                }
                            }
                        });
                    });

                    settings_section(ui, "Data", app, |ui, app| {
                        ui.label(
                            RichText::new(app.paths.root.display().to_string())
                                .font(theme::mono_font(10.5))
                                .color(theme::muted()),
                        );
                        ui.horizontal(|ui| {
                            if ui.button(tr("Open data folder")).clicked() {
                                open_folder(&app.paths.root);
                            }
                            if ui.button(tr("Open instances")).clicked() {
                                open_folder(&app.paths.instances);
                            }
                            if ui.button(tr("Open logs")).clicked() {
                                open_folder(&app.paths.root.join("launcher_logs"));
                            }
                        });
                        ui.label(
                            RichText::new(format!(
                                "{} versions • {} asset objects",
                                app.paths
                                    .versions
                                    .read_dir()
                                    .map(|d| d.flatten().count())
                                    .unwrap_or(0),
                                app.paths
                                    .assets
                                    .join("objects")
                                    .read_dir()
                                    .map(|d| d.flatten().count())
                                    .unwrap_or(0)
                            ))
                            .font(theme::regular_font(11.0))
                            .color(theme::dim()),
                        );
                    });

                    settings_section(ui, "About", app, |ui, _app| {
                        ui.label(
                            RichText::new("Ferrum Launcher")
                                .font(theme::semi_font(16.0))
                                .color(theme::text()),
                        );
                        ui.label(
                            RichText::new(format!(
                                "Version {} • written in Rust with egui/eframe • no WebView, no Electron",
                                env!("CARGO_PKG_VERSION")
                            ))
                            .font(theme::regular_font(11.5))
                            .color(theme::muted()),
                        );
                        ui.label(
                            RichText::new("Minecraft is a trademark of Mojang Studios. Not affiliated.")
                                .font(theme::regular_font(10.5))
                                .color(theme::dim()),
                        );
                    });

                    ui.add_space(24.0);
                });
            });
        });
}

fn settings_section(ui: &mut Ui, title: &str, app: &mut App, add: impl FnOnce(&mut Ui, &mut App)) {
    egui::Frame::none()
        .fill(theme::panel())
        .rounding(Rounding::same(12.0))
        .stroke(Stroke::new(1.0, theme::border_soft()))
        .inner_margin(Margin::same(20.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new(title)
                    .font(theme::semi_font(16.0))
                    .color(theme::text()),
            );
            ui.add_space(10.0);
            add(ui, app);
        });
    ui.add_space(12.0);
}

// ---------------------------------------------------------------------------
// Toasts
// ---------------------------------------------------------------------------

fn catalog_overlay(app: &mut App, ctx: &egui::Context) {
    let Some(catalog) = app.catalog.clone() else {
        return;
    };
    let mut query = catalog.query.clone();
    let mut do_search = false;
    let mut close = false;
    let mut new_type: Option<String> = None;

    modal_overlay(app, ctx, 860.0, 660.0, |ui, app| {
        if modal_header(
            app,
            ui,
            tr("Browse content"),
            Some(HeaderIcon::Vector(Icon::Search)),
        ) {
            close = true;
            return;
        }
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            ui.add_space(24.0);
            for (kind, label) in [
                ("mod", tr("Mods")),
                ("resourcepack", tr("Resource packs")),
                ("shader", tr("Shaders")),
                ("modpack", tr("Modpacks")),
            ] {
                if chip(ui, label, catalog.project_type == kind).clicked() {
                    new_type = Some(kind.to_owned());
                }
            }
        });
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            ui.add_space(24.0);
            let width = (ui.available_width() - 24.0 - 110.0).max(160.0);
            let response = ui.add_sized(
                [width, 36.0],
                egui::TextEdit::singleline(&mut query)
                    .hint_text(tr("Search Modrinth…"))
                    .vertical_align(Align::Center)
                    .margin(Margin::symmetric(10.0, 8.0)),
            );
            if response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                do_search = true;
            }
            if accent_button(ui, tr("Search"), true).clicked() {
                do_search = true;
            }
        });
        ui.add_space(12.0);
        ui.separator();
        ui.add_space(8.0);

        if catalog.loading {
            ui.horizontal(|ui| {
                ui.add_space(24.0);
                let (rect, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
                paint_spinner(
                    ui.painter(),
                    rect,
                    ui.input(|i| i.time) as f32,
                    theme::accent(),
                );
                ui.label(
                    RichText::new(tr("Searching Modrinth…"))
                        .font(theme::regular_font(12.0))
                        .color(theme::muted()),
                );
            });
        } else if let Some(error) = &catalog.error {
            ui.horizontal(|ui| {
                ui.add_space(24.0);
                ui.label(
                    RichText::new(error)
                        .font(theme::regular_font(12.0))
                        .color(theme::red()),
                );
            });
        }

        let installed: HashSet<String> = app
            .data
            .instance(&catalog.instance_id)
            .map(|inst| {
                modrinth::read_entries(&app.paths, inst)
                    .into_iter()
                    .map(|entry| entry.project_id)
                    .collect()
            })
            .unwrap_or_default();

        ScrollArea::vertical()
            .auto_shrink([false, false])
            .max_height(410.0)
            .show(ui, |ui| {
                if catalog.results.is_empty() && !catalog.loading {
                    ui.horizontal(|ui| {
                        ui.add_space(24.0);
                        ui.label(
                            RichText::new(tr("No results. Try a different query or content type."))
                                .font(theme::regular_font(12.0))
                                .color(theme::muted()),
                        );
                    });
                }
                for hit in &catalog.results {
                    catalog_result_card(
                        ui,
                        app,
                        hit,
                        installed.contains(&hit.project_id),
                        app.content_busy.is_some(),
                    );
                }
            });

        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.add_space(24.0);
            let mc = app
                .data
                .instance(&catalog.instance_id)
                .map(|inst| inst.mc.clone())
                .unwrap_or_default();
            ui.label(
                RichText::new(format!(
                    "Installs the latest compatible version for {mc} plus required dependencies."
                ))
                .font(theme::regular_font(10.5))
                .color(theme::dim()),
            );
        });
    });

    if close {
        app.catalog = None;
        return;
    }
    if let Some(kind) = new_type {
        if let Some(catalog) = app.catalog.as_mut() {
            catalog.project_type = kind;
            catalog.results.clear();
            catalog.query = query.clone();
        }
        app.catalog_search();
        return;
    }
    if do_search {
        if let Some(catalog) = app.catalog.as_mut() {
            catalog.query = query;
        }
        app.catalog_search();
    }
}

fn catalog_result_card(
    ui: &mut Ui,
    app: &mut App,
    hit: &crate::modrinth::SearchHit,
    installed: bool,
    busy: bool,
) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(width, 92.0), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, Rounding::same(10.0), theme::card());
    painter.rect_stroke(
        rect,
        Rounding::same(10.0),
        Stroke::new(1.0, theme::border_soft()),
    );
    let icon = Rect::from_min_size(rect.min + vec2(16.0, 22.0), vec2(48.0, 48.0));
    let color = Color32::from_rgb(
        35 + (hit.title.len() as u8 % 30),
        55 + (hit.title.len() as u8 % 40),
        55 + (hit.title.len() as u8 % 35),
    );
    painter.rect_filled(icon, Rounding::same(10.0), color);
    painter.text(
        icon.center(),
        Align2::CENTER_CENTER,
        hit.title
            .chars()
            .next()
            .unwrap_or('?')
            .to_uppercase()
            .to_string(),
        theme::bold_font(22.0),
        theme::text(),
    );
    painter.text(
        pos2(icon.right() + 14.0, rect.top() + 28.0),
        Align2::LEFT_CENTER,
        &hit.title,
        theme::semi_font(14.0),
        theme::text(),
    );
    painter.text(
        pos2(icon.right() + 14.0, rect.top() + 47.0),
        Align2::LEFT_CENTER,
        format!(
            "{}  •  {} {}",
            hit.author,
            format_downloads(hit.downloads),
            tr("downloads")
        ),
        theme::regular_font(10.5),
        theme::muted(),
    );
    let desc = painter.layout(
        hit.description.clone(),
        theme::regular_font(10.5),
        theme::muted(),
        rect.width() - 240.0,
    );
    painter.galley(
        pos2(icon.right() + 14.0, rect.top() + 58.0),
        desc,
        theme::muted(),
    );

    let button = Rect::from_center_size(
        pos2(rect.right() - 78.0, rect.center().y),
        vec2(112.0, 34.0),
    );
    let label = if installed {
        tr("Installed")
    } else {
        tr("Install")
    };
    let response = accent_button_at(
        ui,
        button,
        label,
        !installed && !busy,
        theme::accent(),
        theme::on_accent(),
        Some(("catalog_install", hit.project_id.as_str())),
    );
    if response.clicked() {
        if hit.project_type == "modpack" {
            app.install_modpack(hit.clone());
        } else {
            app.install_catalog_project(hit.clone());
        }
    }
}

fn format_downloads(value: u64) -> String {
    if value >= 1_000_000 {
        format!("{:.1}M", value as f64 / 1_000_000.0)
    } else if value >= 1_000 {
        format!("{:.1}K", value as f64 / 1_000.0)
    } else {
        value.to_string()
    }
}

fn content_toast(app: &mut App, ctx: &egui::Context) {
    let Some(busy) = &app.content_busy else {
        return;
    };
    egui::Area::new(Id::new("content_toast"))
        .anchor(Align2::RIGHT_BOTTOM, vec2(-16.0, -16.0))
        .order(egui::Order::Foreground)
        .interactable(false)
        .show(ctx, |ui| {
            ui.set_width(300.0);
            egui::Frame::none()
                .fill(theme::panel())
                .stroke(Stroke::new(1.0, theme::border()))
                .rounding(Rounding::same(12.0))
                .inner_margin(Margin::same(14.0))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let (rect, _) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::hover());
                        if busy.done {
                            paint_icon(
                                ui.painter(),
                                rect.shrink(2.0),
                                if busy.error.is_some() {
                                    Icon::Close
                                } else {
                                    Icon::Check
                                },
                                if busy.error.is_some() {
                                    theme::red()
                                } else {
                                    theme::accent()
                                },
                                1.8,
                            );
                        } else {
                            paint_spinner(
                                ui.painter(),
                                rect,
                                ui.input(|i| i.time) as f32,
                                theme::accent(),
                            );
                        }
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(&busy.title)
                                .font(theme::semi_font(12.5))
                                .color(if busy.error.is_some() {
                                    theme::red()
                                } else {
                                    theme::text()
                                }),
                        );
                    });
                });
        });
}

fn install_toast(app: &mut App, ctx: &egui::Context) {
    let Some(install) = app
        .installs
        .iter()
        .find(|install| !install.done && install.error.is_none())
        .or_else(|| app.installs.iter().find(|install| install.error.is_some()))
        .or_else(|| app.installs.first())
    else {
        return;
    };
    let close_id = install.instance_id.clone();
    let extra = app.installs.len().saturating_sub(1);
    let mut close = false;
    egui::Area::new(Id::new("install_toast"))
        .anchor(Align2::RIGHT_TOP, vec2(-16.0, 60.0))
        .order(egui::Order::Foreground)
        .interactable(true)
        .show(ctx, |ui| {
            ui.set_width(320.0);
            egui::Frame::none()
                .fill(theme::panel())
                .stroke(Stroke::new(1.0, theme::border()))
                .rounding(Rounding::same(12.0))
                .inner_margin(Margin::same(14.0))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let (thumb, _) = ui.allocate_exact_size(vec2(38.0, 38.0), Sense::hover());
                        paint_thumb(ui.painter(), thumb, seed(&install.instance_id));
                        ui.add_space(4.0);
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new(&install.instance_name)
                                    .font(theme::semi_font(13.5))
                                    .color(theme::text()),
                            );
                            let status = if let Some(error) = &install.error {
                                let _ = error;
                                "Installation failed".to_owned()
                            } else if install.done {
                                tr("Installed").to_owned()
                            } else {
                                format!(
                                    "{} • {:.0}s",
                                    install.phase,
                                    install.started.elapsed().as_secs_f32()
                                )
                            };
                            ui.label(RichText::new(status).font(theme::regular_font(11.0)).color(
                                if install.error.is_some() {
                                    theme::red()
                                } else if install.done {
                                    theme::accent()
                                } else {
                                    theme::muted()
                                },
                            ));
                        });
                        ui.with_layout(Layout::right_to_left(Align::TOP), |ui| {
                            if install.error.is_some() || install.done {
                                let (rect, resp) =
                                    ui.allocate_exact_size(vec2(22.0, 22.0), Sense::click());
                                if resp.hovered() {
                                    ui.painter().rect_filled(
                                        rect,
                                        Rounding::same(6.0),
                                        theme::card_hover(),
                                    );
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                }
                                paint_icon(
                                    ui.painter(),
                                    rect.shrink(6.0),
                                    Icon::Close,
                                    theme::muted(),
                                    1.5,
                                );
                                if resp.clicked() {
                                    close = true;
                                }
                            } else {
                                let (rect, _) =
                                    ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
                                let t = ui.input(|i| i.time) as f32;
                                paint_spinner(ui.painter(), rect, t, theme::accent());
                            }
                        });
                    });

                    if let Some(error) = &install.error {
                        ui.add_space(8.0);
                        let short: String = error.lines().take(5).collect::<Vec<_>>().join("\n");
                        ui.label(
                            RichText::new(short)
                                .font(theme::mono_font(10.5))
                                .color(theme::red()),
                        );
                    } else {
                        ui.add_space(9.0);
                        let frac = if install.done {
                            1.0
                        } else {
                            install.progress_fraction()
                        };
                        progress_bar(
                            ui,
                            frac,
                            if install.done {
                                theme::accent()
                            } else {
                                theme::accent()
                            },
                        );
                        if install.total > 0 {
                            ui.add_space(5.0);
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(if install.done {
                                        install.phase.clone()
                                    } else {
                                        tr("Downloading Minecraft").to_owned()
                                    })
                                    .font(theme::regular_font(10.5))
                                    .color(theme::muted()),
                                );
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.label(
                                        RichText::new(crate::mc::format_progress(
                                            install.current.min(install.total),
                                            install.total,
                                        ))
                                        .font(theme::mono_font(10.5))
                                        .color(theme::muted()),
                                    );
                                });
                            });
                        }
                    }
                    if extra > 0 {
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(format!("{}: {extra}", tr("More installations")))
                                .font(theme::regular_font(10.0))
                                .color(theme::dim()),
                        );
                    }
                });
        });
    if close {
        app.dismiss_install(&close_id);
    }
}

fn notice_toast(app: &mut App, ctx: &egui::Context) {
    let Some(notice) = &app.notice else {
        return;
    };
    egui::Area::new(Id::new("notice_toast"))
        .anchor(Align2::CENTER_BOTTOM, vec2(0.0, -18.0))
        .order(egui::Order::Foreground)
        .interactable(false)
        .show(ctx, |ui| {
            egui::Frame::none()
                .fill(theme::panel())
                .stroke(Stroke::new(
                    1.0,
                    if notice.error {
                        theme::red()
                    } else {
                        theme::border()
                    },
                ))
                .rounding(Rounding::same(10.0))
                .inner_margin(Margin::symmetric(14.0, 9.0))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(&notice.text)
                            .font(theme::regular_font(12.5))
                            .color(if notice.error {
                                theme::red()
                            } else {
                                theme::text()
                            }),
                    );
                });
        });
}

// ---------------------------------------------------------------------------
// Widgets & painting helpers
// ---------------------------------------------------------------------------

fn accent_button(ui: &mut Ui, label: &str, enabled: bool) -> Response {
    let width = ui
        .fonts(|f| f.layout_no_wrap(label.to_owned(), theme::semi_font(12.5), theme::on_accent()))
        .size()
        .x
        + 34.0;
    let (rect, _) = ui.allocate_exact_size(vec2(width.max(80.0), 34.0), Sense::hover());
    let resp = ui.interact(
        rect,
        Id::new(("accent_btn", label, rect.min.x as i32, rect.min.y as i32)),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let fill = if !enabled {
        theme::card_active()
    } else if resp.hovered() {
        theme::accent_hover()
    } else {
        theme::accent()
    };
    ui.painter().rect_filled(rect, Rounding::same(8.0), fill);
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        theme::semi_font(12.5),
        if enabled {
            theme::on_accent()
        } else {
            theme::muted()
        },
    );
    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

fn accent_button_at(
    ui: &mut Ui,
    rect: Rect,
    label: &str,
    enabled: bool,
    fill: Color32,
    fg: Color32,
    salt: Option<(&str, &str)>,
) -> Response {
    let id = if let Some((a, b)) = salt {
        Id::new((a, b, rect.min.x as i32, rect.min.y as i32))
    } else {
        Id::new(("accent_at", label, rect.min.x as i32, rect.min.y as i32))
    };
    let resp = ui.interact(
        rect,
        id,
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let actual_fill = if !enabled {
        theme::card_active()
    } else if resp.hovered() {
        if fill == theme::accent() {
            theme::accent_hover()
        } else if fill == theme::red() {
            Color32::from_rgb(255, 120, 120)
        } else {
            fill
        }
    } else {
        fill
    };
    ui.painter()
        .rect_filled(rect, Rounding::same(9.0), actual_fill);
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        theme::semi_font(13.0),
        if enabled { fg } else { theme::muted() },
    );
    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

fn switch_at(ui: &mut Ui, rect: Rect, on: bool, salt: (&str, &str)) -> Response {
    let resp = ui.interact(rect, Id::new(("switch", salt.0, salt.1)), Sense::click());
    let bg = if on {
        theme::accent()
    } else {
        Color32::from_rgb(58, 58, 66)
    };
    ui.painter()
        .rect_filled(rect, Rounding::same(rect.height() / 2.0), bg);
    let cx = if on {
        rect.right() - rect.height() / 2.0
    } else {
        rect.left() + rect.height() / 2.0
    };
    ui.painter().circle_filled(
        pos2(cx, rect.center().y),
        rect.height() / 2.0 - 2.0,
        Color32::WHITE,
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

fn content_switch_at(ui: &mut Ui, rect: Rect, on: bool, salt: (&str, &str)) -> Response {
    let resp = ui.interact(
        rect,
        Id::new(("content_switch", salt.0, salt.1)),
        Sense::click(),
    );
    let bg = if on { theme::accent() } else { ASTRAL_CONTROL };
    ui.painter()
        .rect_filled(rect, Rounding::same(rect.height() / 2.0), bg);
    ui.painter().rect_stroke(
        rect,
        Rounding::same(rect.height() / 2.0),
        Stroke::new(1.0, ASTRAL_SURFACE_5),
    );
    let knob = rect.height() / 2.0 - 3.0;
    let cx = if on {
        rect.right() - rect.height() / 2.0
    } else {
        rect.left() + rect.height() / 2.0
    };
    ui.painter().circle_filled(
        pos2(cx, rect.center().y),
        knob,
        if on { theme::on_accent() } else { ASTRAL_ICON },
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

fn progress_bar(ui: &mut Ui, fraction: f32, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 6.0), Sense::hover());
    ui.painter()
        .rect_filled(rect, Rounding::same(3.0), theme::card_active());
    if fraction > 0.0 {
        let filled = Rect::from_min_size(
            rect.min,
            vec2(rect.width() * fraction.clamp(0.0, 1.0), rect.height()),
        );
        ui.painter().rect_filled(filled, Rounding::same(3.0), color);
    }
}

fn paint_spinner(painter: &egui::Painter, rect: Rect, time: f32, color: Color32) {
    let center = rect.center();
    let radius = rect.width().min(rect.height()) / 2.0 - 2.0;
    for i in 0..8 {
        let a = time * 3.0 + i as f32 * std::f32::consts::TAU / 8.0;
        let p1 = center + vec2(a.cos(), a.sin()) * (radius - 4.0);
        let p2 = center + vec2(a.cos(), a.sin()) * radius;
        let alpha = ((i as f32 / 8.0) * 255.0) as u8;
        painter.line_segment(
            [p1, p2],
            Stroke::new(2.0, color.gamma_multiply(alpha as f32 / 255.0)),
        );
    }
}

// ---------------------------------------------------------------------------
// Icons
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
enum Icon {
    Home,
    Compass,
    Layers,
    Grid,
    Library,
    Plus,
    Search,
    Back,
    Forward,
    Close,
    ChevronDown,
    ChevronRight,
    Minimize,
    Maximize,
    Restore,
    Folder,
    File,
    Share,
    Cube,
    Box,
    Import,
    Check,
    Upload,
    Shield,
    Cup,
    Sliders,
    Archive,
    Globe,
    Palette,
    Download,
    Heart,
    Clock,
    Monitor,
    Refresh,
    Trash,
    Terminal,
    Server,
}

fn paint_icon(painter: &egui::Painter, rect: Rect, icon: Icon, color: Color32, thickness: f32) {
    let c = rect.center();
    let s = rect.width().min(rect.height());
    let r = s * 0.5;
    let stroke = Stroke::new(thickness, color);

    match icon {
        Icon::Home => {
            let pts = vec![
                c + vec2(-r, -r * 0.12),
                c + vec2(0.0, -r),
                c + vec2(r, -r * 0.12),
            ];
            painter.add(Shape::line(pts, stroke));
            painter.line_segment(
                [
                    c + vec2(-r * 0.72, -r * 0.05),
                    c + vec2(-r * 0.72, r * 0.86),
                ],
                stroke,
            );
            painter.line_segment(
                [c + vec2(r * 0.72, -r * 0.05), c + vec2(r * 0.72, r * 0.86)],
                stroke,
            );
            painter.line_segment(
                [c + vec2(-r * 0.72, r * 0.86), c + vec2(r * 0.72, r * 0.86)],
                stroke,
            );
            painter.rect_stroke(
                Rect::from_center_size(c + vec2(0.0, r * 0.45), vec2(r * 0.5, r * 0.82)),
                Rounding::same(2.0),
                stroke,
            );
        }
        Icon::Compass => {
            painter.circle_stroke(c, r * 0.9, stroke);
            painter.add(Shape::line(
                vec![
                    c + vec2(0.0, -r * 0.45),
                    c + vec2(r * 0.28, 0.0),
                    c + vec2(0.0, r * 0.45),
                    c + vec2(-r * 0.28, 0.0),
                    c + vec2(0.0, -r * 0.45),
                ],
                stroke,
            ));
            painter.circle_filled(c, r * 0.1, color);
        }
        Icon::Layers => {
            for i in 0..3 {
                let y = c.y - r * 0.55 + i as f32 * r * 0.55;
                painter.add(Shape::line(
                    vec![
                        pos2(c.x - r * 0.85, y),
                        pos2(c.x, y - r * 0.32),
                        pos2(c.x + r * 0.85, y),
                        pos2(c.x, y + r * 0.32),
                        pos2(c.x - r * 0.85, y),
                    ],
                    stroke,
                ));
            }
        }
        Icon::Grid => {
            let w = r * 0.72;
            for dx in [-1.0f32, 1.0] {
                for dy in [-1.0f32, 1.0] {
                    let center = c + vec2(dx * (w / 2.0 + r * 0.16), dy * (w / 2.0 + r * 0.16));
                    painter.rect_stroke(
                        Rect::from_center_size(center, vec2(w, w)),
                        Rounding::same(2.0),
                        stroke,
                    );
                }
            }
        }
        Icon::Library => {
            let heights = [0.7, 1.0, 0.55, 0.85];
            let bar_width = s * 0.12;
            for (index, height) in heights.iter().enumerate() {
                let x = c.x + (index as f32 - 1.5) * s * 0.22;
                painter.rect_filled(
                    Rect::from_center_size(pos2(x, c.y), vec2(bar_width, s * 0.5 * height)),
                    Rounding::same(bar_width * 0.5),
                    color,
                );
            }
        }
        Icon::ChevronRight => {
            painter.add(Shape::line(
                vec![
                    c + vec2(-r * 0.35, -r * 0.6),
                    c + vec2(r * 0.35, 0.0),
                    c + vec2(-r * 0.35, r * 0.6),
                ],
                stroke,
            ));
        }
        Icon::Minimize => {
            painter.line_segment([c + vec2(-r * 0.6, 0.0), c + vec2(r * 0.6, 0.0)], stroke);
        }
        Icon::Maximize => {
            painter.rect_stroke(
                Rect::from_center_size(c, vec2(s * 0.55, s * 0.55)),
                Rounding::ZERO,
                stroke,
            );
        }
        Icon::Restore => {
            painter.rect_stroke(
                Rect::from_min_size(c + vec2(-r * 0.55, -r * 0.35), vec2(s * 0.42, s * 0.42)),
                Rounding::ZERO,
                stroke,
            );
            painter.rect_stroke(
                Rect::from_min_size(c + vec2(-r * 0.15, -r * 0.55), vec2(s * 0.42, s * 0.42)),
                Rounding::ZERO,
                stroke,
            );
        }
        Icon::Plus => {
            painter.line_segment([c + vec2(-r, 0.0), c + vec2(r, 0.0)], stroke);
            painter.line_segment([c + vec2(0.0, -r), c + vec2(0.0, r)], stroke);
        }
        Icon::Search => {
            painter.circle_stroke(c - vec2(r * 0.15, r * 0.15), r * 0.62, stroke);
            painter.line_segment(
                [c + vec2(r * 0.35, r * 0.35), c + vec2(r * 0.9, r * 0.9)],
                stroke,
            );
        }
        Icon::Back => {
            painter.add(Shape::line(
                vec![
                    c + vec2(r * 0.35, -r * 0.6),
                    c + vec2(-r * 0.35, 0.0),
                    c + vec2(r * 0.35, r * 0.6),
                ],
                stroke,
            ));
        }
        Icon::Forward => {
            painter.add(Shape::line(
                vec![
                    c + vec2(-r * 0.35, -r * 0.6),
                    c + vec2(r * 0.35, 0.0),
                    c + vec2(-r * 0.35, r * 0.6),
                ],
                stroke,
            ));
        }
        Icon::Close => {
            painter.line_segment(
                [c + vec2(-r * 0.6, -r * 0.6), c + vec2(r * 0.6, r * 0.6)],
                stroke,
            );
            painter.line_segment(
                [c + vec2(r * 0.6, -r * 0.6), c + vec2(-r * 0.6, r * 0.6)],
                stroke,
            );
        }
        Icon::ChevronDown => {
            painter.add(Shape::line(
                vec![
                    c + vec2(-r * 0.55, -r * 0.25),
                    c + vec2(0.0, r * 0.3),
                    c + vec2(r * 0.55, -r * 0.25),
                ],
                stroke,
            ));
        }
        Icon::Folder => {
            let rect = Rect::from_center_size(c, vec2(r * 1.7, r * 1.35));
            let tab_h = rect.height() * 0.22;
            let tab_w = rect.width() * 0.42;
            painter.add(Shape::line(
                vec![
                    pos2(rect.left(), rect.top() + tab_h * 0.9),
                    pos2(rect.left(), rect.top() + tab_h * 0.3),
                    pos2(rect.left() + tab_w, rect.top() + tab_h * 0.3),
                    pos2(rect.left() + tab_w + tab_h * 0.45, rect.top() + tab_h * 0.9),
                    pos2(rect.right(), rect.top() + tab_h * 0.9),
                    pos2(rect.right(), rect.bottom()),
                    pos2(rect.left(), rect.bottom()),
                    pos2(rect.left(), rect.top() + tab_h * 0.9),
                ],
                stroke,
            ));
        }
        Icon::File => {
            let rect = Rect::from_center_size(c, vec2(r * 1.2, r * 1.7));
            painter.rect_stroke(rect, Rounding::same(2.0), stroke);
            for dy in [-0.25f32, 0.15, 0.5] {
                painter.line_segment(
                    [
                        pos2(rect.left() + r * 0.25, c.y + dy * r),
                        pos2(rect.right() - r * 0.25, c.y + dy * r),
                    ],
                    stroke,
                );
            }
        }
        Icon::Share => {
            painter.circle_stroke(c + vec2(-r * 0.65, 0.0), r * 0.28, stroke);
            painter.circle_stroke(c + vec2(r * 0.65, -r * 0.55), r * 0.28, stroke);
            painter.circle_stroke(c + vec2(r * 0.65, r * 0.55), r * 0.28, stroke);
            painter.line_segment(
                [c + vec2(-r * 0.4, -r * 0.1), c + vec2(r * 0.4, -r * 0.45)],
                stroke,
            );
            painter.line_segment(
                [c + vec2(-r * 0.4, r * 0.1), c + vec2(r * 0.4, r * 0.45)],
                stroke,
            );
        }
        Icon::Cube => {
            let top = c + vec2(0.0, -r * 0.62);
            let left = c + vec2(-r * 0.78, -r * 0.2);
            let right = c + vec2(r * 0.78, -r * 0.2);
            let mid = c + vec2(0.0, r * 0.18);
            let bottom_left = c + vec2(-r * 0.78, r * 0.55);
            let bottom_right = c + vec2(r * 0.78, r * 0.55);
            let bottom = c + vec2(0.0, r * 0.92);
            for (a, b) in [
                (top, left),
                (top, right),
                (left, mid),
                (right, mid),
                (mid, top),
                (left, bottom_left),
                (right, bottom_right),
                (mid, bottom),
                (bottom_left, bottom),
                (bottom_right, bottom),
            ] {
                painter.line_segment([a, b], stroke);
            }
        }
        Icon::Box => {
            let rect = Rect::from_center_size(c, vec2(r * 1.55, r * 1.55));
            painter.rect_stroke(rect, Rounding::same(2.0), stroke);
            painter.hline(rect.x_range(), rect.top() + rect.height() * 0.3, stroke);
            painter.line_segment(
                [
                    pos2(rect.center().x, rect.top() + rect.height() * 0.3),
                    pos2(rect.center().x, rect.bottom()),
                ],
                stroke,
            );
        }
        Icon::Import => {
            let base = c + vec2(0.0, r * 0.75);
            painter.line_segment(
                [c + vec2(-r * 0.75, r * 0.4), c + vec2(-r * 0.75, r * 0.75)],
                stroke,
            );
            painter.line_segment(
                [c + vec2(r * 0.75, r * 0.4), c + vec2(r * 0.75, r * 0.75)],
                stroke,
            );
            painter.line_segment([c + vec2(-r * 0.75, r * 0.75), base], stroke);
            painter.line_segment([c + vec2(0.0, -r * 0.8), c + vec2(0.0, r * 0.25)], stroke);
            painter.add(Shape::line(
                vec![
                    c + vec2(-r * 0.35, -r * 0.05),
                    c + vec2(0.0, r * 0.28),
                    c + vec2(r * 0.35, -r * 0.05),
                ],
                stroke,
            ));
        }
        Icon::Check => {
            painter.add(Shape::line(
                vec![
                    c + vec2(-r * 0.7, 0.0),
                    c + vec2(-r * 0.15, r * 0.55),
                    c + vec2(r * 0.75, -r * 0.55),
                ],
                stroke,
            ));
        }
        Icon::Upload => {
            painter.line_segment(
                [c + vec2(-r * 0.75, r * 0.4), c + vec2(-r * 0.75, r * 0.75)],
                stroke,
            );
            painter.line_segment(
                [c + vec2(r * 0.75, r * 0.4), c + vec2(r * 0.75, r * 0.75)],
                stroke,
            );
            painter.line_segment(
                [c + vec2(-r * 0.75, r * 0.75), c + vec2(r * 0.75, r * 0.75)],
                stroke,
            );
            painter.line_segment([c + vec2(0.0, r * 0.32), c + vec2(0.0, -r * 0.7)], stroke);
            painter.add(Shape::line(
                vec![
                    c + vec2(-r * 0.35, -r * 0.35),
                    c + vec2(0.0, -r * 0.72),
                    c + vec2(r * 0.35, -r * 0.35),
                ],
                stroke,
            ));
        }
        Icon::Shield => {
            let pts = vec![
                c + vec2(-r * 0.7, -r * 0.75),
                c + vec2(r * 0.7, -r * 0.75),
                c + vec2(r * 0.7, r * 0.05),
                c + vec2(0.0, r * 0.85),
                c + vec2(-r * 0.7, r * 0.05),
                c + vec2(-r * 0.7, -r * 0.75),
            ];
            painter.add(Shape::line(pts, stroke));
        }
        Icon::Cup => {
            let cup =
                Rect::from_min_max(c + vec2(-r * 0.55, -r * 0.55), c + vec2(r * 0.35, r * 0.75));
            painter.rect_stroke(cup, Rounding::same(3.0), stroke);
            painter.circle_stroke(c + vec2(r * 0.5, r * 0.05), r * 0.3, stroke);
            painter.line_segment(
                [c + vec2(-r * 0.7, r * 0.85), c + vec2(r * 0.5, r * 0.85)],
                stroke,
            );
        }
        Icon::Sliders => {
            for (i, offset) in [-0.55f32, 0.0, 0.55].iter().enumerate() {
                let y = c.y + offset * r;
                painter.line_segment([pos2(c.x - r * 0.85, y), pos2(c.x + r * 0.85, y)], stroke);
                let x = c.x + if i == 1 { r * 0.35 } else { -r * 0.35 };
                painter.circle_filled(pos2(x, y), r * 0.16, color);
            }
        }
        Icon::Archive => {
            let rect = Rect::from_center_size(c, vec2(r * 1.5, r * 1.4));
            painter.rect_stroke(rect, Rounding::same(2.0), stroke);
            painter.line_segment(
                [
                    pos2(rect.left(), rect.top() + rect.height() * 0.3),
                    pos2(rect.right(), rect.top() + rect.height() * 0.3),
                ],
                stroke,
            );
            painter.rect_filled(
                Rect::from_center_size(
                    pos2(rect.center().x, rect.top() + rect.height() * 0.3),
                    vec2(r * 0.4, r * 0.18),
                ),
                Rounding::same(2.0),
                color,
            );
        }
        Icon::Globe => {
            painter.circle_stroke(c, r * 0.9, stroke);
            painter.line_segment([c + vec2(-r * 0.9, 0.0), c + vec2(r * 0.9, 0.0)], stroke);
            let meridian: Vec<egui::Pos2> = (0..=24)
                .map(|i| {
                    let a = i as f32 * std::f32::consts::TAU / 24.0;
                    c + vec2(a.sin() * r * 0.42, -a.cos() * r * 0.88)
                })
                .collect();
            painter.add(Shape::line(meridian, stroke));
        }
        Icon::Palette => {
            painter.circle_stroke(c, r * 0.9, stroke);
            painter.circle_filled(c + vec2(-r * 0.35, -r * 0.2), r * 0.13, color);
            painter.circle_filled(c + vec2(r * 0.15, -r * 0.45), r * 0.13, color);
            painter.circle_filled(c + vec2(r * 0.45, r * 0.05), r * 0.13, color);
            painter.circle_filled(c + vec2(0.0, r * 0.35), r * 0.13, color);
        }
        Icon::Download => {
            painter.line_segment(
                [c + vec2(-r * 0.75, r * 0.4), c + vec2(-r * 0.75, r * 0.75)],
                stroke,
            );
            painter.line_segment(
                [c + vec2(r * 0.75, r * 0.4), c + vec2(r * 0.75, r * 0.75)],
                stroke,
            );
            painter.line_segment(
                [c + vec2(-r * 0.75, r * 0.75), c + vec2(r * 0.75, r * 0.75)],
                stroke,
            );
            painter.line_segment([c + vec2(0.0, -r * 0.8), c + vec2(0.0, r * 0.25)], stroke);
            painter.add(Shape::line(
                vec![
                    c + vec2(-r * 0.35, -r * 0.1),
                    c + vec2(0.0, r * 0.3),
                    c + vec2(r * 0.35, -r * 0.1),
                ],
                stroke,
            ));
        }
        Icon::Heart => {
            let mut points = Vec::with_capacity(41);
            for step in 0..=40 {
                let t = step as f32 / 40.0 * std::f32::consts::TAU;
                let x = 16.0 * t.sin().powi(3);
                let y = 13.0 * t.cos()
                    - 5.0 * (2.0 * t).cos()
                    - 2.0 * (3.0 * t).cos()
                    - (4.0 * t).cos();
                points.push(pos2(c.x + x / 16.0 * r * 0.85, c.y - y / 17.0 * r * 0.8));
            }
            painter.add(Shape::line(points, stroke));
        }
        Icon::Clock => {
            painter.circle_stroke(c, r * 0.82, stroke);
            painter.line_segment([c, c + vec2(0.0, -r * 0.5)], stroke);
            painter.line_segment([c, c + vec2(r * 0.36, r * 0.16)], stroke);
        }
        Icon::Monitor => {
            let screen = Rect::from_center_size(c + vec2(0.0, -r * 0.16), vec2(r * 1.5, r * 1.02));
            painter.rect_stroke(screen, Rounding::same(2.0), stroke);
            painter.line_segment(
                [pos2(c.x, screen.bottom()), c + vec2(0.0, r * 0.56)],
                stroke,
            );
            painter.line_segment(
                [c + vec2(-r * 0.36, r * 0.62), c + vec2(r * 0.36, r * 0.62)],
                stroke,
            );
        }
        Icon::Refresh => {
            painter.line_segment(
                [c + vec2(-r * 0.75, -r * 0.32), c + vec2(r * 0.6, -r * 0.32)],
                stroke,
            );
            painter.add(Shape::line(
                vec![
                    c + vec2(r * 0.25, -r * 0.62),
                    c + vec2(r * 0.62, -r * 0.32),
                    c + vec2(r * 0.25, -r * 0.02),
                ],
                stroke,
            ));
            painter.line_segment(
                [c + vec2(r * 0.75, r * 0.32), c + vec2(-r * 0.6, r * 0.32)],
                stroke,
            );
            painter.add(Shape::line(
                vec![
                    c + vec2(-r * 0.25, r * 0.62),
                    c + vec2(-r * 0.62, r * 0.32),
                    c + vec2(-r * 0.25, r * 0.02),
                ],
                stroke,
            ));
        }
        Icon::Trash => {
            painter.line_segment(
                [
                    c + vec2(-r * 0.72, -r * 0.55),
                    c + vec2(r * 0.72, -r * 0.55),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    c + vec2(-r * 0.28, -r * 0.78),
                    c + vec2(r * 0.28, -r * 0.78),
                ],
                stroke,
            );
            painter.line_segment(
                [c + vec2(-r * 0.5, -r * 0.55), c + vec2(-r * 0.38, r * 0.78)],
                stroke,
            );
            painter.line_segment(
                [c + vec2(r * 0.5, -r * 0.55), c + vec2(r * 0.38, r * 0.78)],
                stroke,
            );
            painter.line_segment(
                [c + vec2(-r * 0.38, r * 0.78), c + vec2(r * 0.38, r * 0.78)],
                stroke,
            );
            painter.line_segment(
                [c + vec2(-r * 0.12, -r * 0.3), c + vec2(-r * 0.08, r * 0.5)],
                stroke,
            );
            painter.line_segment(
                [c + vec2(r * 0.12, -r * 0.3), c + vec2(r * 0.08, r * 0.5)],
                stroke,
            );
        }
        Icon::Terminal => {
            let rect = Rect::from_center_size(c, vec2(r * 1.7, r * 1.5));
            painter.rect_stroke(rect, Rounding::same(2.5), stroke);
            let x = rect.left() + r * 0.32;
            let y = c.y - r * 0.22;
            painter.add(Shape::line(
                vec![pos2(x, y), pos2(x + r * 0.3, c.y), pos2(x, y + r * 0.44)],
                stroke,
            ));
            painter.line_segment(
                [
                    pos2(rect.left() + r * 0.82, rect.bottom() - r * 0.3),
                    pos2(rect.right() - r * 0.3, rect.bottom() - r * 0.3),
                ],
                stroke,
            );
        }
        Icon::Server => {
            for i in 0..2 {
                let rect = Rect::from_center_size(
                    c + vec2(0.0, (i as f32 - 0.5) * r * 0.85),
                    vec2(r * 1.6, r * 0.58),
                );
                painter.rect_stroke(rect, Rounding::same(2.0), stroke);
                painter.circle_filled(
                    pos2(rect.left() + r * 0.28, rect.center().y),
                    r * 0.07,
                    color,
                );
            }
        }
    }
}

fn paint_logo(painter: &egui::Painter, rect: Rect) {
    let center = rect.center();
    let radius = rect.width() * 0.5 - 1.0;
    painter.circle_stroke(center, radius, Stroke::new(2.2, theme::accent()));
    painter.circle_filled(center, radius - 5.0, Color32::from_rgb(18, 34, 26));
    painter.text(
        center,
        Align2::CENTER_CENTER,
        "F",
        theme::bold_font(rect.width() * 0.5),
        ASTRAL_WHITE,
    );
}

fn paint_avatar(painter: &egui::Painter, rect: Rect, name: &str) {
    let seed = seed(name);
    painter.rect_filled(rect, Rounding::same(8.0), Color32::from_rgb(28, 32, 42));
    let inset = rect.shrink(rect.width() * 0.12);
    let skin = match seed % 4 {
        0 => Color32::from_rgb(241, 194, 152),
        1 => Color32::from_rgb(214, 160, 112),
        2 => Color32::from_rgb(160, 106, 72),
        _ => Color32::from_rgb(120, 78, 54),
    };
    let hair = match (seed >> 8) % 4 {
        0 => Color32::from_rgb(40, 28, 22),
        1 => Color32::from_rgb(92, 58, 32),
        2 => Color32::from_rgb(205, 175, 92),
        _ => Color32::from_rgb(28, 28, 32),
    };
    painter.rect_filled(
        Rect::from_min_size(inset.min, vec2(inset.width(), inset.height() * 0.28)),
        Rounding::same(2.0),
        hair,
    );
    painter.rect_filled(
        Rect::from_min_size(
            inset.min + vec2(0.0, inset.height() * 0.22),
            vec2(inset.width(), inset.height() * 0.78),
        ),
        Rounding::same(2.0),
        skin,
    );
    let eye_y = inset.top() + inset.height() * 0.52;
    painter.rect_filled(
        Rect::from_min_size(
            pos2(inset.left() + inset.width() * 0.22, eye_y),
            vec2(inset.width() * 0.13, inset.height() * 0.1),
        ),
        Rounding::ZERO,
        Color32::from_rgb(30, 34, 44),
    );
    painter.rect_filled(
        Rect::from_min_size(
            pos2(inset.left() + inset.width() * 0.62, eye_y),
            vec2(inset.width() * 0.13, inset.height() * 0.1),
        ),
        Rounding::ZERO,
        Color32::from_rgb(30, 34, 44),
    );
    painter.rect_stroke(rect, Rounding::same(8.0), Stroke::new(1.0, theme::border()));
}

fn paint_thumb(painter: &egui::Painter, rect: Rect, seed: u64) {
    paint_thumb_rounded(painter, rect, seed, 9.0);
}

fn paint_thumb_rounded(painter: &egui::Painter, rect: Rect, seed: u64, rounding: f32) {
    const PALETTES: [(Color32, Color32); 8] = [
        (
            Color32::from_rgb(44, 128, 82),
            Color32::from_rgb(24, 74, 50),
        ),
        (
            Color32::from_rgb(63, 112, 176),
            Color32::from_rgb(30, 56, 104),
        ),
        (
            Color32::from_rgb(132, 89, 186),
            Color32::from_rgb(70, 43, 112),
        ),
        (
            Color32::from_rgb(198, 118, 55),
            Color32::from_rgb(112, 60, 26),
        ),
        (
            Color32::from_rgb(174, 72, 79),
            Color32::from_rgb(98, 36, 45),
        ),
        (
            Color32::from_rgb(48, 139, 142),
            Color32::from_rgb(22, 78, 84),
        ),
        (
            Color32::from_rgb(96, 105, 124),
            Color32::from_rgb(48, 54, 68),
        ),
        (
            Color32::from_rgb(176, 148, 58),
            Color32::from_rgb(99, 78, 24),
        ),
    ];
    let index = (seed % PALETTES.len() as u64) as usize;
    let (_, bottom) = PALETTES[index];
    painter.rect_filled(rect, Rounding::same(rounding), bottom);

    let art = rect.shrink(rect.width() * 0.16);
    let fg = Color32::from_rgb(245, 247, 250);
    let shade = Color32::from_rgb(24, 28, 34);
    match index {
        0 => {
            // Grass block.
            painter.rect_filled(art, Rounding::same(3.0), Color32::from_rgb(114, 78, 48));
            painter.rect_filled(
                Rect::from_min_size(art.min, vec2(art.width(), art.height() * 0.34)),
                Rounding::same(3.0),
                Color32::from_rgb(86, 158, 71),
            );
            for i in 0..3 {
                let x = art.left() + art.width() * (0.18 + i as f32 * 0.27);
                painter.rect_filled(
                    Rect::from_min_size(
                        pos2(x, art.top() + art.height() * 0.12),
                        vec2(art.width() * 0.1, art.height() * 0.18),
                    ),
                    Rounding::ZERO,
                    Color32::from_rgb(56, 120, 48),
                );
            }
        }
        1 => {
            // Cube outline.
            let c = art.center();
            let r = art.width() * 0.42;
            let top_pt = c + vec2(0.0, -r);
            let left = c + vec2(-r, -r * 0.35);
            let right = c + vec2(r, -r * 0.35);
            let mid = c + vec2(0.0, r * 0.25);
            let bl = c + vec2(-r, r * 0.55);
            let br = c + vec2(r, r * 0.55);
            let bottom = c + vec2(0.0, r * 1.1);
            let stroke = Stroke::new(2.2, fg);
            for (a, b) in [
                (top_pt, left),
                (top_pt, right),
                (left, mid),
                (right, mid),
                (mid, top_pt),
                (left, bl),
                (right, br),
                (mid, bottom),
                (bl, bottom),
                (br, bottom),
            ] {
                painter.line_segment([a, b], stroke);
            }
        }
        2 => {
            // Creeper face.
            painter.rect_filled(art, Rounding::same(3.0), Color32::from_rgb(69, 157, 72));
            let eye = art.width() * 0.18;
            painter.rect_filled(
                Rect::from_min_size(
                    art.min + vec2(art.width() * 0.16, art.height() * 0.24),
                    vec2(eye, eye),
                ),
                Rounding::ZERO,
                shade,
            );
            painter.rect_filled(
                Rect::from_min_size(
                    art.min + vec2(art.width() * 0.66, art.height() * 0.24),
                    vec2(eye, eye),
                ),
                Rounding::ZERO,
                shade,
            );
            painter.rect_filled(
                Rect::from_min_size(
                    art.min + vec2(art.width() * 0.42, art.height() * 0.46),
                    vec2(art.width() * 0.16, art.height() * 0.28),
                ),
                Rounding::ZERO,
                shade,
            );
            painter.rect_filled(
                Rect::from_min_size(
                    art.min + vec2(art.width() * 0.26, art.height() * 0.7),
                    vec2(art.width() * 0.48, art.height() * 0.16),
                ),
                Rounding::ZERO,
                shade,
            );
        }
        3 => {
            // Pickaxe.
            let stroke = Stroke::new(3.0, fg);
            painter.line_segment(
                [
                    art.left_bottom() + vec2(art.width() * 0.16, -art.height() * 0.1),
                    art.right_top() + vec2(-art.width() * 0.2, art.height() * 0.22),
                ],
                stroke,
            );
            painter.add(Shape::line(
                vec![
                    art.left_top() + vec2(art.width() * 0.12, art.height() * 0.24),
                    art.left_top() + vec2(art.width() * 0.36, art.height() * 0.08),
                    art.right_top() + vec2(-art.width() * 0.06, art.height() * 0.34),
                ],
                Stroke::new(3.0, fg),
            ));
        }
        4 => {
            // Spark.
            let c = art.center();
            let r = art.width() * 0.46;
            painter.add(Shape::convex_polygon(
                vec![
                    c + vec2(0.0, -r),
                    c + vec2(r * 0.22, -r * 0.2),
                    c + vec2(r, 0.0),
                    c + vec2(r * 0.22, r * 0.2),
                    c + vec2(0.0, r),
                    c + vec2(-r * 0.22, r * 0.2),
                    c + vec2(-r, 0.0),
                    c + vec2(-r * 0.22, -r * 0.2),
                ],
                fg,
                Stroke::NONE,
            ));
        }
        5 => {
            // Mountain.
            painter.add(Shape::convex_polygon(
                vec![
                    art.left_bottom(),
                    art.left_top() + vec2(art.width() * 0.34, art.height() * 0.3),
                    art.center_top() + vec2(0.0, art.height() * 0.2),
                    art.right_bottom(),
                ],
                Color32::from_rgb(226, 235, 242),
                Stroke::NONE,
            ));
            painter.add(Shape::convex_polygon(
                vec![
                    art.left_top() + vec2(art.width() * 0.28, art.height() * 0.38),
                    art.left_top() + vec2(art.width() * 0.34, art.height() * 0.3),
                    art.center_top() + vec2(0.0, art.height() * 0.2),
                    art.left_top() + vec2(art.width() * 0.42, art.height() * 0.42),
                ],
                Color32::from_white_alpha(160),
                Stroke::NONE,
            ));
        }
        6 => {
            // Diamond.
            painter.add(Shape::convex_polygon(
                vec![
                    art.center_top(),
                    art.right_center(),
                    art.center_bottom(),
                    art.left_center(),
                ],
                Color32::from_rgb(126, 226, 220),
                Stroke::new(2.0, fg),
            ));
            painter.line_segment(
                [art.left_center(), art.right_center()],
                Stroke::new(1.2, Color32::from_white_alpha(110)),
            );
        }
        _ => {
            // Portal ring.
            painter.circle_stroke(art.center(), art.width() * 0.36, Stroke::new(3.0, fg));
            painter.circle_filled(
                art.center(),
                art.width() * 0.2,
                Color32::from_rgb(76, 216, 146),
            );
        }
    }
    painter.rect_stroke(rect, Rounding::same(9.0), Stroke::new(1.0, theme::border()));
}

fn short_path(path: &std::path::Path) -> String {
    let mut parts: Vec<String> = path
        .components()
        .rev()
        .take(3)
        .map(|part| part.as_os_str().to_string_lossy().to_string())
        .collect();
    parts.reverse();
    parts.join("\\")
}

fn instance_seed(inst: &Instance) -> u64 {
    inst.icon_seed.unwrap_or_else(|| seed(&inst.id))
}

fn paint_instance_icon(
    app: &mut App,
    ui: &Ui,
    painter: &egui::Painter,
    rect: Rect,
    inst: &Instance,
) {
    paint_instance_icon_styled(
        app,
        ui,
        painter,
        rect,
        inst,
        9.0,
        Some(theme::border()),
        2.0,
    );
}

fn paint_instance_icon_styled(
    app: &mut App,
    ui: &Ui,
    painter: &egui::Painter,
    rect: Rect,
    inst: &Instance,
    rounding: f32,
    border: Option<Color32>,
    inset: f32,
) {
    if let Some(path) = inst.icon_path.as_ref() {
        if let Some(texture) = app.texture_for(ui.ctx(), path) {
            painter.rect_filled(rect, Rounding::same(rounding), theme::card());
            let image_rect = rect.shrink(inset);
            let image_rounding = (rounding - inset * 0.5).max(0.0);
            egui::Image::new(egui::load::SizedTexture::new(texture, image_rect.size()))
                .rounding(Rounding::same(image_rounding))
                .paint_at(ui, image_rect);
            if let Some(border) = border {
                painter.rect_stroke(rect, Rounding::same(rounding), Stroke::new(1.0, border));
            }
            return;
        }
    }
    paint_thumb_rounded(painter, rect, instance_seed(inst), rounding);
}

fn seed(text: &str) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in text.bytes() {
        hash ^= byte as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

#[cfg(test)]
mod icon_tests {
    use super::*;

    #[test]
    fn svg_icons_render() {
        for icon in [
            SvgIcon::Fabric,
            SvgIcon::Forge,
            SvgIcon::NeoForge,
            SvgIcon::Quilt,
            SvgIcon::Gamepad,
            SvgIcon::FolderOpen,
            SvgIcon::ExternalLink,
            SvgIcon::UserRound,
            SvgIcon::Puzzle,
            SvgIcon::Plus,
            SvgIcon::X,
            SvgIcon::Eraser,
            SvgIcon::ArrowDown,
        ] {
            let source = icon.source().replace("currentColor", "#ffffff");
            let tree = resvg::usvg::Tree::from_str(&source, &resvg::usvg::Options::default())
                .unwrap_or_else(|error| panic!("{icon:?}: {error}"));
            let mut pixmap = resvg::tiny_skia::Pixmap::new(24, 24).unwrap();
            resvg::render(
                &tree,
                resvg::tiny_skia::Transform::identity(),
                &mut pixmap.as_mut(),
            );
            assert!(
                pixmap.data().chunks(4).any(|pixel| pixel[3] > 0),
                "{icon:?} rendered empty"
            );
        }
    }
}
