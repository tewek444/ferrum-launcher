use crate::app::{
    App, ContentFilter, ContentJobPhase, ContentSort, ContentVisibleCache, CreateStep, FileItem,
    FileSort, InstanceSettingsTab, InstanceTab, Page, SettingsTab, ThemeChoice, UpdateStatus,
    VersionMode,
};
use crate::i18n::{self, tr};
use crate::mc;
use crate::mc::JavaInfo;
use crate::model::{
    format_bytes, format_playtime, format_relative, is_valid_username, open_folder,
    DefaultOptionsMode, Instance, InstanceTabs, Loader,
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
const ASTRAL_ROW_HOVER: Color32 = Color32::from_rgb(15, 15, 18);
const ASTRAL_ROW_HOVER_SELECTED: Color32 = Color32::from_rgb(25, 25, 29);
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
    Horizon,
    Gamepad,
    Wifi,
    Clock,
    HardDrive,
    Download,
    CloudDownload,
    CloudUpload,
    Copy,
    Check,
    Pencil,
    ArrowUp,
    Restart,
    FolderOpen,
    ExternalLink,
    UserRound,
    Package,
    Plus,
    X,
    Eraser,
    ArrowDown,
    Chart,
    SortNameAsc,
    SortNameDesc,
    SortNewest,
    SortOldest,
    FlagRu,
    FlagEn,
    FlagZhTw,
    FlagZhCn,
    FlagJa,
    Java,
    Trash,
    More,
    Minus,
}

impl SvgIcon {
    fn key(self) -> &'static str {
        match self {
            SvgIcon::Fabric => "fabric",
            SvgIcon::Forge => "forge",
            SvgIcon::NeoForge => "neoforge",
            SvgIcon::Quilt => "quilt",
            SvgIcon::Horizon => "horizon",
            SvgIcon::Gamepad => "gamepad",
            SvgIcon::Wifi => "wifi",
            SvgIcon::Clock => "clock",
            SvgIcon::HardDrive => "hard-drive",
            SvgIcon::Download => "download",
            SvgIcon::CloudDownload => "cloud-download",
            SvgIcon::CloudUpload => "cloud-upload",
            SvgIcon::Copy => "copy",
            SvgIcon::Check => "check",
            SvgIcon::Pencil => "pencil",
            SvgIcon::ArrowUp => "arrow-up",
            SvgIcon::Restart => "restart",
            SvgIcon::FolderOpen => "folder-open",
            SvgIcon::ExternalLink => "external-link",
            SvgIcon::UserRound => "user-round",
            SvgIcon::Package => "package",
            SvgIcon::Plus => "plus",
            SvgIcon::X => "x",
            SvgIcon::Eraser => "eraser",
            SvgIcon::ArrowDown => "arrow-down",
            SvgIcon::Chart => "chart",
            SvgIcon::SortNameAsc => "sort-name-asc",
            SvgIcon::SortNameDesc => "sort-name-desc",
            SvgIcon::SortNewest => "sort-newest",
            SvgIcon::SortOldest => "sort-oldest",
            SvgIcon::FlagRu => "flag-ru",
            SvgIcon::FlagEn => "flag-en",
            SvgIcon::FlagZhTw => "flag-zh-tw",
            SvgIcon::FlagZhCn => "flag-zh-cn",
            SvgIcon::FlagJa => "flag-ja",
            SvgIcon::Java => "java",
            SvgIcon::Trash => "trash",
            SvgIcon::More => "more",
            SvgIcon::Minus => "minus",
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
            SvgIcon::Horizon => include_str!("assets/icons/ui/horizon.svg"),
            SvgIcon::Gamepad => include_str!("assets/icons/gamepad.svg"),
            SvgIcon::Wifi => include_str!("assets/icons/ui/wifi.svg"),
            SvgIcon::Clock => include_str!("assets/icons/ui/clock.svg"),
            SvgIcon::HardDrive => include_str!("assets/icons/ui/hard-drive.svg"),
            SvgIcon::Download => include_str!("assets/icons/ui/download.svg"),
            SvgIcon::CloudDownload => include_str!("assets/icons/ui/cloud-download.svg"),
            SvgIcon::CloudUpload => include_str!("assets/icons/ui/cloud-upload.svg"),
            SvgIcon::Copy => include_str!("assets/icons/ui/copy.svg"),
            SvgIcon::Check => include_str!("assets/icons/ui/check.svg"),
            SvgIcon::Pencil => include_str!("assets/icons/ui/pencil.svg"),
            SvgIcon::ArrowUp => include_str!("assets/icons/ui/arrow-up.svg"),
            SvgIcon::Restart => include_str!("assets/icons/ui/rotate-cw.svg"),
            SvgIcon::FolderOpen => include_str!("assets/icons/ui/folder-open.svg"),
            SvgIcon::ExternalLink => include_str!("assets/icons/ui/external-link.svg"),
            SvgIcon::UserRound => include_str!("assets/icons/ui/user-round.svg"),
            SvgIcon::Package => include_str!("assets/icons/ui/package.svg"),
            SvgIcon::Plus => include_str!("assets/icons/ui/plus.svg"),
            SvgIcon::X => include_str!("assets/icons/ui/x.svg"),
            SvgIcon::Eraser => include_str!("assets/icons/ui/eraser.svg"),
            SvgIcon::ArrowDown => include_str!("assets/icons/ui/arrow-down.svg"),
            SvgIcon::Chart => include_str!("assets/icons/ui/chart.svg"),
            SvgIcon::SortNameAsc => include_str!("assets/icons/ui/sort-name-asc.svg"),
            SvgIcon::SortNameDesc => include_str!("assets/icons/ui/sort-name-desc.svg"),
            SvgIcon::SortNewest => include_str!("assets/icons/ui/sort-newest.svg"),
            SvgIcon::SortOldest => include_str!("assets/icons/ui/sort-oldest.svg"),
            SvgIcon::FlagRu => include_str!("assets/icons/flags/ru.svg"),
            SvgIcon::FlagEn => include_str!("assets/icons/flags/en.svg"),
            SvgIcon::FlagZhTw => include_str!("assets/icons/flags/zh-tw.svg"),
            SvgIcon::FlagZhCn => include_str!("assets/icons/flags/zh-cn.svg"),
            SvgIcon::FlagJa => include_str!("assets/icons/flags/ja.svg"),
            SvgIcon::Java => include_str!("assets/icons/ui/java.svg"),
            SvgIcon::Trash => include_str!("assets/icons/ui/trash.svg"),
            SvgIcon::More => include_str!("assets/icons/ui/more.svg"),
            SvgIcon::Minus => include_str!("assets/icons/ui/minus.svg"),
        }
    }

    fn mono_source(self) -> &'static str {
        match self {
            SvgIcon::Fabric => include_str!("assets/icons/mono/fabric.svg"),
            SvgIcon::Forge => include_str!("assets/icons/mono/forge.svg"),
            SvgIcon::NeoForge => include_str!("assets/icons/mono/neoforge.svg"),
            SvgIcon::Quilt => include_str!("assets/icons/mono/quilt.svg"),
            SvgIcon::Horizon => include_str!("assets/icons/ui/horizon-mono.svg"),
            SvgIcon::Gamepad => include_str!("assets/icons/gamepad.svg"),
            SvgIcon::Wifi => include_str!("assets/icons/ui/wifi.svg"),
            SvgIcon::Clock => include_str!("assets/icons/ui/clock.svg"),
            SvgIcon::HardDrive => include_str!("assets/icons/ui/hard-drive.svg"),
            SvgIcon::Download => include_str!("assets/icons/ui/download.svg"),
            SvgIcon::CloudDownload => include_str!("assets/icons/ui/cloud-download.svg"),
            SvgIcon::CloudUpload => include_str!("assets/icons/ui/cloud-upload.svg"),
            SvgIcon::Copy => include_str!("assets/icons/ui/copy.svg"),
            SvgIcon::Check => include_str!("assets/icons/ui/check.svg"),
            SvgIcon::Pencil => include_str!("assets/icons/ui/pencil.svg"),
            SvgIcon::ArrowUp => include_str!("assets/icons/ui/arrow-up.svg"),
            SvgIcon::Restart => include_str!("assets/icons/ui/rotate-cw.svg"),
            SvgIcon::FolderOpen => include_str!("assets/icons/ui/folder-open.svg"),
            SvgIcon::ExternalLink => include_str!("assets/icons/ui/external-link.svg"),
            SvgIcon::UserRound => include_str!("assets/icons/ui/user-round.svg"),
            SvgIcon::Package => include_str!("assets/icons/ui/package.svg"),
            SvgIcon::Plus => include_str!("assets/icons/ui/plus.svg"),
            SvgIcon::X => include_str!("assets/icons/ui/x.svg"),
            SvgIcon::Eraser => include_str!("assets/icons/ui/eraser.svg"),
            SvgIcon::ArrowDown => include_str!("assets/icons/ui/arrow-down.svg"),
            SvgIcon::Chart => include_str!("assets/icons/ui/chart.svg"),
            SvgIcon::SortNameAsc => include_str!("assets/icons/ui/sort-name-asc.svg"),
            SvgIcon::SortNameDesc => include_str!("assets/icons/ui/sort-name-desc.svg"),
            SvgIcon::SortNewest => include_str!("assets/icons/ui/sort-newest.svg"),
            SvgIcon::SortOldest => include_str!("assets/icons/ui/sort-oldest.svg"),
            SvgIcon::FlagRu => include_str!("assets/icons/flags/ru.svg"),
            SvgIcon::FlagEn => include_str!("assets/icons/flags/en.svg"),
            SvgIcon::FlagZhTw => include_str!("assets/icons/flags/zh-tw.svg"),
            SvgIcon::FlagZhCn => include_str!("assets/icons/flags/zh-cn.svg"),
            SvgIcon::FlagJa => include_str!("assets/icons/flags/ja.svg"),
            SvgIcon::Java => include_str!("assets/icons/ui/java.svg"),
            SvgIcon::Trash => include_str!("assets/icons/ui/trash.svg"),
            SvgIcon::More => include_str!("assets/icons/ui/more.svg"),
            SvgIcon::Minus => include_str!("assets/icons/ui/minus.svg"),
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
    style.spacing.scroll.floating = true;
    style.spacing.scroll.floating_width = 8.0;
    style.spacing.scroll.floating_allocated_width = 0.0;
    style.spacing.scroll.bar_width = 8.0;
    style.spacing.scroll.handle_min_length = 28.0;
    style.spacing.scroll.bar_inner_margin = 3.0;
    style.spacing.scroll.bar_outer_margin = 2.0;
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

    let project_open = app
        .catalog
        .as_ref()
        .and_then(|catalog| catalog.project.as_ref())
        .is_some();
    if !project_open {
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
    }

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

    if app.page == Page::Instance
        && app.tab == InstanceTab::Content
        && app.catalog.is_none()
        && ctx.input(|i| !i.raw.hovered_files.is_empty())
    {
        if let Some(rect) = app.content_table_rect {
            let painter = ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                Id::new("content_drop_overlay"),
            ));
            painter.rect_filled(
                rect,
                Rounding::same(14.0),
                Color32::from_rgba_unmultiplied(5, 5, 7, 190),
            );
            painter.text(
                rect.center(),
                Align2::CENTER_CENTER,
                tr("Release to add"),
                theme::semi_font(15.0),
                ASTRAL_WHITE,
            );
            ctx.request_repaint();
        }
    }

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
    if app.server_stats_open {
        server_stats_overlay(app, ctx);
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
    if app.drop_confirm.is_some() {
        drop_confirm_overlay(app, ctx);
    }
    if app.screenshot_delete.is_some() {
        screenshot_delete_overlay(app, ctx);
    }
    if app.image_viewer.is_some() {
        image_viewer_overlay(app, ctx);
    }

    // Subtle border between the main area and the right panel.
    if !project_open {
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
    }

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
        ScrollArea::vertical().drag_to_scroll(false)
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
        InstanceTab::Screenshots => tr("Screenshots"),
        InstanceTab::Worlds => tr("Worlds"),
        InstanceTab::Logs => tr("Logs"),
        InstanceTab::Server => tr("Local server"),
    }
}

// ---------------------------------------------------------------------------
// Home
// ---------------------------------------------------------------------------

fn home_page(app: &mut App, ui: &mut Ui) {
    ScrollArea::vertical().drag_to_scroll(false)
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
    ScrollArea::vertical().drag_to_scroll(false)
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
        .unwrap_or(false)
        || app.launching.as_deref() == Some(inst.id.as_str());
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
            theme::stop()
        } else {
            theme::accent()
        },
        if running {
            Color32::BLACK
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
    let content = ui.max_rect();
    ui.add_space(6.0);
    ui.label(
        RichText::new(tr("PLAYING AS"))
            .font(theme::semi_font(10.5))
            .color(theme::muted()),
    );
    ui.add_space(6.0);
    let card = account_card(app, ui);
    let ctx = ui.ctx().clone();
    if app.account_menu {
        let menu = egui::Area::new(Id::new("account_menu_overlay"))
            .order(egui::Order::Foreground)
            .fixed_pos(pos2(card.left(), card.bottom() + 6.0))
            .show(&ctx, |ui| {
                ui.set_width(card.width());
                account_menu(app, ui);
            });
        if ctx.input(|i| i.pointer.any_pressed()) {
            if let Some(pos) = ctx.input(|i| i.pointer.interact_pos()) {
                if !menu.response.rect.contains(pos) && !card.contains(pos) {
                    app.account_menu = false;
                }
            }
        }
    }
    ui.add_space(16.0);
    ui.separator();
    ui.add_space(14.0);
    // Three slots fill the column exactly; the footer is pinned to the same
    // content rect, so both share one width and one bottom edge.
    const FOOTER_H: f32 = 62.0;
    const SLOT_GAP: f32 = 10.0;
    let footer_rect = Rect::from_min_size(
        pos2(content.left(), content.bottom() - FOOTER_H),
        vec2(content.width(), FOOTER_H),
    );
    let slots_top = ui.cursor().top();
    let slots_bottom = footer_rect.top() - 12.0;
    let slot_h =
        ((slots_bottom - slots_top - SLOT_GAP * 2.0) / 3.0).max(20.0);
    for index in 0..3 {
        let top = slots_top + index as f32 * (slot_h + SLOT_GAP);
        let rect = Rect::from_min_size(
            pos2(content.left(), top),
            vec2(content.width(), slot_h),
        );
        placeholder_banner(ui, rect, "Мб ещё что-то");
    }
    update_footer(app, ui, footer_rect, "panel_footer");
}

fn update_status_line(status: &UpdateStatus) -> (String, Color32) {
    match status {
        UpdateStatus::Idle => (tr("Check for updates").to_owned(), theme::muted()),
        UpdateStatus::Checking => (tr("Checking for updates…").to_owned(), theme::muted()),
        UpdateStatus::UpToDate => (tr("No updates").to_owned(), theme::muted()),
        UpdateStatus::Available { version, .. } => (
            format!("{} {}", tr("Update available"), version),
            theme::accent(),
        ),
        UpdateStatus::Failed => (tr("Update check failed").to_owned(), ASTRAL_ORANGE),
    }
}

fn update_button_icon(status: &UpdateStatus) -> (SvgIcon, bool) {
    match status {
        UpdateStatus::Available { .. } => (SvgIcon::Download, true),
        UpdateStatus::Checking => (SvgIcon::Restart, false),
        _ => (SvgIcon::Restart, true),
    }
}

fn update_action(app: &mut App, ctx: &egui::Context) {
    match &app.update_status {
        UpdateStatus::Available { url, .. } => {
            let url = url.clone();
            ctx.open_url(egui::OpenUrl::new_tab(url));
        }
        UpdateStatus::Checking => {}
        _ => app.check_updates(ctx),
    }
}

fn paint_update_button(
    ui: &mut Ui,
    rect: Rect,
    app: &mut App,
    salt: &str,
) -> bool {
    let (icon, enabled) = update_button_icon(&app.update_status);
    let resp = ui.interact(rect, Id::new(("update_check", salt)), Sense::click());
    let hovered = enabled && resp.hovered();
    let available = matches!(app.update_status, UpdateStatus::Available { .. });
    if hovered {
        ui.painter()
            .rect_filled(rect, Rounding::same(8.0), theme::card_hover());
    }
    let fg = if !enabled {
        theme::dim()
    } else if available {
        if hovered {
            theme::accent_hover()
        } else {
            theme::accent()
        }
    } else if hovered {
        theme::text()
    } else {
        theme::muted()
    };
    paint_svg_in_painter(
        app,
        ui.painter(),
        Rect::from_center_size(rect.center(), vec2(18.0, 18.0)),
        icon,
        fg,
    );
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if enabled && resp.clicked() {
        update_action(app, ui.ctx());
        return true;
    }
    false
}

fn paint_fitted_text(
    ui: &Ui,
    painter: &egui::Painter,
    left: f32,
    center_y: f32,
    max_width: f32,
    text: &str,
    font: egui::FontId,
    color: Color32,
) {
    let family = font.family.clone();
    let mut size = font.size;
    let mut galley = ui.fonts(|fonts| {
        fonts.layout_no_wrap(text.to_owned(), egui::FontId::new(size, family.clone()), color)
    });
    while galley.size().x > max_width && size > 8.0 {
        size -= 0.25;
        galley = ui.fonts(|fonts| {
            fonts.layout_no_wrap(text.to_owned(), egui::FontId::new(size, family.clone()), color)
        });
    }
    if galley.size().x > max_width {
        let mut chars: Vec<char> = text.chars().collect();
        while chars.len() > 1 {
            chars.pop();
            let candidate = format!("{}…", chars.iter().collect::<String>());
            let next = ui.fonts(|fonts| {
                fonts.layout_no_wrap(
                    candidate.clone(),
                    egui::FontId::new(size, family.clone()),
                    color,
                )
            });
            if next.size().x <= max_width {
                galley = next;
                break;
            }
        }
    }
    painter.galley(
        pos2(left, center_y - galley.size().y / 2.0),
        galley,
        color,
    );
}

fn update_footer(app: &mut App, ui: &mut Ui, rect: Rect, salt: &str) {
    let painter = ui.painter().clone();
    let logo_size = 34.0;
    let pad_left = 12.0;
    let pad_right = 10.0;
    let gap = 9.0;
    let button_size = 32.0;
    painter.rect_filled(rect, Rounding::same(10.0), theme::card());
    painter.rect_stroke(
        rect,
        Rounding::same(10.0),
        Stroke::new(1.0, theme::border_soft()),
    );
    let logo_rect = Rect::from_center_size(
        pos2(rect.left() + pad_left + logo_size / 2.0, rect.center().y),
        vec2(logo_size, logo_size),
    );
    paint_logo(&painter, logo_rect);

    let button = Rect::from_center_size(
        pos2(
            rect.right() - pad_right - button_size / 2.0,
            rect.center().y,
        ),
        vec2(button_size, button_size),
    );
    let text_left = logo_rect.right() + gap;
    let text_right = button.left() - 8.0;
    let text_clip = Rect::from_min_max(
        pos2(text_left, rect.top()),
        pos2(text_right, rect.bottom()),
    );
    let title = format!("Ferrum Launcher {}", env!("CARGO_PKG_VERSION"));
    let (status_text, status_color) = update_status_line(&app.update_status);
    let text_painter = painter.with_clip_rect(text_clip);
    let max_text_w = (text_right - text_left).max(10.0);
    let line_gap = 10.0;
    paint_fitted_text(
        ui,
        &text_painter,
        text_left,
        rect.center().y - line_gap,
        max_text_w,
        &title,
        theme::semi_font(11.5),
        theme::text(),
    );
    paint_fitted_text(
        ui,
        &text_painter,
        text_left,
        rect.center().y + line_gap,
        max_text_w,
        &status_text,
        theme::regular_font(9.5),
        status_color,
    );
    paint_update_button(ui, button, app, salt);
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
    ScrollArea::vertical().drag_to_scroll(false)
        .id_salt("catalog_filters")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.set_style(normal_style.clone());

            catalog_section_label(ui, tr("Source"));
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 4.0);
                if inst.loader.is_horizon() {
                    let _ = content_filter_chip(ui, "Horizon", true);
                } else {
                    if content_filter_chip(
                        ui,
                        "Modrinth",
                        catalog.source == CatalogSource::Modrinth,
                    )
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
            } else if catalog.source == CatalogSource::Horizon {
                ui.label(
                    RichText::new(tr("No categories"))
                        .font(theme::regular_font(11.0))
                        .color(theme::dim()),
                );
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
        new_source = Some(if inst.loader.is_horizon() {
            CatalogSource::Horizon
        } else {
            CatalogSource::Modrinth
        });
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

fn account_card(app: &mut App, ui: &mut Ui) -> Rect {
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
    rect
}

fn placeholder_banner(ui: &mut Ui, rect: Rect, caption: &str) {
    ui.allocate_rect(rect, Sense::hover());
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

/// Measures the tab strip: returns (font_size, pill padding, pill spacing, content width).
fn tab_bar_layout(
    ui: &Ui,
    items: &[(&str, Option<TabIcon>)],
    max_w: f32,
) -> (f32, f32, f32, f32) {
    let icon_slot = |icon: &Option<TabIcon>| if icon.is_some() { 16.0 + 7.0 } else { 0.0 };
    let mut font_size = 13.0f32;
    let mut pad = 9.0f32;
    let mut spacing = 8.0f32;
    loop {
        let mut total = 0.0f32;
        for (index, (label, icon)) in items.iter().enumerate() {
            let text_w = ui
                .fonts(|f| {
                    f.layout_no_wrap(
                        (*label).to_owned(),
                        theme::semi_font(font_size),
                        ASTRAL_WHITE,
                    )
                })
                .size()
                .x;
            total += icon_slot(icon) + text_w + pad * 2.0;
            if index + 1 < items.len() {
                total += spacing;
            }
        }
        if total <= max_w || font_size <= 9.5 {
            return (font_size, pad, spacing, total);
        }
        font_size -= 0.5;
        pad = (pad - 0.4).max(4.0);
        spacing = (spacing - 0.4).max(3.0);
    }
}

/// Shared tab strip used both by the instance page tabs and by the content
/// catalog type tabs (Mods / Resource packs / Datapacks / Shaders).
fn astral_tab_bar(
    app: &mut App,
    ui: &mut Ui,
    items: &[(&str, Option<TabIcon>)],
    active_index: Option<usize>,
    width_limit: Option<f32>,
) -> Option<usize> {
    let mut clicked = None;
    egui::Frame::none()
        .fill(ASTRAL_HEADER)
        .rounding(Rounding::same(12.0))
        .inner_margin(Margin::symmetric(2.0, 2.0))
        .show(ui, |ui| {
            let max_w = width_limit.unwrap_or_else(|| ui.available_width());
            let (font_size, pad, spacing, _) = tab_bar_layout(ui, items, max_w);
            let icon_slot = |icon: &Option<TabIcon>| if icon.is_some() { 16.0 + 7.0 } else { 0.0 };
            ui.spacing_mut().item_spacing = vec2(spacing, 0.0);
            ui.horizontal(|ui| {
                for (index, (label, icon)) in items.iter().enumerate() {
                    let active = active_index == Some(index);
                    let font = theme::semi_font(font_size);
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
                        .fonts(|f| f.layout_no_wrap((*label).to_owned(), font.clone(), text_color))
                        .size()
                        .x;
                    let slot = icon_slot(icon);
                    let size = vec2(slot + text_w + pad * 2.0, 30.0);
                    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
                    if active {
                        ui.painter()
                            .rect_filled(rect, Rounding::same(9.0), ASTRAL_TAB_ACTIVE);
                    } else if resp.hovered() {
                        ui.painter()
                            .rect_filled(rect, Rounding::same(9.0), ASTRAL_CONTROL);
                    }
                    let mut text_x = rect.left() + pad;
                    if let Some(icon) = icon {
                        let icon_rect = Rect::from_center_size(
                            pos2(rect.left() + pad + 8.0, rect.center().y),
                            vec2(16.0, 16.0),
                        );
                        match icon {
                            TabIcon::Drawn(icon) => {
                                paint_icon(ui.painter(), icon_rect, *icon, icon_color, 1.4)
                            }
                            TabIcon::Svg(icon) => {
                                paint_svg_icon(app, ui, icon_rect, *icon, Some(icon_color))
                            }
                        }
                        text_x += slot;
                    }
                    ui.painter().text(
                        pos2(text_x, rect.center().y),
                        Align2::LEFT_CENTER,
                        *label,
                        font,
                        text_color,
                    );
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if resp.clicked() {
                        clicked = Some(index);
                    }
                }
            });
        });
    clicked
}

fn catalog_type_tab_items() -> Vec<(&'static str, Option<TabIcon>)> {
    [
        ("mod", tr("Mods")),
        ("resourcepack", tr("Resource packs")),
        ("datapack", tr("Datapacks")),
        ("shader", tr("Shaders")),
    ]
    .into_iter()
    .map(|(_, label)| (label, None))
    .collect()
}

/// Outer width of the compact catalog tab panel (content + 2 px margins).
fn catalog_type_tabs_width(ui: &Ui, max_content_w: f32) -> f32 {
    let items = catalog_type_tab_items();
    tab_bar_layout(ui, &items, max_content_w).3 + 4.0
}

fn catalog_type_tabs(
    app: &mut App,
    ui: &mut Ui,
    current: &str,
    width_limit: Option<f32>,
) -> Option<String> {
    let tabs = [
        ("mod", tr("Mods")),
        ("resourcepack", tr("Resource packs")),
        ("datapack", tr("Datapacks")),
        ("shader", tr("Shaders")),
    ];
    let items = catalog_type_tab_items();
    let active = tabs.iter().position(|(kind, _)| *kind == current);
    let clicked = astral_tab_bar(app, ui, &items, active, width_limit)?;
    tabs.get(clicked).map(|(kind, _)| (*kind).to_owned())
}

/// Compact width of the catalog sort button (same metrics as the Content tab
/// sort button: padding 10 + icon 15 + gap 6 + label + gap 6 + chevron 10 + pad 10).
fn catalog_sort_width(ui: &Ui, text: &str) -> f32 {
    let text_w = ui
        .fonts(|f| {
            f.layout_no_wrap(text.to_owned(), theme::semi_font(11.5), theme::text())
                .size()
                .x
        });
    text_w + 57.0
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
    let ru = i18n::lang() == i18n::Lang::Ru;
    let with_suffix = |number: f64, suffix: &str| {
        let text = format!("{number:.1}");
        let text = if ru { text.replace('.', ",") } else { text };
        format!("{text} {suffix}")
    };
    if value >= 1_000_000 {
        with_suffix(value as f64 / 1_000_000.0, if ru { "млн" } else { "M" })
    } else if value >= 1_000 {
        with_suffix(value as f64 / 1_000.0, if ru { "тыс." } else { "k" })
    } else {
        value.to_string()
    }
}

fn paint_installed_badge(ui: &mut Ui, rect: Rect, hovered: bool) {
    let fill = if hovered { ASTRAL_ROW_SELECTED } else { ASTRAL_HEADER };
    ui.painter().rect_filled(rect, Rounding::same(9.0), fill);
    ui.painter().rect_stroke(
        rect,
        Rounding::same(9.0),
        Stroke::new(
            1.0,
            theme::accent().gamma_multiply(if hovered { 0.8 } else { 0.5 }),
        ),
    );
    let label = tr("Installed");
    let galley = ui.fonts(|fonts| {
        fonts.layout_no_wrap(label.to_owned(), theme::semi_font(11.0), theme::accent())
    });
    let total = 12.0 + 6.0 + galley.size().x;
    let start_x = rect.center().x - total / 2.0;
    paint_icon(
        ui.painter(),
        Rect::from_center_size(pos2(start_x + 6.0, rect.center().y), vec2(12.0, 12.0)),
        Icon::Check,
        theme::accent(),
        1.6,
    );
    ui.painter().galley(
        pos2(start_x + 18.0, rect.center().y - galley.size().y / 2.0),
        galley,
        theme::accent(),
    );
}

fn install_action_button(
    ui: &mut Ui,
    rect: Rect,
    phase: Option<ContentJobPhase>,
    salt: (&str, &str),
) -> Response {
    let enabled = phase.is_none();
    let resp = ui.interact(
        rect,
        Id::new((
            "content_install",
            salt.0,
            salt.1,
            rect.min.x as i32,
            rect.min.y as i32,
        )),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    match phase {
        Some(ContentJobPhase::Running) => {
            let time = ui.input(|i| i.time) as f32;
            let pulse = 0.5 + 0.5 * (time * 5.0).sin();
            let fill = blend_color(
                Color32::from_rgb(255, 255, 255),
                0.05 + 0.07 * pulse,
                theme::accent(),
            );
            ui.painter().rect_filled(rect, Rounding::same(9.0), fill);
            let sweep_clip = Rect::from_min_max(
                pos2(rect.left() + 4.0, rect.top() + 4.0),
                pos2(rect.right() - 4.0, rect.bottom() - 4.0),
            );
            let sweep_painter = ui.painter().with_clip_rect(sweep_clip);
            let progress = (time * 0.85).fract();
            let cx = sweep_clip.left() - 14.0
                + progress * (sweep_clip.width() + 28.0);
            for (half_w, alpha) in [(11.0, 0.10), (5.0, 0.18)] {
                let bar = Rect::from_min_max(
                    pos2(cx - half_w, sweep_clip.top()),
                    pos2(cx + half_w, sweep_clip.bottom()),
                );
                sweep_painter.rect_filled(
                    bar,
                    Rounding::same(3.0),
                    Color32::from_white_alpha((alpha * 255.0) as u8),
                );
            }
            ui.painter().text(
                rect.center(),
                Align2::CENTER_CENTER,
                tr("Installing…"),
                theme::semi_font(12.5),
                theme::on_accent(),
            );
            ui.ctx().request_repaint();
        }
        Some(ContentJobPhase::Queued) => {
            ui.painter()
                .rect_filled(rect, Rounding::same(9.0), ASTRAL_CONTROL);
            ui.painter()
                .rect_stroke(rect, Rounding::same(9.0), Stroke::new(1.0, ASTRAL_SURFACE_5));
            ui.painter().text(
                rect.center(),
                Align2::CENTER_CENTER,
                tr("Queued"),
                theme::semi_font(12.5),
                theme::muted(),
            );
        }
        None => {
            let fill = if resp.hovered() {
                theme::accent_hover()
            } else {
                theme::accent()
            };
            ui.painter().rect_filled(rect, Rounding::same(9.0), fill);
            ui.painter().text(
                rect.center(),
                Align2::CENTER_CENTER,
                tr("Install"),
                theme::semi_font(12.5),
                theme::on_accent(),
            );
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
        }
    }
    resp
}

struct SearchFieldOutput {
    changed: bool,
    lost_focus: bool,
    enter: bool,
    icon_clicked: bool,
    clear_clicked: bool,
}

fn search_field_with_clear(
    ui: &mut Ui,
    id_salt: &str,
    text: &mut String,
    hint: &str,
    width: f32,
    height: f32,
) -> SearchFieldOutput {
    let search_rect = Rect::from_min_size(ui.cursor().min, vec2(width, height));
    ui.painter()
        .rect_filled(search_rect, Rounding::same(9.0), ASTRAL_CONTROL);
    let has_query = !text.is_empty();
    let mut response = ui.add_sized(
        [width, height],
        egui::TextEdit::singleline(&mut *text)
            .id_salt(id_salt)
            .frame(false)
            .vertical_align(Align::Center)
            .margin(Margin {
                left: 34.0,
                right: if has_query { 34.0 } else { 12.0 },
                top: 0.0,
                bottom: 0.0,
            })
            .hint_text(hint)
            .font(theme::regular_font(13.0)),
    );
    let search_icon_rect = Rect::from_center_size(
        pos2(search_rect.left() + 17.0, search_rect.center().y),
        vec2(24.0, 24.0),
    );
    let search_icon_resp = ui.interact(
        search_icon_rect,
        Id::new((id_salt, "search_icon")),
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
        response.request_focus();
    }
    let mut clear_clicked = false;
    if has_query {
        let clear_rect = Rect::from_center_size(
            pos2(search_rect.right() - 17.0, search_rect.center().y),
            vec2(22.0, 22.0),
        );
        let clear = ui.interact(
            clear_rect,
            Id::new((id_salt, "clear")),
            Sense::click(),
        );
        if clear.hovered() {
            ui.painter()
                .rect_filled(clear_rect, Rounding::same(6.0), theme::card_hover());
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        paint_icon(
            ui.painter(),
            clear_rect.shrink(5.0),
            Icon::Close,
            if clear.hovered() {
                theme::text()
            } else {
                ASTRAL_ICON
            },
            1.5,
        );
        if clear.clicked() {
            text.clear();
            clear_clicked = true;
        }
        clear.on_hover_text(tr("Clear"));
    }
    let enter = response.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    SearchFieldOutput {
        changed: response.changed() || clear_clicked,
        lost_focus: response.lost_focus(),
        enter,
        icon_clicked: search_icon_resp.clicked(),
        clear_clicked,
    }
}

fn catalog_results_cards(
    app: &mut App,
    ui: &mut Ui,
    inst: &Instance,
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
            .rect_filled(rect, Rounding::same(12.0), ASTRAL_ROW);
        ui.painter().rect_stroke(
            rect,
            Rounding::same(12.0),
            Stroke::new(1.0, ASTRAL_CONTROL),
        );
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            tr("No results. Try a different query or content type."),
            theme::regular_font(12.0),
            theme::muted(),
        );
    }

    let current_loader = crate::modrinth::modrinth_loader(inst.loader).map(str::to_owned);
    for hit in &catalog.results {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 126.0), Sense::hover());
        let painter = ui.painter().clone();
        let is_installed = installed.contains(&hit.project_id);
        let install_rect = Rect::from_center_size(
            pos2(rect.right() - 76.0, rect.top() + 24.0),
            vec2(108.0, 28.0),
        );
        let badge_rect = install_rect;
        let pointer = ui.input(|i| i.pointer.hover_pos());
        let hovered = pointer.map_or(false, |p| {
            rect.contains(p) && (is_installed || !install_rect.contains(p))
        });
        let card_resp = ui.interact(
            rect,
            Id::new(("catalog_open", hit.project_id.as_str())),
            Sense::click(),
        );

        painter.rect_filled(
            rect,
            Rounding::same(12.0),
            if hovered {
                ASTRAL_ROW_HOVER
            } else {
                ASTRAL_ROW
            },
        );
        painter.rect_stroke(
            rect,
            Rounding::same(12.0),
            Stroke::new(1.0, ASTRAL_CONTROL),
        );
        let icon_rect = Rect::from_min_size(rect.min + vec2(14.0, 20.0), vec2(64.0, 64.0));
        paint_catalog_icon(app, ui, &painter, icon_rect, hit, &catalog.icon_paths);

        let text_x = icon_rect.right() + 14.0;
        let text_right = rect.right() - 175.0;
        let text_avail = (text_right - text_x).max(60.0);

        let title_galley = ui.fonts(|fonts| {
            let mut job = egui::text::LayoutJob::default();
            job.wrap.max_width = text_avail;
            job.wrap.max_rows = 1;
            job.wrap.overflow_character = Some('…');
            job.append(
                &hit.title,
                0.0,
                egui::TextFormat {
                    font_id: theme::semi_font(14.5),
                    color: theme::text(),
                    ..Default::default()
                },
            );
            fonts.layout_job(job)
        });
        let title_width = title_galley.size().x;
        painter.galley(
            pos2(
                text_x,
                rect.top() + 22.0 - title_galley.size().y / 2.0,
            ),
            title_galley,
            theme::text(),
        );
        if !hit.author.trim().is_empty() {
            let author_avail = text_avail - title_width - 8.0;
            if author_avail > 16.0 {
                let author_text = format!("{} {}", tr("by"), hit.author);
                let author_galley = ui.fonts(|fonts| {
                    let mut job = egui::text::LayoutJob::default();
                    job.wrap.max_width = author_avail;
                    job.wrap.max_rows = 1;
                    job.wrap.overflow_character = Some('…');
                    job.append(
                        &author_text,
                        0.0,
                        egui::TextFormat {
                            font_id: theme::regular_font(10.5),
                            color: ASTRAL_SECONDARY,
                            ..Default::default()
                        },
                    );
                    fonts.layout_job(job)
                });
                painter.galley(
                    pos2(
                        text_x + title_width + 8.0,
                        rect.top() + 23.0 - author_galley.size().y / 2.0,
                    ),
                    author_galley,
                    ASTRAL_SECONDARY,
                );
            }
        }

        let mut description = egui::text::LayoutJob::default();
        description.wrap.max_width = text_avail;
        description.wrap.max_rows = 2;
        description.wrap.overflow_character = Some('…');
        description.append(
            &hit.description,
            0.0,
            egui::TextFormat {
                font_id: theme::regular_font(11.5),
                color: ASTRAL_SECONDARY,
                ..Default::default()
            },
        );
        let description = ui.fonts(|fonts| fonts.layout_job(description));
        painter.galley(
            pos2(text_x, rect.top() + 38.0),
            description,
            ASTRAL_SECONDARY,
        );

        let stat_font = theme::regular_font(10.5);
        let stat_color = ASTRAL_SECONDARY;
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
        let chip_height = 22.0;
        let chip_y = rect.bottom() - 34.0;
        let chip_center_y = chip_y + chip_height / 2.0;
        let mut chips_right = rect.right() - 16.0;
        if let Some(updated) = crate::model::parse_rfc3339_secs(&hit.date_modified) {
            let text = crate::model::format_relative(updated);
            let width = ui
                .fonts(|f| {
                    f.layout_no_wrap(text.clone(), chip_font.clone(), ASTRAL_TEXT_MUTED)
                })
                .size()
                .x;
            let right = rect.right() - 16.0;
            painter.text(
                pos2(right, chip_center_y),
                Align2::RIGHT_CENTER,
                &text,
                chip_font.clone(),
                ASTRAL_TEXT_MUTED,
            );
            paint_icon(
                &painter,
                Rect::from_center_size(
                    pos2(right - width - 7.0, chip_center_y),
                    vec2(11.0, 11.0),
                ),
                Icon::Clock,
                ASTRAL_TEXT_MUTED,
                1.1,
            );
            chips_right = right - width - 7.0 - 11.0 - 10.0;
        }

        let mut chips: Vec<(String, Option<ChipIcon>, bool)> = Vec::new();
        if hit.client_side == "required" || hit.client_side == "optional" {
            chips.push((
                tr("Client side").to_owned(),
                Some(ChipIcon::Vector(Icon::Monitor)),
                false,
            ));
        }
        if hit.server_side == "required" || hit.server_side == "optional" {
            chips.push((
                tr("Server side").to_owned(),
                Some(ChipIcon::Vector(Icon::Server)),
                false,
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
                .any(|(existing, _, _)| existing.eq_ignore_ascii_case(&label))
            {
                chips.push((label, None, false));
            }
        }
        for slug in &hit.categories {
            let lower = slug.trim().to_lowercase();
            if let Some(icon) = loader_svg(&lower) {
                let label = loader_label(icon);
                if !chips
                    .iter()
                    .any(|(existing, _, _)| existing.as_str() == label)
                {
                    let highlight = current_loader.as_deref() == Some(lower.as_str());
                    chips.push((label.to_owned(), Some(ChipIcon::Loader(icon)), highlight));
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
                false,
            ));
        }

        let mut chip_x = rect.left() + 14.0;
        let total_chips = chips.len();
        for (idx, (label, icon, highlight)) in chips.iter().enumerate() {
            let text_color = if *highlight {
                theme::accent()
            } else {
                ASTRAL_CHIP_TEXT
            };
            let text_width = ui
                .fonts(|f| f.layout_no_wrap(label.clone(), chip_font.clone(), text_color))
                .size()
                .x;
            let icon_space = if icon.is_some() { 17.0 } else { 0.0 };
            let chip_width = text_width + 14.0 + icon_space;
            let chip_rect =
                Rect::from_min_size(pos2(chip_x, chip_y), vec2(chip_width, chip_height));
            if chip_rect.right() > chips_right {
                let remaining = total_chips - idx;
                let more = format!("+{remaining}");
                let more_width = ui
                    .fonts(|f| {
                        f.layout_no_wrap(more.clone(), chip_font.clone(), ASTRAL_TEXT_MUTED)
                    })
                    .size()
                    .x
                    + 14.0;
                let more_rect =
                    Rect::from_min_size(pos2(chip_x, chip_y), vec2(more_width, chip_height));
                if more_rect.right() <= chips_right {
                    painter.rect_filled(more_rect, Rounding::same(8.0), ASTRAL_HEADER);
                    painter.rect_stroke(
                        more_rect,
                        Rounding::same(8.0),
                        Stroke::new(1.0, ASTRAL_CONTROL),
                    );
                    painter.text(
                        more_rect.center(),
                        Align2::CENTER_CENTER,
                        &more,
                        chip_font.clone(),
                        ASTRAL_TEXT_MUTED,
                    );
                }
                break;
            }
            let chip_fill = if *highlight {
                ASTRAL_CHIP_ACTIVE
            } else {
                ASTRAL_HEADER
            };
            painter.rect_filled(chip_rect, Rounding::same(8.0), chip_fill);
            painter.rect_stroke(
                chip_rect,
                Rounding::same(8.0),
                Stroke::new(
                    1.0,
                    if *highlight {
                        theme::accent().gamma_multiply(0.45)
                    } else {
                        ASTRAL_CONTROL
                    },
                ),
            );
            let mut content_x = chip_rect.left() + 7.0;
            if let Some(icon) = icon {
                let icon_rect = Rect::from_center_size(
                    pos2(content_x + 6.0, chip_rect.center().y),
                    vec2(12.0, 12.0),
                );
                match icon {
                    ChipIcon::Loader(icon) => paint_svg_icon(app, ui, icon_rect, *icon, None),
                    ChipIcon::Vector(icon) => {
                        paint_icon(&painter, icon_rect, *icon, text_color, 1.2)
                    }
                }
                content_x += 17.0;
            }
            painter.text(
                pos2(content_x, chip_rect.center().y),
                Align2::LEFT_CENTER,
                label,
                chip_font.clone(),
                text_color,
            );
            chip_x += chip_width + 4.0;
        }

        if is_installed {
            let badge_hover = pointer.map_or(false, |p| badge_rect.contains(p));
            paint_installed_badge(ui, badge_rect, badge_hover);
        } else {
            let phase = app.content_job_phase(&hit.project_id);
            let install = install_action_button(
                ui,
                install_rect,
                phase,
                ("catalog_install", hit.project_id.as_str()),
            );
            if install.clicked() {
                app.install_catalog_project(hit.clone());
            }
        }

        if hovered {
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
        "api and library" => Some("API and Library"),
        "map and information" => Some("Map and Information"),
        "miscellaneous" => Some("Miscellaneous"),
        "cosmetic" => Some("Cosmetic"),
        "player transport" => Some("Player transport"),
        "structures" => Some("Structures"),
        "biomes" => Some("Biomes"),
        "dimensions" => Some("Dimensions"),
        "oredistribution" | "ore distribution" => Some("Ore distribution"),
        "server utility" => Some("Server Utility"),
        "creative" | "creative mode" => Some("Creative"),
        _ => None,
    };
    match key {
        Some(key) => tr(key).to_owned(),
        None => name.to_owned(),
    }
}

fn catalog_tag_label(slug: &str) -> String {
    let lower = slug.trim().to_lowercase();
    if lower.is_empty() {
        return String::new();
    }
    for project_type in ["mod", "resourcepack", "shader", "datapack"] {
        for (candidate, label) in catalog_categories(project_type) {
            if *candidate == lower || candidate.eq_ignore_ascii_case(slug.trim()) {
                return tr(label).to_owned();
            }
        }
    }
    match lower.as_str() {
        "neoforge" | "neo forge" => "NeoForge".to_owned(),
        "fabric" => "Fabric".to_owned(),
        "quilt" => "Quilt".to_owned(),
        "forge" | "minecraft forge" => "Forge".to_owned(),
        _ => {
            let translated = translated_curseforge_category(slug);
            if translated != slug {
                translated
            } else {
                category_title(slug)
            }
        }
    }
}

fn catalog_project_url(hit: &modrinth::SearchHit) -> String {
    if hit.project_id.starts_with("hz:") {
        format!("https://playhorizon.dev/mods/{}", hit.slug)
    } else if hit.project_id.starts_with("cf:") {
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

fn paint_rounded_texture(
    ui: &Ui,
    rect: Rect,
    rounding: f32,
    texture: egui::TextureId,
    tint: Color32,
) {
    egui::Image::new(egui::load::SizedTexture::new(texture, rect.size()))
        .rounding(Rounding::same(rounding))
        .tint(tint)
        .paint_at(ui, rect);
}

fn paint_catalog_icon(
    app: &mut App,
    ui: &Ui,
    painter: &egui::Painter,
    rect: Rect,
    hit: &modrinth::SearchHit,
    icon_paths: &std::collections::HashMap<String, String>,
) {
    paint_catalog_icon_rounding(app, ui, painter, rect, hit, icon_paths, 9.0);
}

fn paint_catalog_icon_rounding(
    app: &mut App,
    ui: &Ui,
    painter: &egui::Painter,
    rect: Rect,
    hit: &modrinth::SearchHit,
    icon_paths: &std::collections::HashMap<String, String>,
    rounding: f32,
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
        painter.rect_filled(rect, Rounding::same(rounding), ASTRAL_HEADER);
        paint_rounded_texture(
            ui,
            rect.shrink(1.0),
            (rounding - 1.0).max(0.0),
            texture,
            Color32::WHITE,
        );
        painter.rect_stroke(
            rect,
            Rounding::same(rounding),
            Stroke::new(1.0, ASTRAL_CONTROL),
        );
        return;
    }
    let seed = seed(&hit.title);
    let color = Color32::from_rgb(
        42 + (seed % 28) as u8,
        70 + (seed % 38) as u8,
        82 + (seed % 34) as u8,
    );
    painter.rect_filled(rect, Rounding::same(rounding), color);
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
    painter.rect_stroke(
        rect,
        Rounding::same(rounding),
        Stroke::new(1.0, ASTRAL_CONTROL),
    );
}

fn catalog_search_row(
    app: &mut App,
    ui: &mut Ui,
    query: &mut String,
    catalog: &crate::app::CatalogState,
    pages: u32,
    id_salt: &str,
    do_search: &mut bool,
    new_page: &mut Option<u32>,
) {
    let pagination_gap = 8.0;
    let pagination_label = if pages > 0 {
        format!("{} / {}", catalog.page + 1, pages)
    } else {
        String::new()
    };
    let pagination_w = if pages > 0 {
        let label_w = ui
            .fonts(|f| {
                f.layout_no_wrap(
                    pagination_label.clone(),
                    theme::regular_font(11.5),
                    theme::muted(),
                )
                .size()
                .x
            });
        28.0 + pagination_gap + label_w + pagination_gap + 28.0
    } else {
        0.0
    };
    // Page content already sits 24 px inside the main frame edge (PAD in
    // instance_page_body), so the search row uses no extra horizontal pad.
    let gap = 5.0;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        let reserved = pagination_w + if pages > 0 { gap } else { 0.0 };
        let search_w = (ui.available_width() - reserved).max(160.0);
        let out = search_field_with_clear(
            ui,
            id_salt,
            query,
            tr("Search content…"),
            search_w,
            34.0,
        );
        if out.clear_clicked {
            if let Some(catalog_mut) = app.catalog.as_mut() {
                catalog_mut.query.clear();
                catalog_mut.page = 0;
                catalog_mut.query_edit_at = None;
            }
            *do_search = true;
        } else if out.changed {
            if let Some(catalog_mut) = app.catalog.as_mut() {
                catalog_mut.query = query.clone();
                catalog_mut.page = 0;
                catalog_mut.query_edit_at = Some(std::time::Instant::now());
            }
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(320));
        }
        if out.enter || out.icon_clicked {
            *do_search = true;
        }
        if out.lost_focus && *query != catalog.query {
            *do_search = true;
        }
        if pages > 0 {
            ui.add_space(gap);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = pagination_gap;
                if catalog_page_button(
                    ui,
                    Icon::Forward,
                    catalog.page + 1 < pages,
                    &format!("{id_salt}_next"),
                )
                .clicked()
                {
                    *new_page = Some(catalog.page + 1);
                }
                ui.label(
                    RichText::new(&pagination_label)
                        .font(theme::regular_font(11.5))
                        .color(theme::muted()),
                );
                if catalog_page_button(
                    ui,
                    Icon::Back,
                    catalog.page > 0,
                    &format!("{id_salt}_prev"),
                )
                .clicked()
                {
                    *new_page = Some(catalog.page - 1);
                }
            });
        }
    });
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
    let mut installed: HashSet<String> = HashSet::new();
    let mut installed_versions: HashSet<String> = HashSet::new();
    for entry in modrinth::read_entries(&app.paths, inst) {
        installed.insert(entry.project_id);
        if !entry.version_id.is_empty() {
            installed_versions.insert(entry.version_id);
        }
    }
    if inst.loader.is_horizon() {
        let dir = app.paths.instance_dir(inst);
        for hit in &catalog.results {
            if let Some(id) = crate::horizon_mods::parse_project_id(&hit.project_id) {
                if crate::horizon_mods::is_project_installed(&dir, id) {
                    installed.insert(hit.project_id.clone());
                }
            }
        }
        if let Some(project) = catalog.project.as_ref() {
            if let Some(id) = crate::horizon_mods::parse_project_id(&project.hit.project_id) {
                if crate::horizon_mods::is_project_installed(&dir, id) {
                    installed.insert(project.hit.project_id.clone());
                }
            }
        }
    }

    if catalog.project.is_none() {
        let (sort_icon, sort_label) = catalog_sort_def(catalog.sort);
        let sort_text = format!("{}: {}", tr("Sort by"), sort_label);
        let back_w = 34.0;
        // The page content is already inset 24 px from both frame edges (PAD).
        // Inside it: Back | 5 | compact tabs (untouched) | 5 | Sort, where Sort
        // stretches to fill the rest so its right edge stays 24 px from the frame.
        let gap = 5.0;
        let avail_w = ui.available_width();
        let min_sort_w = catalog_sort_width(ui, &sort_text);
        let max_tab_content =
            (avail_w - back_w - min_sort_w - gap * 2.0 - 4.0).max(0.0);
        let tab_w = catalog_type_tabs_width(ui, max_tab_content);
        let sort_w = (avail_w - back_w - gap * 2.0 - tab_w).max(min_sort_w);
        let sort_open = app.catalog_sort_open;
        let mut sort_rect = Rect::NOTHING;
        let mut sort_clicked = false;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let (back_rect, back_resp) =
                ui.allocate_exact_size(vec2(back_w, 34.0), Sense::click());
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
            ui.add_space(gap);
            if let Some(kind) =
                catalog_type_tabs(app, ui, &catalog.project_type, Some(max_tab_content))
            {
                new_type = Some(kind);
            }
            ui.add_space(gap);
            let (rect, clicked) =
                astral_sort_button(app, ui, sort_icon, &sort_text, sort_open, Some(sort_w));
            sort_rect = rect;
            sort_clicked = clicked;
        });
        if sort_clicked {
            app.catalog_sort_open = !app.catalog_sort_open;
        }
        if app.catalog_sort_open {
            let sorts = [
                crate::app::CatalogSort::Relevance,
                crate::app::CatalogSort::Downloads,
                crate::app::CatalogSort::Newest,
                crate::app::CatalogSort::Updated,
            ];
            let entries: Vec<(bool, SvgIcon, &str)> = sorts
                .iter()
                .map(|sort| {
                    let (icon, label) = catalog_sort_def(*sort);
                    (catalog.sort == *sort, icon, label)
                })
                .collect();
            let ctx = ui.ctx().clone();
            let (chosen, next_open) = astral_sort_menu(
                app,
                &ctx,
                "catalog_sort_menu",
                &entries,
                sort_rect,
                true,
                204.0,
            );
            app.catalog_sort_open = next_open;
            if let Some(index) = chosen {
                new_sort = Some(sorts[index]);
            }
        }
        // 7 px comes from the vertical item spacing after the row, so 5 px
        // here matches the 12 px gap between the instance tabs and the search
        // row on the Content tab.
        ui.add_space(5.0);

        let pages = if catalog.total_hits > 0 {
            ((catalog.total_hits + 19) / 20).max(1)
        } else {
            0
        };
        catalog_search_row(
            app,
            ui,
            &mut query,
            &catalog,
            pages,
            "catalog_search_top",
            &mut do_search,
            &mut new_page,
        );
        ui.add_space(5.0);

        catalog_results_cards(app, ui, inst, &catalog, &installed);
        if !catalog.results.is_empty() {
            ui.add_space(12.0);
            catalog_search_row(
                app,
                ui,
                &mut query,
                &catalog,
                pages,
                "catalog_search_bottom",
                &mut do_search,
                &mut new_page,
            );
        }
        ui.add_space(24.0);
    } else {
        catalog_project_page(app, ui, inst, &catalog, &installed, &installed_versions);
        return;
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
        app.catalog_sort_open = false;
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

fn project_type_label(project_type: &str) -> String {
    match project_type {
        "resourcepack" => tr("Resource pack").to_owned(),
        "shader" => tr("Shader").to_owned(),
        "datapack" => tr("Datapack").to_owned(),
        "modpack" => tr("Modpack").to_owned(),
        _ => tr("Mod").to_owned(),
    }
}

fn loader_display_name(slug: &str) -> String {
    match loader_svg(slug) {
        Some(icon) => loader_label(icon).to_owned(),
        None => match slug {
            "horizon" => "Horizon".to_owned(),
            other => category_title(other),
        },
    }
}

fn project_loader_slugs(
    hit: &modrinth::SearchHit,
    project: Option<&modrinth::Project>,
    versions: &[modrinth::Version],
) -> Vec<String> {
    let mut loaders: Vec<String> = Vec::new();
    let mut push = |slug: &str, loaders: &mut Vec<String>| {
        let lower = slug.trim().to_lowercase();
        if lower.is_empty() {
            return;
        }
        if (loader_svg(&lower).is_some() || lower == "horizon")
            && !loaders.iter().any(|existing| existing == &lower)
        {
            loaders.push(lower);
        }
    };
    for slug in &hit.categories {
        push(slug, &mut loaders);
    }
    if let Some(project) = project {
        for slug in &project.categories {
            push(slug, &mut loaders);
        }
    }
    if loaders.is_empty() {
        for version in versions {
            for slug in &version.loaders {
                push(slug, &mut loaders);
            }
        }
    }
    loaders
}

fn project_game_versions(
    hit: &modrinth::SearchHit,
    versions: &[modrinth::Version],
) -> Vec<String> {
    let mut list: Vec<String> = Vec::new();
    for version in versions {
        for gv in &version.game_versions {
            if !gv.trim().is_empty() && !list.iter().any(|existing| existing == gv) {
                list.push(gv.clone());
            }
        }
    }
    if list.is_empty() {
        for gv in &hit.versions {
            if !gv.trim().is_empty() && !list.iter().any(|existing| existing == gv) {
                list.push(gv.clone());
            }
        }
    }
    list
}

fn project_category_labels(
    project: Option<&modrinth::Project>,
    hit: &modrinth::SearchHit,
) -> Vec<String> {
    let mut labels: Vec<String> = Vec::new();
    let mut slugs: Vec<String> = Vec::new();
    if let Some(project) = project {
        slugs.extend(project.categories.iter().cloned());
    }
    if slugs.is_empty() {
        slugs.extend(hit.categories.iter().cloned());
    }
    for slug in slugs {
        let lower = slug.trim().to_lowercase();
        if lower.is_empty()
            || lower == "client"
            || lower == "server"
            || lower == "horizon"
            || loader_svg(&lower).is_some()
        {
            continue;
        }
        let label = catalog_tag_label(&slug);
        if !labels.iter().any(|existing| existing == &label) {
            labels.push(label);
        }
    }
    labels
}

fn project_tag_chip(
    app: &mut App,
    ui: &mut Ui,
    label: &str,
    icon: Option<SvgIcon>,
    highlight: bool,
) {
    let color = if highlight {
        theme::accent()
    } else {
        ASTRAL_CHIP_TEXT
    };
    let galley = ui.fonts(|fonts| fonts.layout_no_wrap(label.to_owned(), theme::regular_font(11.0), color));
    let icon_space = if icon.is_some() { 17.0 } else { 0.0 };
    let (rect, _) = ui.allocate_exact_size(
        vec2(galley.size().x + 18.0 + icon_space, 24.0),
        Sense::hover(),
    );
    ui.painter().rect_filled(
        rect,
        Rounding::same(8.0),
        if highlight {
            ASTRAL_CHIP_ACTIVE
        } else {
            ASTRAL_HEADER
        },
    );
    ui.painter().rect_stroke(
        rect,
        Rounding::same(8.0),
        Stroke::new(
            1.0,
            if highlight {
                theme::accent().gamma_multiply(0.45)
            } else {
                ASTRAL_CONTROL
            },
        ),
    );
    let mut x = rect.left() + 9.0;
    if let Some(icon) = icon {
        paint_svg_icon(
            app,
            ui,
            Rect::from_center_size(pos2(x + 6.0, rect.center().y), vec2(12.0, 12.0)),
            icon,
            None,
        );
        x += 17.0;
    }
    ui.painter().galley(
        pos2(x, rect.center().y - galley.size().y / 2.0),
        galley,
        color,
    );
}

fn project_info_row(ui: &mut Ui, label: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(label)
                .font(theme::regular_font(11.5))
                .color(theme::muted()),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(
                RichText::new(value)
                    .font(theme::semi_font(11.5))
                    .color(theme::text()),
            );
        });
    });
}

fn project_sidebar_link(ui: &mut Ui, label: &str, url: &str, icon: Icon) {
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 30.0), Sense::click());
    if resp.hovered() {
        ui.painter()
            .rect_filled(rect, Rounding::same(8.0), ASTRAL_ROW_HOVER);
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    paint_icon(
        ui.painter(),
        Rect::from_center_size(pos2(rect.left() + 15.0, rect.center().y), vec2(14.0, 14.0)),
        icon,
        if resp.hovered() {
            theme::text()
        } else {
            ASTRAL_ICON
        },
        1.4,
    );
    ui.painter().text(
        pos2(rect.left() + 29.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        theme::regular_font(11.5),
        if resp.hovered() {
            theme::text()
        } else {
            ASTRAL_CHIP_TEXT
        },
    );
    if resp.clicked() {
        ui.ctx().open_url(egui::OpenUrl::new_tab(url));
    }
}

fn catalog_nav_link(ui: &mut Ui, label: &str, icon: Option<Icon>) -> Response {
    let galley = ui.fonts(|fonts| {
        fonts.layout_no_wrap(label.to_owned(), theme::semi_font(12.0), ASTRAL_CHIP_TEXT)
    });
    let icon_space = if icon.is_some() { 18.0 } else { 0.0 };
    let width = galley.size().x + 18.0 + icon_space;
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 28.0), Sense::click());
    if resp.hovered() {
        ui.painter()
            .rect_filled(rect, Rounding::same(7.0), ASTRAL_CONTROL);
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let color = if resp.hovered() {
        theme::text()
    } else {
        ASTRAL_CHIP_TEXT
    };
    let mut x = rect.left() + 9.0;
    if let Some(icon) = icon {
        paint_icon(
            ui.painter(),
            Rect::from_center_size(pos2(x + 6.0, rect.center().y), vec2(13.0, 13.0)),
            icon,
            color,
            1.5,
        );
        x += 18.0;
    }
    ui.painter().galley(
        pos2(x, rect.center().y - galley.size().y / 2.0),
        galley,
        color,
    );
    resp
}

fn project_stat(ui: &mut Ui, icon: Icon, text: &str) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let (rect, _) = ui.allocate_exact_size(vec2(13.0, 13.0), Sense::hover());
        paint_icon(ui.painter(), rect, icon, ASTRAL_SECONDARY, 1.3);
        ui.label(
            RichText::new(text)
                .font(theme::regular_font(11.5))
                .color(ASTRAL_SECONDARY),
        );
    });
}

fn project_gallery_grid(
    app: &mut App,
    ui: &mut Ui,
    gallery: &[modrinth::GalleryImage],
    icon_paths: &std::collections::HashMap<String, String>,
) {
    let mut images: Vec<&modrinth::GalleryImage> = gallery
        .iter()
        .filter(|image| !image.url.trim().is_empty())
        .collect();
    if images.is_empty() {
        ui.label(
            RichText::new(tr("No images"))
                .font(theme::regular_font(12.0))
                .color(theme::muted()),
        );
        return;
    }
    images.sort_by_key(|image| !image.featured);
    let width = ui.available_width();
    let cols: usize = if width >= 520.0 { 2 } else { 1 };
    let gap = 10.0;
    let cell_w = ((width - gap * (cols as f32 - 1.0)) / cols as f32).max(120.0);
    let cell_h = (cell_w * 0.56).clamp(110.0, 230.0);
    for chunk in images.chunks(cols) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for image in chunk {
                let (rect, mut resp) =
                    ui.allocate_exact_size(vec2(cell_w, cell_h), Sense::click());
                let tooltip = image
                    .title
                    .as_deref()
                    .filter(|text| !text.trim().is_empty())
                    .or_else(|| {
                        image
                            .description
                            .as_deref()
                            .filter(|text| !text.trim().is_empty())
                    });
                if let Some(tip) = tooltip {
                    resp = resp.on_hover_text(tip);
                }
                let texture = app
                    .icon_texture_for(ui.ctx(), &image.url)
                    .or_else(|| {
                        let path = icon_paths.get(&image.url)?;
                        app.texture_for(ui.ctx(), path)
                    });
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if let Some(texture) = texture {
                    paint_rounded_texture(ui, rect, 12.0, texture, Color32::WHITE);
                } else {
                    ui.painter()
                        .rect_filled(rect, Rounding::same(12.0), ASTRAL_HEADER);
                    paint_icon(
                        ui.painter(),
                        Rect::from_center_size(rect.center(), vec2(22.0, 22.0)),
                        Icon::Grid,
                        theme::dim(),
                        1.4,
                    );
                }
                ui.painter().rect_stroke(
                    rect,
                    Rounding::same(12.0),
                    Stroke::new(
                        1.0,
                        if resp.hovered() {
                            ASTRAL_SURFACE_5
                        } else {
                            ASTRAL_CONTROL
                        },
                    ),
                );
                if resp.clicked() {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(&image.url));
                }
            }
        });
        ui.add_space(gap);
    }
}

fn version_type_badge(ui: &mut Ui, version_type: &str) {
    let (label, color, fill) = match version_type.to_lowercase().as_str() {
        "release" => (tr("Release"), theme::accent(), ASTRAL_CHIP_ACTIVE),
        "beta" => (
            tr("Beta"),
            ASTRAL_ORANGE,
            Color32::from_rgba_unmultiplied(255, 163, 71, 26),
        ),
        "alpha" => (tr("Alpha"), theme::muted(), ASTRAL_CONTROL),
        _ => (tr("Version"), ASTRAL_CHIP_TEXT, ASTRAL_CONTROL),
    };
    let galley = ui.fonts(|fonts| {
        fonts.layout_no_wrap(label.to_owned(), theme::regular_font(10.0), color)
    });
    let (rect, _) =
        ui.allocate_exact_size(vec2(galley.size().x + 14.0, 20.0), Sense::hover());
    ui.painter().rect_filled(rect, Rounding::same(6.0), fill);
    ui.painter().rect_stroke(
        rect,
        Rounding::same(6.0),
        Stroke::new(1.0, color.gamma_multiply(0.35)),
    );
    ui.painter().galley(
        pos2(
            rect.center().x - galley.size().x / 2.0,
            rect.center().y - galley.size().y / 2.0,
        ),
        galley,
        color,
    );
}

fn project_text_link(ui: &mut Ui, label: &str) -> Response {
    let galley = ui.fonts(|fonts| {
        fonts.layout_no_wrap(label.to_owned(), theme::semi_font(12.0), theme::accent())
    });
    let (rect, resp) =
        ui.allocate_exact_size(vec2(galley.size().x + 4.0, 24.0), Sense::click());
    let color = if resp.hovered() {
        theme::accent_hover()
    } else {
        theme::accent()
    };
    ui.painter().galley(
        pos2(rect.left(), rect.center().y - galley.size().y / 2.0),
        galley,
        color,
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

fn site_circle_button(ui: &mut Ui, icon: Icon, tooltip: &str) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::click());
    let fill = if resp.hovered() {
        ASTRAL_SURFACE_5
    } else {
        ASTRAL_CONTROL
    };
    ui.painter().circle_filled(rect.center(), 19.0, fill);
    ui.painter().circle_stroke(
        rect.center(),
        19.0,
        Stroke::new(
            1.0,
            if resp.hovered() {
                ASTRAL_SURFACE_5
            } else {
                ASTRAL_SURFACE_4
            },
        ),
    );
    paint_icon(
        ui.painter(),
        Rect::from_center_size(rect.center(), vec2(17.0, 17.0)),
        icon,
        if resp.hovered() {
            theme::text()
        } else {
            ASTRAL_CHIP_TEXT
        },
        1.5,
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.on_hover_text(tooltip)
}

fn project_sidebar_card(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui)) {
    egui::Frame::none()
        .fill(ASTRAL_ROW)
        .stroke(Stroke::new(1.0, ASTRAL_CONTROL))
        .rounding(Rounding::same(12.0))
        .inner_margin(Margin::same(16.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new(title)
                    .font(theme::semi_font(13.0))
                    .color(theme::text()),
            );
            ui.add_space(10.0);
            add(ui);
        });
    ui.add_space(12.0);
}

fn project_site_sidebar(
    app: &mut App,
    ui: &mut Ui,
    inst: &Instance,
    view: &crate::app::CatalogProjectView,
    project: &modrinth::Project,
) {
    let current_loader = crate::modrinth::modrinth_loader(inst.loader).map(str::to_owned);
    let loaders = project_loader_slugs(&view.hit, Some(project), &view.versions);
    let game_versions = project_game_versions(&view.hit, &view.versions);
    let categories = project_category_labels(Some(project), &view.hit);
    let project_url = catalog_project_url(&view.hit);

    project_sidebar_card(ui, tr("Compatibility"), |ui| {
        ui.label(
            RichText::new("Minecraft: Java Edition")
                .font(theme::regular_font(11.5))
                .color(ASTRAL_SECONDARY),
        );
        if !game_versions.is_empty() {
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(5.0, 5.0);
                for gv in game_versions.iter().take(12) {
                    let highlight = gv == &inst.mc;
                    project_tag_chip(app, ui, gv, None, highlight);
                }
                if game_versions.len() > 12 {
                    project_tag_chip(
                        app,
                        ui,
                        &format!("+{}", game_versions.len() - 12),
                        None,
                        false,
                    );
                }
            });
        }
        ui.add_space(12.0);
        ui.label(
            RichText::new(tr("Platforms"))
                .font(theme::semi_font(11.0))
                .color(ASTRAL_SECONDARY),
        );
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(5.0, 5.0);
            project_tag_chip(
                app,
                ui,
                &project_type_label(&project.project_type),
                None,
                false,
            );
            for slug in &loaders {
                let highlight = current_loader.as_deref() == Some(slug.as_str());
                let icon = loader_svg(slug);
                project_tag_chip(app, ui, &loader_display_name(slug), icon, highlight);
            }
        });
        let show_client =
            view.hit.client_side == "required" || view.hit.client_side == "optional";
        let show_server =
            view.hit.server_side == "required" || view.hit.server_side == "optional";
        if show_client || show_server {
            ui.add_space(12.0);
            ui.label(
                RichText::new(tr("Supported environments"))
                    .font(theme::semi_font(11.0))
                    .color(ASTRAL_SECONDARY),
            );
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(5.0, 5.0);
                if show_client {
                    project_tag_chip(app, ui, tr("Client side"), None, false);
                }
                if show_server {
                    project_tag_chip(app, ui, tr("Server side"), None, false);
                }
            });
        }
    });

    project_sidebar_card(ui, tr("Links"), |ui| {
        project_sidebar_link(ui, tr("Open in browser"), &project_url, Icon::Globe);
        if let Some(license) = &project.license {
            if let Some(url) = license
                .url
                .as_deref()
                .map(str::trim)
                .filter(|url| !url.is_empty())
            {
                let name = if !license.name.trim().is_empty() {
                    license.name.as_str()
                } else {
                    license.id.as_str()
                };
                if !name.trim().is_empty() {
                    project_sidebar_link(ui, name, url, Icon::Shield);
                }
            }
        }
        if let Some(url) = project
            .source_url
            .as_deref()
            .map(str::trim)
            .filter(|url| !url.is_empty())
        {
            project_sidebar_link(ui, tr("Source code"), url, Icon::File);
        }
        if let Some(url) = project
            .issues_url
            .as_deref()
            .map(str::trim)
            .filter(|url| !url.is_empty())
        {
            project_sidebar_link(ui, tr("Issue tracker"), url, Icon::Share);
        }
        if let Some(url) = project
            .wiki_url
            .as_deref()
            .map(str::trim)
            .filter(|url| !url.is_empty())
        {
            project_sidebar_link(ui, tr("Wiki"), url, Icon::File);
        }
        if let Some(url) = project
            .discord_url
            .as_deref()
            .map(str::trim)
            .filter(|url| !url.is_empty())
        {
            project_sidebar_link(ui, tr("Discord"), url, Icon::Share);
        }
    });

    if !categories.is_empty() {
        project_sidebar_card(ui, tr("Tags"), |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(5.0, 5.0);
                for category in &categories {
                    project_tag_chip(app, ui, category, None, false);
                }
            });
        });
    }

    project_sidebar_card(ui, tr("Details"), |ui| {
        let mut rows: Vec<(String, String)> = Vec::new();
        if let Some(license) = &project.license {
            let name = if !license.name.trim().is_empty() {
                license.name.as_str()
            } else {
                license.id.as_str()
            };
            if !name.trim().is_empty() {
                rows.push((tr("License").to_owned(), name.to_owned()));
            }
        }
        if let Some(secs) = crate::model::parse_rfc3339_secs(&project.published) {
            rows.push((tr("Published").to_owned(), format_relative(secs)));
        }
        let updated_str = if !project.updated.trim().is_empty() {
            project.updated.as_str()
        } else {
            view.hit.date_modified.as_str()
        };
        if let Some(secs) = crate::model::parse_rfc3339_secs(updated_str) {
            rows.push((tr("Updated").to_owned(), format_relative(secs)));
        }
        rows.push((
            tr("Downloads").to_owned(),
            format_compact_count(project.downloads.max(view.hit.downloads)),
        ));
        let followers = project.followers.max(view.hit.follows);
        if followers > 0 {
            rows.push((tr("Followers").to_owned(), format_compact_count(followers)));
        }
        rows.push((
            tr("Type").to_owned(),
            project_type_label(&project.project_type),
        ));
        for (index, (label, value)) in rows.iter().enumerate() {
            if index > 0 {
                ui.add_space(7.0);
            }
            project_info_row(ui, label, value);
        }
    });
}

fn project_site_tabs(
    ui: &mut Ui,
    tabs: &[(crate::app::CatalogProjectTab, String)],
    active: crate::app::CatalogProjectTab,
) -> Option<crate::app::CatalogProjectTab> {
    let mut chosen = None;
    egui::Frame::none()
        .fill(ASTRAL_HEADER)
        .stroke(Stroke::new(1.0, ASTRAL_CONTROL))
        .rounding(Rounding::same(10.0))
        .inner_margin(Margin::same(4.0))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(4.0, 0.0);
            ui.horizontal(|ui| {
                for (tab, label) in tabs {
                    let is_active = *tab == active;
                    let font = theme::semi_font(12.5);
                    let galley = ui.fonts(|fonts| {
                        fonts.layout_no_wrap(
                            label.clone(),
                            font.clone(),
                            if is_active {
                                theme::accent()
                            } else {
                                ASTRAL_CHIP_TEXT
                            },
                        )
                    });
                    let (rect, resp) = ui.allocate_exact_size(
                        vec2(galley.size().x + 24.0, 30.0),
                        Sense::click(),
                    );
                    if is_active {
                        ui.painter().rect_filled(
                            rect,
                            Rounding::same(8.0),
                            ASTRAL_CHIP_ACTIVE,
                        );
                    } else if resp.hovered() {
                        ui.painter()
                            .rect_filled(rect, Rounding::same(8.0), ASTRAL_CONTROL);
                    }
                    let color = if is_active {
                        theme::accent()
                    } else if resp.hovered() {
                        theme::text()
                    } else {
                        ASTRAL_CHIP_TEXT
                    };
                    ui.painter().galley(
                        pos2(
                            rect.center().x - galley.size().x / 2.0,
                            rect.center().y - galley.size().y / 2.0,
                        ),
                        galley,
                        color,
                    );
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if resp.clicked() {
                        chosen = Some(*tab);
                    }
                }
            });
        });
    chosen
}

fn render_project_tab_content(
    app: &mut App,
    ui: &mut Ui,
    inst: &Instance,
    view: &crate::app::CatalogProjectView,
    project: &modrinth::Project,
    catalog: &crate::app::CatalogState,
    active_tab: crate::app::CatalogProjectTab,
    installed_versions: &HashSet<String>,
) {
    use crate::app::CatalogProjectTab;
    match active_tab {
        CatalogProjectTab::Description => {
            let body = if project.body.trim().is_empty() {
                project.description.as_str()
            } else {
                project.body.as_str()
            };
            render_project_markdown(app, ui, body, Some(&catalog.icon_paths));
            ui.add_space(16.0);
        }
        CatalogProjectTab::Gallery => {
            project_gallery_grid(app, ui, &project.gallery, &catalog.icon_paths);
        }
        CatalogProjectTab::Versions => {
            render_project_versions(app, ui, inst, view, installed_versions);
        }
    }
}

fn catalog_project_page(
    app: &mut App,
    ui: &mut Ui,
    inst: &Instance,
    catalog: &crate::app::CatalogState,
    installed: &HashSet<String>,
    installed_versions: &HashSet<String>,
) {
    use crate::app::CatalogProjectTab;
    let Some(view) = catalog.project.as_ref() else {
        return;
    };
    let avail_w = ui.available_width();
    let page_w = (avail_w - 48.0).clamp(320.0, 1080.0);
    let side_pad = ((avail_w - page_w) / 2.0).max(24.0);
    let mut go_back = false;
    let mut go_close = false;

    ui.horizontal(|ui| {
        ui.add_space(side_pad);
        ui.vertical(|ui| {
            ui.set_width(page_w);
            ui.add_space(14.0);

            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if catalog_nav_link(ui, tr("Back to results"), Some(Icon::Back)).clicked() {
                    go_back = true;
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if catalog_nav_link(ui, tr("Instance content"), None).clicked() {
                        go_close = true;
                    }
                });
            });
            if go_back || go_close {
                return;
            }
            ui.add_space(12.0);

            if view.loading {
                catalog_skeleton(ui, page_w);
                return;
            }
            if let Some(error) = view.error.as_deref() {
                let mut retry = false;
                egui::Frame::none()
                    .fill(ASTRAL_ROW)
                    .stroke(Stroke::new(1.0, ASTRAL_CONTROL))
                    .rounding(Rounding::same(14.0))
                    .inner_margin(Margin::same(24.0))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(
                            RichText::new(tr("Could not load project"))
                                .font(theme::semi_font(18.0))
                                .color(theme::text()),
                        );
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new(error)
                                .font(theme::regular_font(12.5))
                                .color(theme::red()),
                        );
                        ui.add_space(14.0);
                        if secondary_button(ui, tr("Retry")).clicked() {
                            retry = true;
                        }
                    });
                if retry {
                    app.open_catalog_project(view.hit.clone());
                }
                return;
            }
            let Some(project) = view.project.as_ref() else {
                return;
            };

            let categories = project_category_labels(Some(project), &view.hit);
            let is_installed = installed.contains(&view.hit.project_id);

            // Modrinth-style header: icon, title, summary, meta and actions.
            ui.horizontal_top(|ui| {
                let (icon_rect, _) =
                    ui.allocate_exact_size(vec2(96.0, 96.0), Sense::hover());
                let painter = ui.painter().clone();
                paint_catalog_icon_rounding(
                    app,
                    ui,
                    &painter,
                    icon_rect,
                    &view.hit,
                    &catalog.icon_paths,
                    20.0,
                );
                ui.add_space(16.0);
                let actions_w = 132.0
                    + 8.0
                    + 40.0
                    + if is_installed { 120.0 } else { 0.0 };
                let text_w = (ui.available_width() - actions_w - 12.0).max(200.0);
                ui.allocate_ui_with_layout(
                    vec2(text_w, 0.0),
                    Layout::top_down(Align::Min),
                    |ui| {
                        ui.set_width(text_w);
                        ui.add_space(2.0);
                        ui.label(
                            RichText::new(&project.title)
                                .font(theme::bold_font(26.0))
                                .color(theme::text()),
                        );
                        let summary = if !view.hit.description.trim().is_empty() {
                            view.hit.description.as_str()
                        } else {
                            project.description.as_str()
                        };
                        if !summary.trim().is_empty() {
                            ui.add_space(4.0);
                            ui.label(
                                RichText::new(summary)
                                    .font(theme::regular_font(13.0))
                                    .color(ASTRAL_SECONDARY),
                            );
                        }
                        ui.add_space(8.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = vec2(12.0, 4.0);
                            project_stat(
                                ui,
                                Icon::Download,
                                &format!(
                                    "{} {}",
                                    format_compact_count(
                                        project.downloads.max(view.hit.downloads)
                                    ),
                                    tr("downloads")
                                ),
                            );
                            let followers = project.followers.max(view.hit.follows);
                            if followers > 0 {
                                project_stat(
                                    ui,
                                    Icon::Heart,
                                    &format!(
                                        "{} {}",
                                        format_compact_count(followers),
                                        tr("followers")
                                    ),
                                );
                            }
                            for category in categories.iter().take(3) {
                                project_tag_chip(app, ui, category, None, false);
                            }
                            if categories.len() > 3 {
                                project_tag_chip(
                                    app,
                                    ui,
                                    &format!("+{}", categories.len() - 3),
                                    None,
                                    false,
                                );
                            }
                        });
                    },
                );
                ui.with_layout(Layout::right_to_left(Align::TOP), |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if site_circle_button(ui, Icon::Globe, tr("Open in browser")).clicked() {
                        ui.ctx()
                            .open_url(egui::OpenUrl::new_tab(catalog_project_url(&view.hit)));
                    }
                    if is_installed {
                        let (badge_rect, _) =
                            ui.allocate_exact_size(vec2(112.0, 40.0), Sense::hover());
                        paint_installed_badge(ui, badge_rect, false);
                    }
                    let (install_rect, _) =
                        ui.allocate_exact_size(vec2(132.0, 40.0), Sense::hover());
                    let install = install_action_button(
                        ui,
                        install_rect,
                        app.content_job_phase(&view.hit.project_id),
                        ("catalog_detail_install", view.hit.project_id.as_str()),
                    );
                    if install.clicked() {
                        app.install_catalog_project(view.hit.clone());
                    }
                });
            });
            ui.add_space(18.0);
            let (rule, _) =
                ui.allocate_exact_size(vec2(page_w, 1.0), Sense::hover());
            ui.painter()
                .rect_filled(rule, Rounding::ZERO, ASTRAL_CONTROL);
            ui.add_space(14.0);

            let mut tabs: Vec<(CatalogProjectTab, String)> = vec![(
                CatalogProjectTab::Description,
                tr("Description").to_owned(),
            )];
            if !project.gallery.is_empty() {
                tabs.push((CatalogProjectTab::Gallery, tr("Gallery").to_owned()));
            }
            tabs.push((
                CatalogProjectTab::Versions,
                format!("{} ({})", tr("Versions"), view.versions.len()),
            ));
            let mut active_tab = catalog.project_tab;
            if active_tab == CatalogProjectTab::Gallery && project.gallery.is_empty() {
                active_tab = CatalogProjectTab::Description;
            }
            if let Some(chosen) = project_site_tabs(ui, &tabs, active_tab) {
                if chosen != active_tab {
                    active_tab = chosen;
                    if let Some(catalog_mut) = app.catalog.as_mut() {
                        catalog_mut.project_tab = chosen;
                    }
                    app.instance_scroll_reset = true;
                }
            }
            ui.add_space(16.0);

            let narrow = page_w < 820.0;
            let sidebar_w = 264.0;
            let gap = 24.0;
            let main_w = if narrow {
                page_w
            } else {
                (page_w - sidebar_w - gap).max(300.0)
            };
            if narrow {
                ui.allocate_ui_with_layout(
                    vec2(main_w, 0.0),
                    Layout::top_down(Align::Min),
                    |ui| {
                        ui.set_width(main_w);
                        render_project_tab_content(
                            app,
                            ui,
                            inst,
                            view,
                            project,
                            catalog,
                            active_tab,
                            installed_versions,
                        );
                    },
                );
                ui.add_space(18.0);
                ui.allocate_ui_with_layout(
                    vec2(sidebar_w.max(200.0), 0.0),
                    Layout::top_down(Align::Min),
                    |ui| {
                        ui.set_width(sidebar_w.max(200.0).min(page_w));
                        project_site_sidebar(app, ui, inst, view, project);
                    },
                );
            } else {
                ui.horizontal_top(|ui| {
                    ui.allocate_ui_with_layout(
                        vec2(main_w, 0.0),
                        Layout::top_down(Align::Min),
                        |ui| {
                            ui.set_width(main_w);
                            render_project_tab_content(
                                app,
                                ui,
                                inst,
                                view,
                                project,
                                catalog,
                                active_tab,
                                installed_versions,
                            );
                        },
                    );
                    ui.add_space(gap);
                    ui.allocate_ui_with_layout(
                        vec2(sidebar_w, 0.0),
                        Layout::top_down(Align::Min),
                        |ui| {
                            ui.set_width(sidebar_w);
                            project_site_sidebar(app, ui, inst, view, project);
                        },
                    );
                });
            }
            ui.add_space(32.0);
        });
    });

    if go_close {
        app.catalog = None;
        app.instance_scroll_reset = true;
    } else if go_back {
        if let Some(catalog) = app.catalog.as_mut() {
            catalog.project = None;
            catalog.project_tab = CatalogProjectTab::Description;
        }
        app.instance_scroll_reset = true;
    }
}

fn render_project_versions(
    app: &mut App,
    ui: &mut Ui,
    inst: &Instance,
    view: &crate::app::CatalogProjectView,
    installed_versions: &HashSet<String>,
) {
    let (mut active_type, mut limit, mut open_changelog) = app
        .catalog
        .as_ref()
        .map(|catalog| {
            (
                catalog.project_version_type.clone(),
                catalog.project_versions_limit.max(20),
                catalog.project_changelog.clone(),
            )
        })
        .unwrap_or((None, 20, None));

    let loader_name = if inst.loader.is_horizon() {
        "Horizon".to_owned()
    } else if let Some(loader) = crate::modrinth::modrinth_loader(inst.loader) {
        loader_display_name(loader)
    } else {
        tr("Vanilla").to_owned()
    };
    ui.label(
        RichText::new(format!(
            "{}: {} · Minecraft {}",
            tr("Compatible with"),
            loader_name,
            inst.mc
        ))
        .font(theme::regular_font(11.5))
        .color(ASTRAL_SECONDARY),
    );
    ui.add_space(10.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        for (value, label) in [
            (None, tr("All")),
            (Some("release"), tr("Release")),
            (Some("beta"), tr("Beta")),
            (Some("alpha"), tr("Alpha")),
        ] {
            let active = active_type.as_deref() == value;
            if content_filter_chip(ui, label, active).clicked() {
                active_type = value.map(str::to_owned);
                limit = 20;
                if let Some(catalog) = app.catalog.as_mut() {
                    catalog.project_version_type = active_type.clone();
                    catalog.project_versions_limit = limit;
                }
            }
        }
    });
    ui.add_space(12.0);

    let versions: Vec<&modrinth::Version> = view
        .versions
        .iter()
        .filter(|version| {
            active_type
                .as_deref()
                .map_or(true, |kind| version.version_type.eq_ignore_ascii_case(kind))
        })
        .collect();
    if versions.is_empty() {
        let (rect, _) =
            ui.allocate_exact_size(vec2(ui.available_width(), 110.0), Sense::hover());
        ui.painter()
            .rect_filled(rect, Rounding::same(12.0), ASTRAL_ROW);
        ui.painter().rect_stroke(
            rect,
            Rounding::same(12.0),
            Stroke::new(1.0, ASTRAL_CONTROL),
        );
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            tr("No compatible versions found."),
            theme::regular_font(12.0),
            theme::muted(),
        );
        return;
    }

    for version in versions.iter().take(limit) {
        let bg_fill_idx = ui.painter().add(egui::Shape::Noop);
        let bg_stroke_idx = ui.painter().add(egui::Shape::Noop);
        let card = egui::Frame::none()
            .inner_margin(Margin::same(16.0))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.vertical(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::TOP), |ui| {
                        let (button_rect, _) =
                            ui.allocate_exact_size(vec2(116.0, 32.0), Sense::hover());
                        if installed_versions.contains(&version.id) {
                            paint_installed_badge(ui, button_rect, false);
                        } else {
                            let response = install_action_button(
                                ui,
                                button_rect,
                                app.content_job_phase(&version.id),
                                ("version_install", version.id.as_str()),
                            );
                            if response.clicked() {
                                app.install_catalog_version(&version.id);
                            }
                        }
                        ui.add_space(10.0);
                        ui.with_layout(Layout::top_down(Align::Min), |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = vec2(8.0, 4.0);
                                let title = if !version.name.trim().is_empty()
                                    && version.name.trim() != version.version_number.trim()
                                {
                                    format!(
                                        "{} · {}",
                                        version.name.trim(),
                                        version.version_number.trim()
                                    )
                                } else if !version.version_number.trim().is_empty() {
                                    version.version_number.clone()
                                } else if !version.name.trim().is_empty() {
                                    version.name.clone()
                                } else {
                                    version.id.clone()
                                };
                                ui.label(
                                    RichText::new(title)
                                        .font(theme::semi_font(14.0))
                                        .color(theme::text()),
                                );
                                version_type_badge(ui, &version.version_type);
                            });
                            let mut meta: Vec<String> = Vec::new();
                            if let Some(secs) =
                                crate::model::parse_rfc3339_secs(&version.date_published)
                            {
                                meta.push(format_relative(secs));
                            }
                            if version.downloads > 0 {
                                meta.push(format!(
                                    "{} {}",
                                    format_compact_count(version.downloads),
                                    tr("downloads")
                                ));
                            }
                            if let Some(file) = version
                                .files
                                .iter()
                                .find(|file| file.primary)
                                .or_else(|| version.files.first())
                            {
                                let mut text = file.filename.clone();
                                if file.size > 0 {
                                    text.push_str(&format!(" · {}", format_bytes(file.size)));
                                }
                                meta.push(text);
                            }
                            if !meta.is_empty() {
                                ui.add_space(4.0);
                                ui.label(
                                    RichText::new(meta.join("  ·  "))
                                        .font(theme::regular_font(11.0))
                                        .color(ASTRAL_SECONDARY),
                                );
                            }
                        });
                    });

                    let mut chips: Vec<String> = Vec::new();
                    for gv in &version.game_versions {
                        if !chips.iter().any(|existing| existing == gv) {
                            chips.push(gv.clone());
                        }
                    }
                    let mut loader_chips: Vec<String> = Vec::new();
                    for loader in &version.loaders {
                        if !loader.trim().is_empty()
                            && !loader_chips.iter().any(|existing| existing == loader)
                        {
                            loader_chips.push(loader.clone());
                        }
                    }
                    if !chips.is_empty() || !loader_chips.is_empty() {
                        ui.add_space(8.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = vec2(5.0, 5.0);
                            for gv in chips.iter().take(6) {
                                let highlight = gv == &inst.mc;
                                project_tag_chip(app, ui, gv, None, highlight);
                            }
                            if chips.len() > 6 {
                                project_tag_chip(
                                    app,
                                    ui,
                                    &format!("+{}", chips.len() - 6),
                                    None,
                                    false,
                                );
                            }
                            for loader in &loader_chips {
                                let icon = loader_svg(&loader.to_lowercase());
                                let highlight = crate::modrinth::modrinth_loader(inst.loader)
                                    .map(|current| current.eq_ignore_ascii_case(loader))
                                    .unwrap_or(false)
                                    || (inst.loader.is_horizon()
                                        && loader.eq_ignore_ascii_case("horizon"));
                                project_tag_chip(
                                    app,
                                    ui,
                                    &loader_display_name(loader),
                                    icon,
                                    highlight,
                                );
                            }
                        });
                    }

                    if let Some(changelog) = version
                        .changelog
                        .as_deref()
                        .map(str::trim)
                        .filter(|text| !text.is_empty())
                    {
                        ui.add_space(8.0);
                        let is_open = open_changelog.as_deref() == Some(version.id.as_str());
                        let label = if is_open {
                            tr("Hide changelog")
                        } else {
                            tr("Changelog")
                        };
                        if project_text_link(ui, label).clicked() {
                            let next = if is_open {
                                None
                            } else {
                                Some(version.id.clone())
                            };
                            open_changelog = next.clone();
                            if let Some(catalog) = app.catalog.as_mut() {
                                catalog.project_changelog = next;
                            }
                        }
                        if is_open {
                            ui.add_space(8.0);
                            let (rule, _) = ui.allocate_exact_size(
                                vec2(ui.available_width(), 1.0),
                                Sense::hover(),
                            );
                            ui.painter()
                                .rect_filled(rule, Rounding::ZERO, ASTRAL_CONTROL);
                            ui.add_space(8.0);
                            let changelog: String = changelog.chars().take(12000).collect();
                            let max_width = ui.available_width().min(820.0).max(200.0);
                            ui.allocate_ui_with_layout(
                                vec2(max_width, 0.0),
                                Layout::top_down(Align::Min),
                                |ui| {
                                    ui.set_width(max_width);
                                    render_project_markdown(app, ui, &changelog, None);
                                },
                            );
                        }
                    }
                });
            });
        let rect = card.response.rect;
        let hovered = ui.rect_contains_pointer(rect);
        ui.painter().set(
            bg_fill_idx,
            egui::Shape::rect_filled(
                rect,
                Rounding::same(12.0),
                if hovered {
                    ASTRAL_ROW_HOVER
                } else {
                    ASTRAL_ROW
                },
            ),
        );
        ui.painter().set(
            bg_stroke_idx,
            egui::Shape::rect_stroke(
                rect,
                Rounding::same(12.0),
                Stroke::new(1.0, ASTRAL_CONTROL),
            ),
        );
        ui.add_space(8.0);
    }

    if versions.len() > limit {
        ui.add_space(4.0);
        ui.vertical_centered(|ui| {
            if secondary_button(ui, tr("Show more")).clicked() {
                limit += 20;
                if let Some(catalog) = app.catalog.as_mut() {
                    catalog.project_versions_limit = limit;
                }
            }
        });
        ui.add_space(8.0);
    }
}

fn catalog_skeleton(ui: &mut Ui, page_w: f32) {
    let t = ui.input(|i| i.time) as f32;
    let shade = |phase: f32| -> Color32 {
        let alpha = 0.05 + 0.05 * ((t * 2.0 + phase).sin() * 0.5 + 0.5);
        blend_color(Color32::WHITE, alpha, ASTRAL_ROW)
    };
    ui.horizontal_top(|ui| {
        let (icon, _) = ui.allocate_exact_size(vec2(96.0, 96.0), Sense::hover());
        ui.painter()
            .rect_filled(icon, Rounding::same(20.0), shade(0.0));
        ui.add_space(16.0);
        let actions_w = 132.0 + 8.0 + 40.0;
        let text_w = (page_w - 96.0 - 16.0 - actions_w - 12.0).max(180.0);
        ui.allocate_ui_with_layout(
            vec2(text_w, 0.0),
            Layout::top_down(Align::Min),
            |ui| {
                ui.set_width(text_w);
                for (width, height, phase) in [
                    (240.0f32, 26.0f32, 0.2f32),
                    (text_w * 0.9, 14.0, 0.5),
                    (300.0, 14.0, 0.8),
                    (260.0, 12.0, 1.0),
                ] {
                    let (rect, _) = ui.allocate_exact_size(
                        vec2(width.min(text_w).max(40.0), height),
                        Sense::hover(),
                    );
                    ui.painter()
                        .rect_filled(rect, Rounding::same(6.0), shade(phase));
                    ui.add_space(10.0);
                }
            },
        );
        ui.with_layout(Layout::right_to_left(Align::TOP), |ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::hover());
            ui.painter().circle_filled(rect.center(), 19.0, shade(0.4));
            ui.add_space(8.0);
            let (rect, _) = ui.allocate_exact_size(vec2(132.0, 40.0), Sense::hover());
            ui.painter().rect_filled(rect, Rounding::same(9.0), shade(0.6));
        });
    });
    ui.add_space(18.0);
    let (rule, _) = ui.allocate_exact_size(vec2(page_w, 1.0), Sense::hover());
    ui.painter().rect_filled(rule, Rounding::ZERO, ASTRAL_CONTROL);
    ui.add_space(14.0);
    let (tabs, _) = ui.allocate_exact_size(vec2(260.0, 38.0), Sense::hover());
    ui.painter().rect_filled(tabs, Rounding::same(10.0), shade(0.3));
    ui.add_space(18.0);
    let narrow = page_w < 820.0;
    let sidebar_w = 264.0;
    let gap = 24.0;
    let main_w = if narrow {
        page_w
    } else {
        (page_w - sidebar_w - gap).max(300.0)
    };
    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(
            vec2(main_w, 0.0),
            Layout::top_down(Align::Min),
            |ui| {
                ui.set_width(main_w);
                let widths = [0.92f32, 0.85, 0.96, 0.74, 0.0, 0.9, 0.62, 0.8, 0.7];
                for (index, frac) in widths.iter().enumerate() {
                    if *frac <= 0.0 {
                        ui.add_space(10.0);
                        continue;
                    }
                    let (rect, _) = ui.allocate_exact_size(
                        vec2(main_w * frac, 12.0),
                        Sense::hover(),
                    );
                    ui.painter().rect_filled(
                        rect,
                        Rounding::same(5.0),
                        shade(index as f32 * 0.3 + 0.2),
                    );
                    ui.add_space(10.0);
                }
            },
        );
        if !narrow {
            ui.add_space(gap);
            ui.allocate_ui_with_layout(
                vec2(sidebar_w, 0.0),
                Layout::top_down(Align::Min),
                |ui| {
                    ui.set_width(sidebar_w);
                    for index in 0..3 {
                        egui::Frame::none()
                            .fill(ASTRAL_ROW)
                            .stroke(Stroke::new(1.0, ASTRAL_CONTROL))
                            .rounding(Rounding::same(12.0))
                            .inner_margin(Margin::same(16.0))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                let (rect, _) =
                                    ui.allocate_exact_size(vec2(110.0, 14.0), Sense::hover());
                                ui.painter().rect_filled(
                                    rect,
                                    Rounding::same(5.0),
                                    shade(index as f32 * 0.4 + 0.3),
                                );
                                for row in 0..3 {
                                    ui.add_space(12.0);
                                    let (rect, _) = ui.allocate_exact_size(
                                        vec2(
                                            ui.available_width()
                                                * (0.9 - row as f32 * 0.1),
                                            12.0,
                                        ),
                                        Sense::hover(),
                                    );
                                    ui.painter().rect_filled(
                                        rect,
                                        Rounding::same(5.0),
                                        shade(row as f32 * 0.3 + 0.5),
                                    );
                                }
                            });
                        ui.add_space(12.0);
                    }
                },
            );
        }
    });
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_millis(90));
}

// ---------------------------------------------------------------------------
// Markdown rendering for project descriptions
// ---------------------------------------------------------------------------

#[derive(Clone, Default)]
struct MdSpan {
    text: String,
    bold: bool,
    italic: bool,
    strike: bool,
    code: bool,
    link: Option<String>,
}

enum MdBlock {
    Heading(u8, Vec<MdSpan>),
    Paragraph(Vec<MdSpan>),
    Quote(Vec<MdSpan>),
    ListItem {
        depth: usize,
        marker: String,
        spans: Vec<MdSpan>,
    },
    CodeBlock(String),
    Image {
        url: String,
        alt: String,
    },
    Rule,
}

struct MdItemBuilder {
    depth: usize,
    marker: String,
    spans: Vec<MdSpan>,
}

#[derive(Default)]
struct MdParserState {
    blocks: Vec<MdBlock>,
    lists: Vec<Option<u64>>,
    items: Vec<MdItemBuilder>,
    bold: usize,
    italic: usize,
    strike: usize,
    link: Option<String>,
    skip_image: usize,
    image: Option<(String, String)>,
    in_code: Option<String>,
    heading: Option<(u8, Vec<MdSpan>)>,
    paragraph: Vec<MdSpan>,
    quote_depth: usize,
}

impl MdParserState {
    fn push_span(&mut self, text: &str, code: bool) {
        if text.is_empty() {
            return;
        }
        let span = MdSpan {
            text: text.to_owned(),
            bold: self.bold > 0,
            italic: self.italic > 0,
            strike: self.strike > 0,
            code,
            link: self.link.clone(),
        };
        let target = if let Some((_, spans)) = self.heading.as_mut() {
            spans
        } else {
            &mut self.paragraph
        };
        if let Some(last) = target.last_mut() {
            if last.bold == span.bold
                && last.italic == span.italic
                && last.strike == span.strike
                && last.code == span.code
                && last.link == span.link
            {
                last.text.push_str(&span.text);
                return;
            }
        }
        target.push(span);
    }

    fn finish_paragraph(&mut self, spans: Vec<MdSpan>) {
        if spans.is_empty() {
            return;
        }
        if let Some(item) = self.items.last_mut() {
            if !item.spans.is_empty() {
                item.spans.push(MdSpan {
                    text: " ".to_owned(),
                    ..Default::default()
                });
            }
            item.spans.extend(spans);
        } else if self.quote_depth > 0 {
            self.blocks.push(MdBlock::Quote(spans));
        } else {
            self.blocks.push(MdBlock::Paragraph(spans));
        }
    }

    fn flush_item_spans(&mut self) {
        let Some(item) = self.items.last_mut() else {
            return;
        };
        if item.spans.is_empty() {
            return;
        }
        let spans = std::mem::take(&mut item.spans);
        let depth = item.depth;
        let marker = item.marker.clone();
        self.blocks.push(MdBlock::ListItem {
            depth,
            marker,
            spans,
        });
    }
}

fn parse_md_blocks(source: &str) -> Vec<MdBlock> {
    use pulldown_cmark::{CodeBlockKind, Event, Options, Parser, Tag, TagEnd};
    let mut options = Options::empty();
    options.insert(Options::ENABLE_STRIKETHROUGH);
    let parser = Parser::new_ext(source, options);
    let mut state = MdParserState::default();
    for event in parser {
        match event {
            Event::Start(tag) => match tag {
                Tag::Paragraph => {
                    state.paragraph.clear();
                }
                Tag::Heading { level, .. } => {
                    let level = match level {
                        pulldown_cmark::HeadingLevel::H1 => 1,
                        pulldown_cmark::HeadingLevel::H2 => 2,
                        pulldown_cmark::HeadingLevel::H3 => 3,
                        pulldown_cmark::HeadingLevel::H4 => 4,
                        pulldown_cmark::HeadingLevel::H5 => 5,
                        pulldown_cmark::HeadingLevel::H6 => 6,
                    };
                    state.heading = Some((level, Vec::new()));
                }
                Tag::BlockQuote(_) => {
                    state.quote_depth += 1;
                }
                Tag::CodeBlock(kind) => {
                    let lang = match kind {
                        CodeBlockKind::Fenced(lang) => lang.to_string(),
                        CodeBlockKind::Indented => String::new(),
                    };
                    let _ = lang;
                    state.in_code = Some(String::new());
                }
                Tag::List(start) => {
                    state.flush_item_spans();
                    state.lists.push(start);
                }
                Tag::Item => {
                    let marker = match state.lists.last_mut() {
                        Some(Some(next)) => {
                            let marker = format!("{next}.");
                            *next += 1;
                            marker
                        }
                        _ => "•".to_owned(),
                    };
                    let depth = state.lists.len().saturating_sub(1);
                    state.items.push(MdItemBuilder {
                        depth,
                        marker,
                        spans: Vec::new(),
                    });
                }
                Tag::Strong => state.bold += 1,
                Tag::Emphasis => state.italic += 1,
                Tag::Strikethrough => state.strike += 1,
                Tag::Link { dest_url, .. } => {
                    let url = dest_url.to_string();
                    let is_url = url.contains("://") || url.starts_with("mailto:");
                    state.link = is_url.then_some(url);
                }
                Tag::Image { dest_url, .. } => {
                    let url = dest_url.to_string();
                    if url.starts_with("http://") || url.starts_with("https://") {
                        let spans = std::mem::take(&mut state.paragraph);
                        if !spans.is_empty() {
                            state.finish_paragraph(spans);
                        }
                        state.image = Some((url, String::new()));
                    } else {
                        state.skip_image += 1;
                    }
                }
                _ => {}
            },
            Event::End(tag_end) => match tag_end {
                TagEnd::Paragraph => {
                    let spans = std::mem::take(&mut state.paragraph);
                    state.finish_paragraph(spans);
                }
                TagEnd::Heading(_) => {
                    if let Some((level, spans)) = state.heading.take() {
                        if !spans.is_empty() {
                            state.blocks.push(MdBlock::Heading(level, spans));
                        }
                    }
                }
                TagEnd::BlockQuote(_) => {
                    state.quote_depth = state.quote_depth.saturating_sub(1);
                }
                TagEnd::CodeBlock => {
                    if let Some(code) = state.in_code.take() {
                        state.blocks.push(MdBlock::CodeBlock(code));
                    }
                }
                TagEnd::List(_) => {
                    state.lists.pop();
                }
                TagEnd::Item => {
                    if let Some(item) = state.items.pop() {
                        if !item.spans.is_empty() {
                            state.blocks.push(MdBlock::ListItem {
                                depth: item.depth,
                                marker: item.marker,
                                spans: item.spans,
                            });
                        }
                    }
                }
                TagEnd::Strong => state.bold = state.bold.saturating_sub(1),
                TagEnd::Emphasis => state.italic = state.italic.saturating_sub(1),
                TagEnd::Strikethrough => state.strike = state.strike.saturating_sub(1),
                TagEnd::Link => state.link = None,
                TagEnd::Image => {
                    if let Some((url, alt)) = state.image.take() {
                        state.blocks.push(MdBlock::Image { url, alt });
                    } else {
                        state.skip_image = state.skip_image.saturating_sub(1);
                    }
                }
                _ => {}
            },
            Event::Text(text) => {
                if let Some((_, alt)) = state.image.as_mut() {
                    alt.push_str(&text);
                } else if let Some(code) = state.in_code.as_mut() {
                    code.push_str(&text);
                } else if state.skip_image == 0 {
                    state.push_span(&text, false);
                }
            }
            Event::Code(text) => {
                if let Some(code) = state.in_code.as_mut() {
                    code.push_str(&text);
                } else if state.skip_image == 0 && state.image.is_none() {
                    state.push_span(&text, true);
                }
            }
            Event::SoftBreak => {
                if let Some((_, alt)) = state.image.as_mut() {
                    alt.push(' ');
                } else if let Some(code) = state.in_code.as_mut() {
                    code.push('\n');
                } else if state.skip_image == 0 {
                    state.push_span(" ", false);
                }
            }
            Event::HardBreak => {
                if let Some((_, alt)) = state.image.as_mut() {
                    alt.push('\n');
                } else if let Some(code) = state.in_code.as_mut() {
                    code.push('\n');
                } else if state.skip_image == 0 {
                    state.push_span("\n", false);
                }
            }
            Event::Rule => {
                if state.in_code.is_none() {
                    state.blocks.push(MdBlock::Rule);
                }
            }
            _ => {}
        }
    }
    state.blocks
}

fn md_inline_galley(
    ui: &Ui,
    spans: &[MdSpan],
    base_size: f32,
    base_color: Color32,
    max_width: f32,
    line_height: Option<f32>,
    force_bold: bool,
) -> (std::sync::Arc<egui::Galley>, Vec<(usize, usize, String)>) {
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = max_width;
    let mut links: Vec<(usize, usize, String)> = Vec::new();
    let mut char_pos = 0usize;
    for span in spans {
        if span.text.is_empty() {
            continue;
        }
        let bold = span.bold || force_bold;
        let font_id = if span.code {
            theme::mono_font((base_size - 0.5).max(10.0))
        } else if bold {
            theme::bold_font(base_size)
        } else {
            theme::regular_font(base_size)
        };
        let mut color = if span.bold && !force_bold {
            theme::text()
        } else {
            base_color
        };
        let mut format = egui::TextFormat {
            font_id,
            color,
            italics: span.italic,
            line_height,
            ..Default::default()
        };
        if span.code {
            format.background = if theme::is_light() {
                Color32::from_rgb(230, 232, 238)
            } else {
                ASTRAL_CONTROL
            };
            format.color = if theme::is_light() {
                Color32::from_rgb(40, 42, 52)
            } else {
                ASTRAL_CHIP_TEXT
            };
            color = format.color;
        }
        if span.strike {
            format.strikethrough = Stroke::new(1.0, color);
        }
        if let Some(link) = &span.link {
            format.color = theme::accent();
            format.underline = Stroke::new(1.0, theme::accent().gamma_multiply(0.7));
            let start = char_pos;
            let end = start + span.text.chars().count();
            links.push((start, end, link.clone()));
        }
        char_pos += span.text.chars().count();
        job.append(&span.text, 0.0, format);
    }
    let galley = ui.fonts(|fonts| fonts.layout_job(job));
    (galley, links)
}

fn md_render_spans(
    ui: &mut Ui,
    spans: &[MdSpan],
    base_size: f32,
    base_color: Color32,
    line_height: Option<f32>,
    force_bold: bool,
    indent: f32,
    marker: Option<&str>,
    quote_bar: bool,
) {
    let full_width = ui.available_width().max(120.0);
    let extra_indent =
        indent + if marker.is_some() { 22.0 } else { 0.0 } + if quote_bar { 14.0 } else { 0.0 };
    let text_width = (full_width - extra_indent).max(80.0);
    let (galley, links) = md_inline_galley(
        ui,
        spans,
        base_size,
        base_color,
        text_width,
        line_height,
        force_bold,
    );
    let height = galley.size().y.max(base_size + 2.0);
    let sense = if links.is_empty() {
        Sense::hover()
    } else {
        Sense::click()
    };
    let (rect, response) = ui.allocate_exact_size(vec2(full_width, height), sense);
    let painter = ui.painter().clone();
    if quote_bar {
        let bar = Rect::from_min_size(
            pos2(rect.left() + 2.0, rect.top() + 1.0),
            vec2(3.0, (height - 2.0).max(4.0)),
        );
        painter.rect_filled(
            bar,
            Rounding::same(2.0),
            theme::accent().gamma_multiply(0.45),
        );
    }
    if let Some(marker) = marker {
        painter.text(
            pos2(rect.left() + indent, rect.top() + 1.0),
            Align2::LEFT_TOP,
            marker,
            theme::regular_font(base_size),
            ASTRAL_SECONDARY,
        );
    }
    let text_pos = pos2(rect.left() + extra_indent, rect.top());
    painter.galley(text_pos, galley.clone(), base_color);
    if !links.is_empty() {
        let hovered_link = ui.input(|i| i.pointer.hover_pos()).and_then(|pos| {
            if !rect.contains(pos) {
                return None;
            }
            let rel = pos - text_pos;
            let cursor = galley.cursor_from_pos(vec2(rel.x, rel.y));
            let index = cursor.ccursor.index;
            links
                .iter()
                .find(|(start, end, _)| index >= *start && index < *end)
                .map(|(_, _, url)| url.clone())
        });
        if let Some(url) = hovered_link {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            if response.clicked() {
                ui.ctx().open_url(egui::OpenUrl::new_tab(&url));
            }
        }
    }
}

fn render_project_markdown(
    app: &mut App,
    ui: &mut Ui,
    source: &str,
    icon_paths: Option<&std::collections::HashMap<String, String>>,
) {
    let source = source.trim();
    if source.is_empty() {
        return;
    }
    let blocks = parse_md_blocks(source);
    let mut first = true;
    for block in blocks {
        match block {
            MdBlock::Heading(level, spans) => {
                if !first {
                    ui.add_space(14.0);
                }
                let size = match level {
                    1 => 22.0,
                    2 => 18.0,
                    3 => 15.5,
                    _ => 13.5,
                };
                md_render_spans(
                    ui,
                    &spans,
                    size,
                    theme::text(),
                    Some(size * 1.3),
                    true,
                    0.0,
                    None,
                    false,
                );
                ui.add_space(4.0);
            }
            MdBlock::Paragraph(spans) => {
                if !first {
                    ui.add_space(10.0);
                }
                md_render_spans(
                    ui,
                    &spans,
                    13.5,
                    ASTRAL_PRIMARY,
                    Some(21.0),
                    false,
                    0.0,
                    None,
                    false,
                );
            }
            MdBlock::Quote(spans) => {
                if !first {
                    ui.add_space(10.0);
                }
                md_render_spans(
                    ui,
                    &spans,
                    13.5,
                    ASTRAL_SECONDARY,
                    Some(21.0),
                    false,
                    6.0,
                    None,
                    true,
                );
            }
            MdBlock::ListItem {
                depth,
                marker,
                spans,
            } => {
                if !first {
                    ui.add_space(4.0);
                }
                md_render_spans(
                    ui,
                    &spans,
                    13.5,
                    ASTRAL_PRIMARY,
                    Some(21.0),
                    false,
                    2.0 + depth as f32 * 18.0,
                    Some(&marker),
                    false,
                );
            }
            MdBlock::CodeBlock(code) => {
                if !first {
                    ui.add_space(10.0);
                }
                let code = code.trim_end().to_owned();
                egui::Frame::none()
                    .fill(ASTRAL_HEADER)
                    .stroke(Stroke::new(1.0, ASTRAL_CONTROL))
                    .rounding(Rounding::same(10.0))
                    .inner_margin(Margin::symmetric(14.0, 12.0))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.add(
                            egui::Label::new(
                                RichText::new(code)
                                    .font(theme::mono_font(12.0))
                                    .color(ASTRAL_CHIP_TEXT),
                            )
                            .wrap(),
                        );
                    });
            }
            MdBlock::Image { url, alt } => {
                if !first {
                    ui.add_space(12.0);
                }
                render_markdown_image(app, ui, &url, &alt, icon_paths);
                ui.add_space(4.0);
            }
            MdBlock::Rule => {
                ui.add_space(12.0);
                let (rect, _) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
                ui.painter()
                    .rect_filled(rect, Rounding::ZERO, ASTRAL_CONTROL);
                ui.add_space(12.0);
            }
        }
        first = false;
    }
}

fn render_markdown_image(
    app: &mut App,
    ui: &mut Ui,
    url: &str,
    alt: &str,
    icon_paths: Option<&std::collections::HashMap<String, String>>,
) {
    let max_width = ui.available_width().max(120.0);
    let texture = app.icon_texture_for(ui.ctx(), url).or_else(|| {
        let path = icon_paths?.get(url)?;
        app.texture_for(ui.ctx(), path)
    });
    if let Some(texture) = texture {
        let natural = app
            .texture_size(texture)
            .unwrap_or_else(|| vec2(max_width, max_width * 0.56));
        let aspect = if natural.y > 1.0 && natural.x > 1.0 {
            natural.x / natural.y
        } else {
            16.0 / 9.0
        };
        let mut width = max_width;
        let mut height = width / aspect;
        let max_height = max_width * 1.1;
        if height > max_height {
            height = max_height;
            width = height * aspect;
        }
        let (rect, resp) =
            ui.allocate_exact_size(vec2(width.max(80.0), height.max(60.0)), Sense::click());
        paint_rounded_texture(ui, rect, 10.0, texture, Color32::WHITE);
        ui.painter().rect_stroke(
            rect,
            Rounding::same(10.0),
            Stroke::new(
                1.0,
                if resp.hovered() {
                    ASTRAL_SURFACE_5
                } else {
                    ASTRAL_CONTROL
                },
            ),
        );
        let mut resp = resp;
        if !alt.trim().is_empty() {
            resp = resp.on_hover_text(alt.trim());
        }
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if resp.clicked() {
            ui.ctx().open_url(egui::OpenUrl::new_tab(url));
        }
    } else {
        let height = (max_width * 0.42).clamp(110.0, 220.0);
        let (rect, resp) =
            ui.allocate_exact_size(vec2(max_width, height), Sense::click());
        let t = ui.input(|i| i.time) as f32;
        let alpha = 0.05 + 0.04 * ((t * 2.0).sin() * 0.5 + 0.5);
        ui.painter().rect_filled(
            rect,
            Rounding::same(10.0),
            blend_color(Color32::WHITE, alpha, ASTRAL_ROW),
        );
        ui.painter().rect_stroke(
            rect,
            Rounding::same(10.0),
            Stroke::new(1.0, ASTRAL_CONTROL),
        );
        paint_icon(
            ui.painter(),
            Rect::from_center_size(rect.center(), vec2(24.0, 24.0)),
            Icon::Grid,
            theme::dim(),
            1.4,
        );
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(140));
        if resp.clicked() {
            ui.ctx().open_url(egui::OpenUrl::new_tab(url));
        }
    }
}

fn instance_page(app: &mut App, ui: &mut Ui) {
    if app.selected_instance().is_none() {
        app.go_home();
        return;
    }
    if let Some(inst) = app.selected_instance() {
        if !app.visible_instance_tabs(&inst).contains(&app.tab) {
            app.tab = InstanceTab::Content;
        }
    }

    let normal_style: egui::Style = ui.style().as_ref().clone();
    if app.tab == InstanceTab::Content
        && app
            .catalog
            .as_ref()
            .and_then(|catalog| catalog.project.as_ref())
            .is_some()
    {
        let Some(inst) = app.selected_instance() else {
            app.go_home();
            return;
        };
        ui.set_style(page_scroll_style(&normal_style));
        let scroll_id = ("catalog_page_scroll", inst.id.clone(), app.instance_view_epoch);
        if app.instance_scroll_reset {
            let id = ui.make_persistent_id(Id::new(&scroll_id));
            egui::scroll_area::State::default().store(ui.ctx(), id);
            app.instance_scroll_reset = false;
        }
        ScrollArea::vertical().drag_to_scroll(false)
            .id_salt(scroll_id)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_style(normal_style.clone());
                content_installer_page(app, ui, &inst);
            });
        ui.set_style(normal_style);
        return;
    }
    if app.tab == InstanceTab::Server
        || app.tab == InstanceTab::Files
        || app.tab == InstanceTab::Logs
    {
        ui.set_style(normal_style.clone());
        instance_page_body(app, ui);
        ui.set_style(normal_style);
        return;
    }

    ui.set_style(page_scroll_style(&normal_style));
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
    ScrollArea::vertical().drag_to_scroll(false)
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
                .unwrap_or(false)
                || app.launching.as_deref() == Some(inst.id.as_str());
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
                (tr("■  Stop"), theme::stop(), Color32::BLACK, true)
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

            if app.tab != InstanceTab::Content || app.catalog.is_some() {
                app.content_title_selection = None;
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
                InstanceTab::Screenshots => screenshots_tab(app, ui, &inst),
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
            Loader::Horizon => SvgIcon::Horizon,
            Loader::Vanilla => SvgIcon::Gamepad,
        };
        let loader = if inst.loader_version.is_empty() {
            inst.loader.name().to_owned()
        } else {
            format!("{} {}", inst.loader.name(), inst.loader_version)
        };
        segments.push((loader, MetaIcon::Svg(loader_icon)));
    }
    let live_playtime = app
        .running
        .as_ref()
        .filter(|running| running.instance_id == inst.id)
        .map(|running| running.started.elapsed().as_secs())
        .unwrap_or(0);
    let total_playtime = inst.playtime + live_playtime;
    let playtime = if total_playtime > 0 {
        format_playtime(total_playtime)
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

fn tab_icon(tab: InstanceTab) -> TabIcon {
    match tab {
        InstanceTab::Content => TabIcon::Svg(SvgIcon::Package),
        InstanceTab::Files => TabIcon::Svg(SvgIcon::FolderOpen),
        InstanceTab::Screenshots => TabIcon::Drawn(Icon::Image),
        InstanceTab::Worlds => TabIcon::Drawn(Icon::Globe),
        InstanceTab::Logs => TabIcon::Drawn(Icon::Terminal),
        InstanceTab::Server => TabIcon::Drawn(Icon::Server),
    }
}

fn tabs(app: &mut App, ui: &mut Ui) {
    let Some(inst) = app.selected_instance() else {
        return;
    };
    let visible = app.visible_instance_tabs(&inst);
    if !visible.contains(&app.tab) {
        app.tab = InstanceTab::Content;
    }
    let items: Vec<(&str, Option<TabIcon>)> = visible
        .iter()
        .map(|tab| (tab_name(*tab), Some(tab_icon(*tab))))
        .collect();
    let active = visible.iter().position(|tab| *tab == app.tab);
    let Some(index) = astral_tab_bar(app, ui, &items, active, None) else {
        return;
    };
    let Some(tab) = visible.get(index).copied() else {
        return;
    };
    if tab == InstanceTab::Content {
        app.invalidate_content_cache();
    }
    app.content_menu = None;
    app.content_sort_open = false;
    app.logs_fab_open = false;
    if app.tab != tab {
        app.instance_scroll_reset = true;
    }
    app.tab = tab;
}

fn toolbar(app: &mut App, ui: &mut Ui, inst: &Instance, content_count: usize) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        let browse_label = tr("Browse content");
        let browse_w = astral_toolbar_button_width(ui, browse_label);
        let search_w = (ui.available_width() - 34.0 - browse_w - 10.0).max(180.0);
        let hint = format!("{} {} {}...", tr("Search"), content_count, tr("projects"));
        let _ = search_field_with_clear(
            ui,
            "content_search",
            &mut app.mod_search,
            &hint,
            search_w,
            34.0,
        );

        if astral_svg_icon_button(app, ui, SvgIcon::FolderOpen, tr("Open folder")).clicked() {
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

fn astral_svg_icon_button(app: &mut App, ui: &mut Ui, icon: SvgIcon, tooltip: &str) -> Response {
    let (rect, _) = ui.allocate_exact_size(vec2(34.0, 34.0), Sense::hover());
    let resp = ui.interact(
        rect,
        Id::new((
            "astral_svg_icon_btn",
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
    let painter = ui.painter().with_clip_rect(rect);
    paint_svg_in_painter(
        app,
        &painter,
        Rect::from_center_size(rect.center(), vec2(16.0, 16.0)),
        icon,
        ASTRAL_WHITE,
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

fn handle_content_drop(app: &mut App, ui: &mut Ui, inst: &Instance) {
    let dropped = ui.ctx().input(|i| i.raw.dropped_files.clone());
    if dropped.is_empty() {
        return;
    }
    let instance_dir = app.paths.instance_dir(inst);
    let horizon = inst.loader.is_horizon();
    let sinytra = !horizon && crate::content_meta::has_sinytra_connector(&instance_dir);
    let mut imported = false;
    let mut pending = Vec::new();
    for file in dropped {
        let Some(path) = file.path.as_ref() else {
            continue;
        };
        if !path.is_file() {
            continue;
        }
        let Some(folder) = modrinth::classify_dropped_file(path) else {
            continue;
        };
        let folder = if horizon && folder == "mods" {
            "horizon-mods"
        } else {
            folder
        };
        let Some(file_name) = path.file_name() else {
            continue;
        };
        let target_dir = instance_dir.join(folder);
        let target = target_dir.join(file_name);
        if path == &target {
            continue;
        }
        if folder == "mods" && !horizon {
            if let Some(issue) = crate::content_meta::check_mod_compatible(
                path,
                inst.loader,
                &inst.mc,
                &inst.loader_version,
                sinytra,
            ) {
                let reason = match issue {
                    crate::content_meta::ModCompatIssue::Loader(required) => {
                        format!("{}: {}", tr("Requires loader"), required)
                    }
                    crate::content_meta::ModCompatIssue::Minecraft(required) => {
                        format!("{}: {}", tr("Requires Minecraft version"), required)
                    }
                    crate::content_meta::ModCompatIssue::LoaderVersion(required) => {
                        format!("{}: {}", tr("Requires loader version"), required)
                    }
                };
                pending.push(crate::app::DropPendingMod {
                    source: path.clone(),
                    target,
                    name: file_name.to_string_lossy().to_string(),
                    reason,
                });
                continue;
            }
        }
        if std::fs::create_dir_all(&target_dir).is_err() {
            continue;
        }
        if std::fs::copy(path, &target).is_ok() {
            imported = true;
        }
    }
    if imported {
        app.invalidate_content_cache();
        app.content_selected.clear();
        app.content_title_selection = None;
    }
    if !pending.is_empty() {
        app.drop_confirm = Some(crate::app::DropConfirmState { files: pending });
    }
}

fn content_tab(app: &mut App, ui: &mut Ui, inst: &Instance) {
    app.content_table_rect = None;
    handle_content_drop(app, ui, inst);
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_secs(1));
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
    let stale_selection = app.content_title_selection.as_ref().map_or(false, |sel| {
        sel.instance_id != inst.id || !cache.keys.contains(&sel.key)
    });
    if stale_selection {
        app.content_title_selection = None;
    }
    let copy_requested = ui.input(|i| {
        i.events
            .iter()
            .any(|e| matches!(e, egui::Event::Copy | egui::Event::Cut))
    });
    if copy_requested {
        if let Some(text) = app
            .content_title_selection
            .as_ref()
            .and_then(|sel| sel.selected_text())
        {
            ui.ctx().copy_text(text);
        }
    }
    let entries = &cache.entries;
    app.ensure_content_metadata(inst, entries);
    app.ensure_content_icons(entries);

    let rebuild_visible = app
        .content_visible_cache
        .as_ref()
        .map(|cache| {
            cache.instance_id != inst.id
                || cache.filter != app.content_filter
                || cache.sort != app.content_sort
                || cache.query != query
        })
        .unwrap_or(true);
    if rebuild_visible {
        let filter = app.content_filter;
        let sort = app.content_sort;
        let paths = &app.paths;
        let mut keyed: Vec<(usize, String, String, u64)> = entries
            .iter()
            .enumerate()
            .filter(|(_, entry)| filter.matches(entry))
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
                    content_modified_secs(paths, inst, entry),
                )
            })
            .collect();
        match sort {
            ContentSort::NameAsc => {
                keyed.sort_by(|a, b| a.1.cmp(&b.1).then(a.2.cmp(&b.2)));
            }
            ContentSort::NameDesc => {
                keyed.sort_by(|a, b| b.1.cmp(&a.1).then(b.2.cmp(&a.2)));
            }
            ContentSort::Newest => {
                keyed.sort_by(|a, b| {
                    b.3.cmp(&a.3)
                        .then(a.1.cmp(&b.1))
                        .then(a.2.cmp(&b.2))
                });
            }
            ContentSort::Oldest => {
                keyed.sort_by(|a, b| {
                    a.3.cmp(&b.3)
                        .then(a.1.cmp(&b.1))
                        .then(a.2.cmp(&b.2))
                });
            }
        }
        app.content_visible_cache = Some(Arc::new(ContentVisibleCache {
            instance_id: inst.id.clone(),
            filter,
            sort,
            query: query.clone(),
            indices: keyed.into_iter().map(|(index, _, _, _)| index).collect(),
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
        let no_content = query.is_empty() && app.content_filter.is_all();
        let rect = empty_state_card(
            ui,
            150.0,
            Icon::Grid,
            if no_content {
                tr("No content installed yet")
            } else {
                tr("Nothing matches your search")
            },
            if no_content {
                tr("Drop .jar files into the mods folder or install content")
            } else {
                ""
            },
        );
        app.content_table_rect = Some(rect.intersect(ui.clip_rect()));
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
    let mut title_menu_open = false;
    for position in first..last {
        let index = visible.indices[position];
        title_menu_open |=
            content_entry_row(app, ui, inst, &entries[index], position + 1 == count);
    }
    ui.add_space((count - last) as f32 * row_height);
    if app.content_title_selection.is_some()
        && !title_menu_open
        && ui.input(|i| i.pointer.button_pressed(egui::PointerButton::Primary))
    {
        let inside = app.content_title_selection.as_ref().map_or(false, |sel| {
            sel.instance_id == inst.id
                && ui
                    .input(|i| i.pointer.interact_pos())
                    .map_or(false, |pos| sel.rect.contains(pos))
        });
        if !inside {
            app.content_title_selection = None;
        }
    }
    let table_rect = Rect::from_min_max(
        pos2(table_left, table_top),
        pos2(table_right, list_top + count as f32 * row_height),
    );
    ui.painter().rect_stroke(
        table_rect,
        Rounding::same(14.0),
        Stroke::new(1.0, ASTRAL_CONTROL),
    );
    app.content_table_rect = Some(table_rect.intersect(ui.clip_rect()));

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

fn content_sort_def(sort: ContentSort) -> (SvgIcon, &'static str) {
    match sort {
        ContentSort::NameAsc => (SvgIcon::SortNameAsc, tr("Name (A-Z)")),
        ContentSort::NameDesc => (SvgIcon::SortNameDesc, tr("Name (Z-A)")),
        ContentSort::Newest => (SvgIcon::SortNewest, tr("Newest first")),
        ContentSort::Oldest => (SvgIcon::SortOldest, tr("Oldest first")),
    }
}

/// Sort button shared by the Content tab and the catalog browse header.
/// When `fixed_width` is set, the button stretches to that width (icon/label
/// on the left, chevron on the right) with the same Astral styling.
fn astral_sort_button(
    app: &mut App,
    ui: &mut Ui,
    icon: SvgIcon,
    label: &str,
    open: bool,
    fixed_width: Option<f32>,
) -> (Rect, bool) {
    let galley = ui.fonts(|fonts| {
        fonts.layout_no_wrap(label.to_owned(), theme::semi_font(11.5), theme::text())
    });
    let width = fixed_width.unwrap_or(10.0 + 15.0 + 6.0 + galley.size().x + 6.0 + 10.0 + 10.0);
    let (rect, response) = ui.allocate_exact_size(vec2(width, 28.0), Sense::click());
    let fill = if open || response.hovered() {
        Color32::from_rgb(37, 37, 43)
    } else {
        ASTRAL_CONTROL
    };
    ui.painter().rect_filled(rect, Rounding::same(8.0), fill);
    ui.painter().rect_stroke(
        rect,
        Rounding::same(8.0),
        Stroke::new(1.0, ASTRAL_CONTROL),
    );
    let icon_rect = Rect::from_center_size(
        pos2(rect.left() + 10.0 + 7.5, rect.center().y),
        vec2(15.0, 15.0),
    );
    paint_svg_in_painter(app, ui.painter(), icon_rect, icon, theme::muted());
    ui.painter().galley(
        pos2(
            icon_rect.right() + 6.0,
            rect.center().y - galley.size().y / 2.0,
        ),
        galley,
        theme::text(),
    );
    paint_icon(
        ui.painter(),
        Rect::from_center_size(
            pos2(rect.right() - 10.0 - 5.0, rect.center().y),
            vec2(10.0, 10.0),
        ),
        Icon::ChevronDown,
        theme::muted(),
        1.4,
    );
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    (rect, response.clicked())
}

fn sort_button(app: &mut App, ui: &mut Ui, sort: ContentSort, open: bool) -> (Rect, bool) {
    let (icon, label) = content_sort_def(sort);
    astral_sort_button(app, ui, icon, label, open, None)
}

/// Dropdown menu shared by the Content tab sort and the catalog sort.
/// Returns the chosen item index (if any) and the next open state.
fn astral_sort_menu(
    app: &mut App,
    ctx: &egui::Context,
    id_salt: &str,
    items: &[(bool, SvgIcon, &str)],
    anchor: Rect,
    open: bool,
    menu_width: f32,
) -> (Option<usize>, bool) {
    let width = menu_width;
    let row_height = 34.0;
    let padding = 6.0;
    let height = items.len() as f32 * row_height + padding * 2.0;
    let screen = ctx.screen_rect();
    let y = anchor.bottom() + 6.0;
    let y = if y + height > screen.bottom() - 8.0 {
        (anchor.top() - 6.0 - height).max(screen.top() + 8.0)
    } else {
        y
    };
    let x = anchor
        .left()
        .min(screen.right() - width - 8.0)
        .max(8.0);
    let mut chosen = None;
    let area = egui::Area::new(Id::new(id_salt))
        .order(egui::Order::Foreground)
        .fixed_pos(pos2(x, y))
        .show(ctx, |ui| {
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
                    for (index, (active, icon, label)) in items.iter().enumerate() {
                        let active = *active;
                        let (rect, response) =
                            ui.allocate_exact_size(vec2(item_width, row_height), Sense::click());
                        if response.hovered() {
                            ui.painter()
                                .rect_filled(rect, Rounding::same(7.0), theme::card_hover());
                        }
                        let color = if response.hovered() || active {
                            theme::text()
                        } else {
                            theme::muted()
                        };
                        paint_svg_in_painter(
                            app,
                            ui.painter(),
                            Rect::from_center_size(
                                pos2(rect.left() + 18.0, rect.center().y),
                                vec2(16.0, 16.0),
                            ),
                            *icon,
                            color,
                        );
                        ui.painter().text(
                            pos2(rect.left() + 38.0, rect.center().y),
                            Align2::LEFT_CENTER,
                            *label,
                            theme::semi_font(12.0),
                            theme::text(),
                        );
                        if active {
                            paint_icon(
                                ui.painter(),
                                Rect::from_center_size(
                                    pos2(rect.right() - 16.0, rect.center().y),
                                    vec2(12.0, 12.0),
                                ),
                                Icon::Check,
                                theme::accent(),
                                1.6,
                            );
                        }
                        if response.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if response.clicked() {
                            chosen = Some(index);
                        }
                    }
                });
        });
    let menu_rect = area.response.rect;
    if let Some(index) = chosen {
        return (Some(index), false);
    }
    if ctx.input(|i| i.pointer.any_pressed()) {
        if let Some(pos) = ctx.input(|i| i.pointer.interact_pos()) {
            if !menu_rect.contains(pos) && !anchor.contains(pos) {
                return (None, false);
            }
        }
    }
    if ctx.input(|i| i.key_pressed(egui::Key::Escape))
        || ctx.input(|i| i.raw_scroll_delta != egui::Vec2::ZERO)
    {
        return (None, false);
    }
    (None, open)
}

/// Draws the Content tab sort dropdown menu and returns the chosen sort plus the next open state.
fn sort_menu(
    app: &mut App,
    ctx: &egui::Context,
    id_salt: &str,
    current: ContentSort,
    anchor: Rect,
    open: bool,
) -> (Option<ContentSort>, bool) {
    let sorts = [
        ContentSort::NameAsc,
        ContentSort::NameDesc,
        ContentSort::Newest,
        ContentSort::Oldest,
    ];
    let entries: Vec<(bool, SvgIcon, &str)> = sorts
        .iter()
        .map(|sort| {
            let (icon, label) = content_sort_def(*sort);
            (current == *sort, icon, label)
        })
        .collect();
    let (chosen, next_open) = astral_sort_menu(app, ctx, id_salt, &entries, anchor, open, 204.0);
    (chosen.map(|index| sorts[index]), next_open)
}

/// Catalog sort definition (icon + localized label), matching the Content tab sort element.
fn catalog_sort_def(sort: crate::app::CatalogSort) -> (SvgIcon, &'static str) {
    match sort {
        crate::app::CatalogSort::Relevance => (SvgIcon::SortNameAsc, tr("Relevance")),
        crate::app::CatalogSort::Downloads => (SvgIcon::Download, tr("Downloads")),
        crate::app::CatalogSort::Newest => (SvgIcon::SortNewest, tr("Newest")),
        crate::app::CatalogSort::Updated => (SvgIcon::Clock, tr("Updated")),
    }
}

fn content_filters(app: &mut App, ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    let mut sort_rect = Rect::NOTHING;
    let mut sort_clicked = false;
    let mut changed = false;
    let sort = app.content_sort;
    let open = app.content_sort_open;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        let (rect, clicked) = sort_button(app, ui, sort, open);
        sort_rect = rect;
        sort_clicked = clicked;
        if content_filter_chip(ui, tr("All"), app.content_filter.is_all()).clicked() {
            app.content_filter = ContentFilter::ALL;
            changed = true;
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
                changed = true;
            }
        }
    });
    if sort_clicked {
        app.content_sort_open = !app.content_sort_open;
    }
    if app.content_sort_open {
        let sort = app.content_sort;
        let open = app.content_sort_open;
        let (chosen, next_open) =
            sort_menu(app, &ctx, "content_sort_menu", sort, sort_rect, open);
        if let Some(new_sort) = chosen {
            app.content_sort = new_sort;
            changed = true;
        }
        app.content_sort_open = next_open;
    }
    if changed {
        app.data.content_sort = app.content_sort.code().to_owned();
        app.data.content_filter = app.content_filter.bits();
        app.save();
    }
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
    let (rect, response) = ui.allocate_exact_size(vec2(width, 28.0), Sense::click());
    let fill = if active {
        ASTRAL_CHIP_ACTIVE
    } else if response.hovered() {
        Color32::from_rgb(37, 37, 43)
    } else {
        ASTRAL_CONTROL
    };
    ui.painter().rect_filled(rect, Rounding::same(8.0), fill);
    ui.painter().rect_stroke(
        rect,
        Rounding::same(8.0),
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
                        
                    }
                    if content_text_action(ui, tr("Enable"), theme::accent()).clicked() {
                        for entry in selected {
                            let _ =
                                modrinth::set_enabled(&app.paths, inst, &entry.project_id, true);
                        }
                        app.content_selected.clear();
                        app.invalidate_content_cache();
                        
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
) -> bool {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 58.0), Sense::hover());
    let actions_left = rect.right() - 140.0;
    let hovered = ui.rect_contains_pointer(rect)
        && ui
            .input(|i| i.pointer.interact_pos())
            .map_or(false, |pos| pos.x < actions_left);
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
                ASTRAL_ROW_HOVER_SELECTED
            } else {
                ASTRAL_ROW_SELECTED
            }
        } else if hovered {
            ASTRAL_ROW_HOVER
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

    let linked = !entry.project_id.is_empty() && !entry.project_id.starts_with("local:");
    let open_rect = Rect::from_min_max(
        pos2(rect.left() + 40.0, rect.top()),
        pos2(actions_left, rect.bottom()),
    );
    let open = ui.interact(
        open_rect,
        Id::new(("content_open", key.as_str())),
        Sense::click(),
    );

    let text_left = icon_rect.right() + 12.0;
    let text_right = rect.right() - 144.0;
    let title_clip = Rect::from_min_max(
        pos2(text_left, rect.top() + 7.0),
        pos2(text_right, rect.top() + 31.0),
    );
    let title_color = if entry.enabled {
        theme::text()
    } else {
        ASTRAL_TEXT_MUTED
    };
    let title_galley =
        painter.layout_no_wrap(entry.title.clone(), theme::semi_font(13.5), title_color);
    let galley_pos = pos2(
        text_left,
        rect.top() + 19.0 - title_galley.size().y * 0.5,
    );
    let title_rect = Rect::from_min_size(galley_pos, title_galley.size()).intersect(title_clip);
    let title_response = ui.interact(
        title_rect,
        Id::new(("content_title", key.as_str())),
        Sense::click_and_drag(),
    );
    let pointer_pos = ui.input(|i| i.pointer.interact_pos());
    let title_hovered = pointer_pos.map_or(false, |p| title_rect.contains(p));
    if title_hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Text);
    }
    let char_count = entry.title.chars().count();
    let char_at = |pos: egui::Pos2| -> usize {
        title_galley
            .cursor_from_pos(pos - galley_pos)
            .ccursor
            .index
            .min(char_count)
    };
    let primary_pressed = ui.input(|i| i.pointer.button_pressed(egui::PointerButton::Primary));
    let primary_down = ui.input(|i| i.pointer.button_down(egui::PointerButton::Primary));
    let matches_title = |sel: &crate::app::ContentTitleSelection| {
        sel.instance_id == inst.id && sel.key == key
    };
    if title_hovered && primary_pressed {
        if let Some(pos) = pointer_pos {
            let index = char_at(pos);
            app.content_title_selection = Some(crate::app::ContentTitleSelection {
                instance_id: inst.id.clone(),
                key: key.clone(),
                title: entry.title.clone(),
                anchor: index,
                focus: index,
                rect: title_rect,
            });
        }
    }
    if primary_down && !primary_pressed {
        if let Some(pos) = pointer_pos {
            let index = char_at(pos);
            if let Some(sel) = app
                .content_title_selection
                .as_mut()
                .filter(|sel| matches_title(sel))
            {
                sel.focus = index;
                sel.rect = title_rect;
            }
        }
    }
    if title_response.triple_clicked() {
        app.content_title_selection = Some(crate::app::ContentTitleSelection {
            instance_id: inst.id.clone(),
            key: key.clone(),
            title: entry.title.clone(),
            anchor: 0,
            focus: char_count,
            rect: title_rect,
        });
    } else if title_response.double_clicked() {
        if let Some(pos) = pointer_pos {
            let chars: Vec<char> = entry.title.chars().collect();
            let mut index = char_at(pos).min(chars.len());
            if index >= chars.len() && index > 0 {
                index = chars.len() - 1;
            }
            if index < chars.len() && !chars[index].is_whitespace() {
                let mut start = index;
                while start > 0 && !chars[start - 1].is_whitespace() {
                    start -= 1;
                }
                let mut end = index + 1;
                while end < chars.len() && !chars[end].is_whitespace() {
                    end += 1;
                }
                app.content_title_selection = Some(crate::app::ContentTitleSelection {
                    instance_id: inst.id.clone(),
                    key: key.clone(),
                    title: entry.title.clone(),
                    anchor: start,
                    focus: end,
                    rect: title_rect,
                });
            }
        }
    }
    let selected_text = app
        .content_title_selection
        .as_ref()
        .filter(|sel| matches_title(sel))
        .and_then(|sel| sel.selected_text());
    let menu_open = title_response.context_menu_opened();
    let mut select_all_requested = false;
    title_response.context_menu(|ui| {
        if ui.button(tr("Copy")).clicked() {
            let text = selected_text
                .clone()
                .unwrap_or_else(|| entry.title.clone());
            ui.ctx().copy_text(text);
            ui.close_menu();
        }
        if ui.button(tr("Select all")).clicked() {
            select_all_requested = true;
            ui.close_menu();
        }
    });
    if select_all_requested {
        app.content_title_selection = Some(crate::app::ContentTitleSelection {
            instance_id: inst.id.clone(),
            key: key.clone(),
            title: entry.title.clone(),
            anchor: 0,
            focus: char_count,
            rect: title_rect,
        });
    }
    if let Some(sel) = app
        .content_title_selection
        .as_ref()
        .filter(|sel| matches_title(sel))
    {
        let (start, end) = sel.range();
        if start < end {
            let start_rect =
                title_galley.pos_from_ccursor(egui::text::CCursor::new(start.min(char_count)));
            let end_rect =
                title_galley.pos_from_ccursor(egui::text::CCursor::new(end.min(char_count)));
            let highlight = Rect::from_min_max(
                pos2(
                    galley_pos.x + start_rect.left(),
                    galley_pos.y + start_rect.top(),
                ),
                pos2(
                    galley_pos.x + end_rect.left(),
                    galley_pos.y + end_rect.bottom(),
                ),
            );
            painter.with_clip_rect(title_clip).rect_filled(
                highlight,
                Rounding::ZERO,
                ui.visuals().selection.bg_fill,
            );
        }
    }
    painter
        .with_clip_rect(title_clip)
        .galley(galley_pos, title_galley.clone(), title_color);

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

    if open.hovered() && linked && !title_hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if open.clicked() && linked {
        app.open_content_project(&inst.id, entry);
    }

    if !title_hovered {
        response.on_hover_text(entry.file_name.clone());
    }
    menu_open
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

fn content_modified_secs(
    paths: &crate::model::Paths,
    inst: &Instance,
    entry: &modrinth::ContentEntry,
) -> u64 {
    let folder = if inst.loader.is_horizon() && entry.project_type == "mod" {
        "horizon-mods"
    } else {
        modrinth::content_dir(&entry.project_type)
    };
    let file_name = if entry.enabled {
        entry.file_name.clone()
    } else {
        format!("{}.disabled", entry.file_name)
    };
    std::fs::metadata(paths.instance_dir(inst).join(folder).join(file_name))
        .and_then(|meta| meta.modified())
        .ok()
        .and_then(|time| {
            time.duration_since(std::time::UNIX_EPOCH)
                .ok()
                .map(|duration| duration.as_secs())
        })
        .unwrap_or(0)
}

fn content_file_path(
    app: &App,
    inst: &Instance,
    entry: &modrinth::ContentEntry,
) -> std::path::PathBuf {
    let folder = if inst.loader.is_horizon() && entry.project_type == "mod" {
        "horizon-mods"
    } else {
        match entry.project_type.as_str() {
            "resourcepack" => "resourcepacks",
            "shader" => "shaderpacks",
            "datapack" => "datapacks",
            _ => "mods",
        }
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
        if files_square_svg_button(app, ui, SvgIcon::FolderOpen, true)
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
    painter.rect_filled(rect, Rounding::same(12.0), ASTRAL_ROW);
    painter.rect_stroke(
        rect,
        Rounding::same(12.0),
        Stroke::new(1.0, ASTRAL_CONTROL),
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
        ScrollArea::vertical().drag_to_scroll(false)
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
        painter.rect_filled(rect, Rounding::same(7.0), ASTRAL_ROW_HOVER);
    }
    let row_icon_rect =
        Rect::from_center_size(pos2(rect.left() + 18.0, rect.center().y), vec2(17.0, 17.0));
    if item.is_dir {
        paint_svg_in_painter(app, &painter, row_icon_rect, SvgIcon::FolderOpen, theme::accent());
    } else {
        paint_icon(&painter, row_icon_rect, Icon::File, theme::muted(), 1.5);
    }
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
        theme::stop_hover()
    } else {
        theme::red()
    };
    ui.painter().rect_filled(rect, Rounding::same(9.0), fill);
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        theme::semi_font(12.5),
        Color32::BLACK,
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
                Some(HeaderIcon::Svg(SvgIcon::FolderOpen)),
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
            if app.files_create_folder(&inst, &value).is_ok() {
                app.files_new_folder = None;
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
            if app.files_rename_entry(&inst, &from, &value).is_ok() {
                app.files_rename = None;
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
            let _ = app.files_delete_entry(&inst, &target);
            app.files_delete = None;
        } else if cancel || close {
            app.files_delete = None;
        }
    }
}

fn empty_state_card(ui: &mut Ui, height: f32, icon: Icon, title: &str, hint: &str) -> Rect {
    let (rect, _) =
        ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, Rounding::same(14.0), ASTRAL_ROW);
    painter.rect_stroke(
        rect,
        Rounding::same(14.0),
        Stroke::new(1.0, ASTRAL_CONTROL),
    );
    let has_hint = !hint.is_empty();
    let (icon_dy, title_dy) = if has_hint {
        (-26.0, 12.0)
    } else {
        (-12.0, 22.0)
    };
    paint_icon(
        painter,
        Rect::from_center_size(
            pos2(rect.center().x, rect.center().y + icon_dy),
            vec2(30.0, 30.0),
        ),
        icon,
        ASTRAL_ICON,
        1.5,
    );
    painter.text(
        pos2(rect.center().x, rect.center().y + title_dy),
        Align2::CENTER_CENTER,
        title,
        theme::semi_font(15.0),
        theme::text(),
    );
    if has_hint {
        painter.text(
            pos2(rect.center().x, rect.center().y + 34.0),
            Align2::CENTER_CENTER,
            hint,
            theme::regular_font(12.0),
            theme::muted(),
        );
    }
    rect
}

#[derive(Clone, Copy)]
enum ScreenshotAction {
    Copy,
    Reveal,
    Delete,
}

fn screenshots_tab(app: &mut App, ui: &mut Ui, inst: &Instance) {
    app.ensure_screenshots(inst);
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_millis(350));
    let dir = app.paths.instance_dir(inst).join("screenshots");
    let ctx = ui.ctx().clone();

    let sort = app.screenshot_sort;
    let sort_open = app.screenshot_sort_open;
    let mut sort_rect = Rect::NOTHING;
    let mut sort_clicked = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        let sort_label = content_sort_def(sort).1;
        let sort_w = {
            let text_w = ui
                .fonts(|fonts| {
                    fonts.layout_no_wrap(sort_label.to_owned(), theme::semi_font(11.5), theme::text())
                })
                .size()
                .x;
            10.0 + 15.0 + 6.0 + text_w + 6.0 + 10.0 + 10.0
        };
        let search_w = (ui.available_width() - sort_w - 34.0 - 10.0).max(160.0);
        let hint = format!("{}…", tr("Search screenshots"));
        let _ = search_field_with_clear(
            ui,
            "screenshot_search",
            &mut app.screenshot_search,
            &hint,
            search_w,
            34.0,
        );
        let (rect, clicked) = sort_button(app, ui, sort, sort_open);
        sort_rect = rect;
        sort_clicked = clicked;
        if astral_svg_icon_button(app, ui, SvgIcon::FolderOpen, tr("Open folder")).clicked() {
            open_folder(&dir);
        }
    });
    if sort_clicked {
        app.screenshot_sort_open = !app.screenshot_sort_open;
    }
    if app.screenshot_sort_open {
        let current = app.screenshot_sort;
        let open = app.screenshot_sort_open;
        let (chosen, next_open) =
            sort_menu(app, &ctx, "screenshot_sort_menu", current, sort_rect, open);
        if let Some(new_sort) = chosen {
            app.screenshot_sort = new_sort;
            app.data.screenshot_sort = new_sort.code().to_owned();
            app.save();
        }
        app.screenshot_sort_open = next_open;
    }
    ui.add_space(10.0);

    let all_files: Vec<crate::app::ScreenshotItem> = app
        .screenshots
        .as_ref()
        .filter(|cache| cache.instance_id == inst.id)
        .map(|cache| cache.files.clone())
        .unwrap_or_default();
    let total = all_files.len();
    let query = app.screenshot_search.trim().to_lowercase();
    let mut filtered: Vec<crate::app::ScreenshotItem> = all_files
        .into_iter()
        .filter(|item| query.is_empty() || item.name.to_lowercase().contains(&query))
        .collect();
    match app.screenshot_sort {
        ContentSort::NameAsc => {
            filtered.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        }
        ContentSort::NameDesc => {
            filtered.sort_by(|a, b| b.name.to_lowercase().cmp(&a.name.to_lowercase()))
        }
        ContentSort::Newest => {
            filtered.sort_by(|a, b| b.modified.cmp(&a.modified).then(a.name.cmp(&b.name)))
        }
        ContentSort::Oldest => {
            filtered.sort_by(|a, b| a.modified.cmp(&b.modified).then(a.name.cmp(&b.name)))
        }
    }

    if filtered.is_empty() {
        if total == 0 {
            let _ = empty_state_card(
                ui,
                150.0,
                Icon::Image,
                tr("No screenshots yet"),
                tr("Press F2 in game to take a screenshot"),
            );
        } else {
            let _ = empty_state_card(
                ui,
                150.0,
                Icon::Image,
                tr("Nothing matches your search"),
                "",
            );
        }
        return;
    }

    let avail = ui.available_width();
    let cols: usize = if avail >= 820.0 {
        3
    } else if avail >= 480.0 {
        2
    } else {
        1
    };
    let gap = 12.0;
    let card_w = ((avail - gap * (cols as f32 - 1.0)) / cols as f32)
        .floor()
        .max(140.0);
    let image_w = (card_w - 12.0).max(10.0);
    let image_h = (image_w * 9.0 / 16.0).max(84.0);
    let caption_h = 58.0;
    let card_h = 6.0 + image_h + caption_h;
    let row_h = card_h + gap;
    let rows = (filtered.len() + cols - 1) / cols;
    let list_top = ui.cursor().top();
    let clip = ui.clip_rect();
    let first_row =
        (((clip.top() - list_top) / row_h).floor() as isize).clamp(0, rows as isize) as usize;
    let last_row =
        (((clip.bottom() - list_top) / row_h).ceil() as isize).clamp(0, rows as isize) as usize;
    let first_row = first_row.saturating_sub(1);
    let last_row = (last_row + 1).min(rows);
    ui.add_space(first_row as f32 * row_h);

    let mut menu_anchor: Option<(String, Rect)> = None;
    let mut toggle_menu: Option<String> = None;
    let mut open_viewer: Option<(String, String)> = None;
    for row in first_row..last_row {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for col in 0..cols {
                let index = row * cols + col;
                if index >= filtered.len() {
                    break;
                }
                let item = &filtered[index];
                let (card, resp) = ui.allocate_exact_size(vec2(card_w, card_h), Sense::click());
                let hovered = resp.hovered();
                ui.painter().rect_filled(
                    card,
                    Rounding::same(12.0),
                    if hovered { ASTRAL_ROW_HOVER } else { ASTRAL_ROW },
                );
                ui.painter().rect_stroke(
                    card,
                    Rounding::same(12.0),
                    Stroke::new(1.0, ASTRAL_CONTROL),
                );
                let image_rect =
                    Rect::from_min_size(card.min + vec2(6.0, 6.0), vec2(image_w, image_h));
                if let Some(texture) = app.screenshot_thumb(&item.path, 640) {
                    paint_rounded_texture(ui, image_rect, 8.0, texture, Color32::WHITE);
                } else {
                    ui.painter()
                        .rect_filled(image_rect, Rounding::same(8.0), ASTRAL_HEADER);
                    paint_icon(
                        ui.painter(),
                        Rect::from_center_size(image_rect.center(), vec2(26.0, 26.0)),
                        Icon::Image,
                        ASTRAL_ICON,
                        1.5,
                    );
                }
                let caption_top = image_rect.bottom();
                let caption_center = caption_top + caption_h / 2.0;
                let menu_rect = Rect::from_center_size(
                    pos2(card.left() + 8.0 + 13.0, caption_center),
                    vec2(26.0, 26.0),
                );
                let menu_resp = ui.interact(
                    menu_rect,
                    Id::new(("screenshot_menu_btn", item.path.as_str())),
                    Sense::click(),
                );
                let menu_open = app.screenshot_menu.as_deref() == Some(item.path.as_str());
                if menu_open || menu_resp.hovered() {
                    ui.painter().rect_filled(
                        menu_rect,
                        Rounding::same(7.0),
                        if menu_open {
                            ASTRAL_CONTROL
                        } else {
                            ASTRAL_ROW_HOVER
                        },
                    );
                }
                paint_svg_in_painter(
                    app,
                    ui.painter(),
                    Rect::from_center_size(menu_rect.center(), vec2(16.0, 16.0)),
                    SvgIcon::More,
                    if menu_open || menu_resp.hovered() {
                        theme::text()
                    } else {
                        ASTRAL_ICON
                    },
                );
                if menu_resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if menu_resp.clicked() {
                    toggle_menu = Some(if menu_open {
                        String::new()
                    } else {
                        item.path.clone()
                    });
                }
                if menu_open {
                    menu_anchor = Some((item.path.clone(), menu_rect));
                }
                let text_left = menu_rect.right() + 6.0;
                let text_clip = Rect::from_min_max(
                    pos2(text_left, caption_top),
                    pos2(card.right() - 8.0, card.bottom() - 2.0),
                );
                let text_painter = ui.painter().with_clip_rect(text_clip);
                text_painter.text(
                    pos2(text_left, caption_center - 9.0),
                    Align2::LEFT_CENTER,
                    &item.name,
                    theme::regular_font(11.0),
                    theme::text(),
                );
                text_painter.text(
                    pos2(text_left, caption_center + 9.0),
                    Align2::LEFT_CENTER,
                    format_relative(item.modified),
                    theme::regular_font(9.5),
                    theme::muted(),
                );
                if hovered || menu_resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if resp.clicked()
                    && !menu_resp.clicked()
                    && !menu_resp.hovered()
                    && app.screenshot_menu.is_none()
                {
                    open_viewer = Some((item.path.clone(), item.name.clone()));
                }
            }
        });
        ui.add_space(gap);
    }
    ui.add_space((rows - last_row) as f32 * row_h);

    if let Some(open_path) = app.screenshot_menu.clone() {
        let anchor_visible = menu_anchor
            .as_ref()
            .map(|(path, _)| path == &open_path)
            .unwrap_or(false);
        if !anchor_visible && ctx.input(|i| i.raw_scroll_delta != egui::Vec2::ZERO) {
            app.screenshot_menu = None;
        }
    }
    if let Some(path) = toggle_menu {
        app.screenshot_menu = if path.is_empty() { None } else { Some(path) };
    }
    if let Some((path, name)) = open_viewer {
        app.screenshot_menu = None;
        app.image_viewer = Some(crate::app::ImageViewerState {
            path: path.clone(),
            name,
            zoom: 1.0,
            offset: vec2(0.0, 0.0),
        });
        let _ = app.viewer_texture(&path);
    }
    if let Some((path, anchor)) = menu_anchor {
        if let Some(action) = screenshot_menu_overlay(app, &ctx, anchor) {
            app.screenshot_menu = None;
            match action {
                ScreenshotAction::Copy => {
                    app.copy_screenshot_image(&ctx, &path);
                }
                ScreenshotAction::Reveal => {
                    crate::model::reveal_path(std::path::Path::new(&path));
                }
                ScreenshotAction::Delete => {
                    let name = std::path::Path::new(&path)
                        .file_name()
                        .and_then(|name| name.to_str())
                        .unwrap_or_default()
                        .to_owned();
                    app.screenshot_delete = Some(crate::app::ScreenshotDeleteRequest { path, name });
                }
            }
        }
    }
}

fn screenshot_menu_overlay(
    app: &mut App,
    ctx: &egui::Context,
    anchor: Rect,
) -> Option<ScreenshotAction> {
    let items = [
        (ScreenshotAction::Copy, SvgIcon::Copy, tr("Copy"), false),
        (
            ScreenshotAction::Reveal,
            SvgIcon::FolderOpen,
            tr("Show in folder"),
            false,
        ),
        (ScreenshotAction::Delete, SvgIcon::Trash, tr("Delete"), true),
    ];
    let width = 204.0;
    let row_h = 34.0;
    let padding = 6.0;
    let height = items.len() as f32 * row_h + padding * 2.0 + 5.0;
    let screen = ctx.screen_rect();
    let mut y = anchor.bottom() + 4.0;
    if y + height > screen.bottom() - 8.0 {
        y = (anchor.top() - 4.0 - height).max(screen.top() + 8.0);
    }
    let x = anchor
        .left()
        .min(screen.right() - width - 8.0)
        .max(8.0);
    let mut chosen = None;
    let area = egui::Area::new(Id::new("screenshot_menu"))
        .order(egui::Order::Foreground)
        .fixed_pos(pos2(x, y))
        .show(ctx, |ui| {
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
                    for (index, (action, icon, label, danger)) in items.iter().enumerate() {
                        if index == 2 {
                            let (sep, _) =
                                ui.allocate_exact_size(vec2(item_width, 1.0), Sense::hover());
                            ui.painter().hline(
                                sep.x_range(),
                                sep.center().y,
                                Stroke::new(1.0, ASTRAL_CONTROL),
                            );
                            ui.add_space(4.0);
                        }
                        let (rect, response) =
                            ui.allocate_exact_size(vec2(item_width, row_h), Sense::click());
                        if response.hovered() {
                            ui.painter()
                                .rect_filled(rect, Rounding::same(7.0), theme::card_hover());
                        }
                        let color = if *danger {
                            theme::red()
                        } else if response.hovered() {
                            theme::text()
                        } else {
                            theme::muted()
                        };
                        paint_svg_in_painter(
                            app,
                            ui.painter(),
                            Rect::from_center_size(
                                pos2(rect.left() + 18.0, rect.center().y),
                                vec2(16.0, 16.0),
                            ),
                            *icon,
                            color,
                        );
                        ui.painter().text(
                            pos2(rect.left() + 38.0, rect.center().y),
                            Align2::LEFT_CENTER,
                            *label,
                            theme::semi_font(12.0),
                            if *danger { theme::red() } else { theme::text() },
                        );
                        if response.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if response.clicked() {
                            chosen = Some(*action);
                        }
                    }
                });
        });
    let menu_rect = area.response.rect;
    if let Some(action) = chosen {
        return Some(action);
    }
    if ctx.input(|i| i.pointer.any_pressed()) {
        if let Some(pos) = ctx.input(|i| i.pointer.interact_pos()) {
            if !menu_rect.contains(pos) && !anchor.contains(pos) {
                app.screenshot_menu = None;
            }
        }
    }
    if ctx.input(|i| i.key_pressed(egui::Key::Escape))
        || ctx.input(|i| i.raw_scroll_delta != egui::Vec2::ZERO)
    {
        app.screenshot_menu = None;
    }
    None
}

fn screenshot_delete_overlay(app: &mut App, ctx: &egui::Context) {
    let Some(request) = app.screenshot_delete.clone() else {
        return;
    };
    let mut confirm = false;
    let mut cancel = false;
    modal_overlay(app, ctx, 480.0, 270.0, |ui, app| {
        if modal_header(
            app,
            ui,
            tr("Delete screenshot"),
            Some(HeaderIcon::Svg(SvgIcon::Trash)),
        ) {
            cancel = true;
            return;
        }
        ui.add_space(14.0);
        modal_hpadding(ui, |ui| {
            ui.label(
                RichText::new(&request.name)
                    .font(theme::semi_font(12.5))
                    .color(theme::muted()),
            );
            ui.add_space(8.0);
            ui.label(
                RichText::new(tr("Are you sure?"))
                    .font(theme::semi_font(15.0))
                    .color(theme::text()),
            );
            ui.add_space(10.0);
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
                    Color32::BLACK,
                    Some(("confirm_screenshot_delete", "")),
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
        let _ = app.delete_screenshot_file(&request.path);
        app.screenshot_delete = None;
    } else if cancel {
        app.screenshot_delete = None;
    }
}

fn viewer_icon_button(
    app: &mut App,
    ui: &mut Ui,
    painter: &egui::Painter,
    rect: Rect,
    icon: SvgIcon,
    id: &str,
    tooltip: &str,
) -> bool {
    let resp = ui.interact(rect, Id::new(id), Sense::click());
    if resp.hovered() {
        painter.rect_filled(rect, Rounding::same(8.0), theme::card_hover());
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    paint_svg_in_painter(
        app,
        painter,
        Rect::from_center_size(rect.center(), vec2(16.0, 16.0)),
        icon,
        if resp.hovered() {
            theme::text()
        } else {
            theme::muted()
        },
    );
    let clicked = resp.clicked();
    if !tooltip.is_empty() {
        let _ = resp.on_hover_text(tooltip);
    }
    clicked
}

fn image_viewer_overlay(app: &mut App, ctx: &egui::Context) {
    let Some(mut viewer) = app.image_viewer.clone() else {
        return;
    };
    let screen = ctx.screen_rect();
    let _ = app.viewer_texture(&viewer.path);
    let full_key = format!("full:{}", viewer.path);
    let thumb_key = format!("thumb:640:{}", viewer.path);
    let (tex_id, tex_size) = if let Some(texture) = app.textures.get(&full_key) {
        (Some(texture.id()), texture.size_vec2())
    } else if let Some(texture) = app.textures.get(&thumb_key) {
        (Some(texture.id()), texture.size_vec2())
    } else {
        (None, vec2(16.0, 9.0))
    };

    let mut close = ctx.input(|i| i.key_pressed(egui::Key::Escape));
    let mut zoom = viewer.zoom;
    let mut offset = viewer.offset;

    egui::Area::new(Id::new("image_viewer"))
        .order(egui::Order::Foreground)
        .fixed_pos(screen.min)
        .interactable(true)
        .show(ctx, |ui| {
            let (full, _) = ui.allocate_exact_size(screen.size(), Sense::hover());
            let painter = ui.painter().clone();
            painter.rect_filled(
                full,
                Rounding::ZERO,
                Color32::from_rgba_unmultiplied(4, 5, 7, 242),
            );
            let bar = Rect::from_min_size(full.min, vec2(full.width(), 56.0));
            painter.hline(
                bar.x_range(),
                bar.bottom() - 0.5,
                Stroke::new(1.0, ASTRAL_CONTROL),
            );
            painter.text(
                pos2(bar.left() + 22.0, bar.center().y),
                Align2::LEFT_CENTER,
                &viewer.name,
                theme::semi_font(13.5),
                theme::text(),
            );

            let button_y = bar.center().y - 17.0;
            let close_rect =
                Rect::from_min_size(pos2(bar.right() - 16.0 - 34.0, button_y), vec2(34.0, 34.0));
            if viewer_icon_button(app, ui, &painter, close_rect, SvgIcon::X, "viewer_close", tr("Close")) {
                close = true;
            }

            let zoom_label = format!("{:.0}%", zoom * 100.0);
            let zoom_w = 62.0;
            let reset_x = close_rect.left() - 6.0 - zoom_w;
            let reset_rect = Rect::from_min_size(pos2(reset_x, button_y), vec2(zoom_w, 34.0));
            let reset_resp = ui.interact(reset_rect, Id::new("viewer_zoom_reset"), Sense::click());
            if reset_resp.hovered() {
                painter.rect_filled(reset_rect, Rounding::same(8.0), theme::card_hover());
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            painter.text(
                reset_rect.center(),
                Align2::CENTER_CENTER,
                zoom_label,
                theme::semi_font(11.5),
                if reset_resp.hovered() {
                    theme::text()
                } else {
                    theme::muted()
                },
            );
            if reset_resp.clicked() {
                zoom = 1.0;
                offset = vec2(0.0, 0.0);
            }
            let _ = reset_resp.on_hover_text(tr("Reset zoom"));

            let plus_rect = Rect::from_min_size(pos2(reset_x - 6.0 - 34.0, button_y), vec2(34.0, 34.0));
            if viewer_icon_button(app, ui, &painter, plus_rect, SvgIcon::Plus, "viewer_zoom_in", tr("Zoom in")) {
                zoom = (zoom * 1.25).clamp(0.1, 20.0);
            }
            let minus_rect = Rect::from_min_size(pos2(plus_rect.left() - 6.0 - 34.0, button_y), vec2(34.0, 34.0));
            if viewer_icon_button(app, ui, &painter, minus_rect, SvgIcon::Minus, "viewer_zoom_out", tr("Zoom out")) {
                zoom = (zoom / 1.25).clamp(0.1, 20.0);
            }

            let canvas = Rect::from_min_max(pos2(full.left(), bar.bottom()), full.max);
            let canvas_resp = ui.interact(canvas, Id::new("viewer_canvas"), Sense::click_and_drag());
            if canvas_resp.hovered() {
                let scroll = ui.input(|i| i.smooth_scroll_delta.y);
                if scroll.abs() > 0.0 {
                    let old_zoom = zoom;
                    let new_zoom = (zoom * (scroll * 0.002).exp()).clamp(0.1, 20.0);
                    if (new_zoom - old_zoom).abs() > f32::EPSILON {
                        if let Some(pointer) = ui.input(|i| i.pointer.hover_pos()) {
                            let center = canvas.center() + offset;
                            let rel = pointer - center;
                            offset -= rel * (new_zoom / old_zoom - 1.0);
                        }
                        zoom = new_zoom;
                    }
                }
            }
            if zoom > 1.001 && canvas_resp.dragged_by(egui::PointerButton::Primary) {
                offset += canvas_resp.drag_delta();
            }
            let fit = (canvas.width() / tex_size.x.max(1.0))
                .min(canvas.height() / tex_size.y.max(1.0));
            let image_size = tex_size * (fit * zoom);
            let image_rect = Rect::from_center_size(canvas.center() + offset, image_size);
            let canvas_painter = painter.with_clip_rect(canvas);
            if let Some(texture) = tex_id {
                canvas_painter.image(
                    texture,
                    image_rect,
                    Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                    Color32::WHITE,
                );
            } else {
                paint_spinner(
                    &canvas_painter,
                    Rect::from_center_size(canvas.center(), vec2(28.0, 28.0)),
                    ui.input(|i| i.time) as f32,
                    theme::accent(),
                );
            }
            if canvas_resp.double_clicked() {
                zoom = 1.0;
                offset = vec2(0.0, 0.0);
            }
            if canvas_resp.clicked() {
                if let Some(pointer) = ui.input(|i| i.pointer.interact_pos()) {
                    if !image_rect.contains(pointer) {
                        close = true;
                    }
                }
            }
        });

    if close {
        app.image_viewer = None;
        return;
    }
    viewer.zoom = zoom;
    viewer.offset = offset;
    app.image_viewer = Some(viewer);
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
                    let world_icon_rect = Rect::from_min_size(ui.cursor().min, vec2(20.0, 20.0));
                    paint_svg_in_painter(
                        app,
                        ui.painter(),
                        world_icon_rect,
                        SvgIcon::FolderOpen,
                        theme::accent(),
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
            .request_repaint_after(std::time::Duration::from_millis(500));
    }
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
    ScrollArea::vertical().drag_to_scroll(false)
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
    config: &crate::server::ServerConfig,
) {
    let folder = config.folder_path(&app.paths, inst);
    ui.vertical(|ui| {
        ui.set_width(width);
        ui.set_height(height);
        ui.spacing_mut().item_spacing.y = 5.0;
        let controls_h = 34.0;
        let card_h = ((height - controls_h * 2.0 - 20.0) / 3.0)
            .floor()
            .clamp(26.0, 140.0);
        let last_card_h = (height - controls_h * 2.0 - 20.0 - card_h * 2.0).max(26.0);
        server_controls(app, ui, inst, width, controls_h, view, &folder);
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
    folder: &std::path::Path,
) {
    let (area, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    let gap = 5.0;
    let btn_h = height;
    let top = area.top().round();
    let icon_w = height;
    let primary_w = (width - icon_w * 2.0 - gap * 2.0).max(60.0);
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
            (tr("Kill"), theme::stop(), Color32::BLACK, true)
        } else {
            (tr("Stopping…"), theme::card_active(), theme::muted(), false)
        }
    } else {
        (tr("Stop"), theme::stop(), Color32::BLACK, true)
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
        SvgIcon::Chart,
        true,
        "server_stats",
    )
    .on_hover_text(tr("Statistics"))
    .clicked()
    {
        app.server_stats_open = true;
    }
    if server_icon_button(
        app,
        ui,
        next(icon_w),
        SvgIcon::FolderOpen,
        true,
        "server_folder",
    )
    .on_hover_text(tr("Open folder"))
    .clicked()
    {
        open_folder(folder);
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
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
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
    response.on_hover_text(tr("Charts show the last ~2 minutes"));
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

fn format_uptime_long(secs: u64) -> String {
    let days = secs / 86_400;
    let hours = (secs / 3600) % 24;
    let minutes = (secs / 60) % 60;
    let seconds = secs % 60;
    if days > 0 {
        format!("{days}d {hours:02}h {minutes:02}m")
    } else if secs >= 3600 {
        format!("{hours:02}h {minutes:02}m {seconds:02}s")
    } else {
        format!("{minutes:02}m {seconds:02}s")
    }
}


fn server_console_bg() -> Color32 {
    if theme::is_light() {
        Color32::from_rgb(248, 249, 252)
    } else {
        Color32::from_rgb(10, 10, 12)
    }
}

const LOG_FAB_RADIUS: f32 = 14.0;
const LOG_FAB_SOCKET: f32 = 19.0;
const LOG_FAB_HOLE: f32 = 21.0;

fn logs_tab(app: &mut App, ui: &mut Ui, inst: &Instance, page_bottom: f32) {
    if inst.disable_logs {
        ui.label(
            RichText::new(tr("Logs are disabled for this instance."))
                .font(theme::regular_font(12.0))
                .color(theme::muted()),
        );
        return;
    }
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
            // The console keeps its solid rail: the bar sits inside the drawn
            // track band instead of floating over the text.
            style.spacing.scroll.floating = false;
            style.spacing.scroll.bar_outer_margin = 3.0;
            style.visuals.clip_rect_margin = 0.0;
            ui.set_style(style);
            ui.set_width(ui.available_width());
            ui.set_min_height(height);

            let area =
                Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), height));
            let gutter = 14.0;
            let band = page_scroll_track();
            let line = Stroke::new(1.0, theme::border());
            let fab_center = pos2(
                area.right() - LOG_FAB_HOLE - 1.0,
                area.bottom() - LOG_FAB_HOLE - 1.0,
            );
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
                pos2(
                    fab_center.x - LOG_FAB_HOLE - 2.0,
                    fab_center.y - LOG_FAB_HOLE - 2.0,
                ),
            );
            let mut scroll = ScrollArea::both().drag_to_scroll(false)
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

            // Carve the track out of the button socket, then run the inner
            // frame lines along the button contour so they wrap it and join
            // the bottom rail. There is no separate ring around the button.
            let painter = ui.painter();
            let reach = LOG_FAB_SOCKET;
            painter.circle_filled(
                fab_center,
                LOG_FAB_SOCKET + 0.5,
                Color32::from_rgb(12, 12, 15),
            );
            let dx = fab_center.x - (area.right() - gutter);
            let dy = fab_center.y - (area.bottom() - gutter);
            let hit_x = (reach * reach - dx * dx).max(0.0).sqrt();
            let hit_y = (reach * reach - dy * dy).max(0.0).sqrt();
            painter.line_segment(
                [
                    pos2(area.right() - gutter, area.top() + 1.0),
                    pos2(area.right() - gutter, fab_center.y - hit_x),
                ],
                line,
            );
            painter.line_segment(
                [
                    pos2(area.left() + 1.0, area.bottom() - gutter),
                    pos2(fab_center.x - hit_y, area.bottom() - gutter),
                ],
                line,
            );
            let start = (-hit_x).atan2(-dx);
            let mut end = (-dy).atan2(-hit_y);
            if end < start {
                end += std::f32::consts::TAU;
            }
            let steps = 64usize;
            let mut arc = Vec::with_capacity(steps + 1);
            for i in 0..=steps {
                let t = i as f32 / steps as f32;
                let angle = start + (end - start) * t;
                arc.push(fab_center + vec2(angle.cos(), angle.sin()) * reach);
            }
            painter.add(egui::Shape::line(arc, line));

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
    let fan_center = fab_center;
    let mut clicked: Option<&str> = None;
    let mut fab_clicked = false;
    let mut hit_rects: Vec<Rect> = Vec::new();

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
        let fill = if hovered {
            theme::card_hover()
        } else {
            theme::card()
        };
        let icon_color = theme::text();
        let painter = ui.painter();
        painter.circle_filled(center, radius, fill.gamma_multiply(reveal));
        painter.circle_stroke(
            center,
            radius,
            Stroke::new(1.0, theme::border().gamma_multiply(reveal)),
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

    let fab_rect = Rect::from_center_size(fab_center, vec2(fab_radius * 2.0, fab_radius * 2.0));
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
            page_scroll_handle_hover()
        } else {
            page_scroll_handle()
        },
    );
    paint_svg_in_painter(
        app,
        painter,
        Rect::from_center_size(fab_center, vec2(14.0, 14.0)),
        if open { SvgIcon::X } else { SvgIcon::Plus },
        theme::text(),
    );
    if hovered {
        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if fab.clicked() {
        fab_clicked = true;
    }
    hit_rects.push(fab_rect);

    if fab_clicked {
        app.logs_fab_open = !open;
    }

    if let Some(action) = clicked {
        app.logs_fab_open = false;
        match action {
            "copy" => {
                ctx.copy_text(log_text.to_owned());
                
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
    Svg(SvgIcon),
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
            HeaderIcon::Svg(icon) => {
                paint_svg_in_painter(app, &painter, icon_rect, icon, theme::text());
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

fn loader_chip(ui: &mut Ui, app: &mut App, loader: Loader, selected: bool) -> Response {
    let galley = ui.fonts(|f| {
        f.layout_no_wrap(
            loader.name().to_owned(),
            theme::semi_font(12.0),
            if selected {
                theme::on_accent()
            } else {
                theme::text()
            },
        )
    });
    let width = galley.size().x + 35.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(width.max(72.0), 34.0), Sense::click());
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
    let icon = match loader {
        Loader::Fabric => SvgIcon::Fabric,
        Loader::Forge => SvgIcon::Forge,
        Loader::NeoForge => SvgIcon::NeoForge,
        Loader::Quilt => SvgIcon::Quilt,
        Loader::Horizon => SvgIcon::Horizon,
        Loader::Vanilla => SvgIcon::Gamepad,
    };
    let icon_rect =
        Rect::from_center_size(pos2(rect.left() + 15.0, rect.center().y), vec2(15.0, 15.0));
    let icon_color = if loader == Loader::Vanilla {
        Some(if selected {
            theme::on_accent()
        } else {
            theme::text()
        })
    } else {
        None
    };
    paint_svg_icon(app, ui, icon_rect, icon, icon_color);
    ui.painter().galley(
        pos2(
            rect.left() + 27.0,
            rect.center().y - galley.size().y / 2.0,
        ),
        galley,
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
            ScrollArea::vertical().drag_to_scroll(false)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.add_space(14.0);
                    modal_hpadding(ui, |ui| {
                        create_icon_block(ui, app);
                        ui.add_space(12.0);

                        field_label(ui, tr("Name"));
                        let name_hint = app.create_name_hint();
                        ui.add_sized(
                            [ui.available_width(), 36.0],
                            egui::TextEdit::singleline(&mut app.create.name)
                                .hint_text(name_hint)
                                .vertical_align(Align::Center)
                                .margin(Margin::symmetric(10.0, 8.0)),
                        );
                        ui.add_space(10.0);

                        field_label(ui, tr("Loader"));
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            for loader in Loader::all() {
                                let selected = app.create.loader == loader;
                                if loader_chip(ui, app, loader, selected).clicked() {
                                    app.set_loader(loader);
                                }
                            }
                        });
                        ui.add_space(10.0);

                        field_label(ui, tr("Game version"));
                        if app.create.loader.is_horizon() {
                            app.create.mc = crate::mc::HORIZON_MC.to_owned();
                        }
                        let versions = if app.create.loader.is_horizon() {
                            vec![crate::mc::HORIZON_MC.to_owned()]
                        } else {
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
                                egui::ScrollArea::vertical().drag_to_scroll(false)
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

                        if app.create.loader != Loader::Vanilla
                            && !app.create.loader.is_horizon()
                        {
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
                                    tr("Other version"),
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
                                            egui::ScrollArea::vertical().drag_to_scroll(false).max_height(260.0).show(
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
        painter.rect_filled(icon_rect, Rounding::same(12.0), ASTRAL_SURFACE_4);
        painter.rect_stroke(
            icon_rect,
            Rounding::same(12.0),
            Stroke::new(1.0, ASTRAL_SURFACE_5),
        );
        let mut painted = false;
        if let Some(path) = app.create.icon_path.clone() {
            if let Some(texture) = app.texture_for(ui.ctx(), &path) {
                paint_rounded_texture(
                    ui,
                    icon_rect.shrink(6.0),
                    6.0,
                    texture,
                    Color32::WHITE,
                );
                painted = true;
            }
        }
        if !painted {
            paint_astral_icon(
                app,
                ui,
                Rect::from_center_size(icon_rect.center(), vec2(40.0, 40.0)),
                AstralIcon::CubeWire,
                ASTRAL_PRIMARY,
            );
        }

        ui.add_space(12.0);
        ui.vertical(|ui| {
            if secondary_icon_button(ui, tr("Select icon"), Icon::Upload).clicked() {
                app.pick_icon(true);
            }
            ui.add_space(4.0);
            if secondary_icon_button(ui, tr("Remove icon"), Icon::Close).clicked() {
                app.create.icon_path = None;
                app.create.icon_picker = false;
            }
        });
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
            Some(HeaderIcon::Svg(SvgIcon::UserRound)),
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
            ScrollArea::vertical().drag_to_scroll(false)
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
                ScrollArea::vertical().drag_to_scroll(false)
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

fn drop_confirm_overlay(app: &mut App, ctx: &egui::Context) {
    let Some(state) = app.drop_confirm.clone() else {
        return;
    };
    let mut confirm = false;
    let mut cancel = false;
    let shown = state.files.len().min(4);
    let height = 196.0 + shown as f32 * 42.0;
    modal_overlay(app, ctx, 500.0, height, |ui, app| {
        if modal_header(
            app,
            ui,
            tr("Incompatible mods"),
            Some(HeaderIcon::Vector(Icon::Shield)),
        ) {
            cancel = true;
            return;
        }
        ui.add_space(14.0);
        modal_hpadding(ui, |ui| {
            for file in state.files.iter().take(4) {
                ui.label(
                    RichText::new(&file.name)
                        .font(theme::semi_font(12.5))
                        .color(theme::text()),
                );
                ui.add_space(2.0);
                ui.label(
                    RichText::new(&file.reason)
                        .font(theme::regular_font(11.0))
                        .color(theme::muted()),
                );
                ui.add_space(10.0);
            }
            if state.files.len() > 4 {
                ui.label(
                    RichText::new(format!("+{}", state.files.len() - 4))
                        .font(theme::regular_font(11.0))
                        .color(theme::muted()),
                );
                ui.add_space(8.0);
            }
            ui.add_space(12.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(150.0, 34.0), Sense::hover());
                if accent_button_at(
                    ui,
                    rect,
                    tr("Add anyway"),
                    true,
                    theme::accent(),
                    theme::on_accent(),
                    Some(("confirm_drop_mods", "")),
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
        if let Some(state) = app.drop_confirm.take() {
            let mut imported = false;
            for file in state.files {
                if let Some(parent) = file.target.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                if std::fs::copy(&file.source, &file.target).is_ok() {
                    imported = true;
                }
            }
            if imported {
                app.invalidate_content_cache();
                app.content_selected.clear();
                app.content_title_selection = None;
            }
        }
    } else if cancel {
        app.drop_confirm = None;
    }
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
                    Color32::BLACK,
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
        _ => format!("{} {day}, {year}", MONTHS_EN[month - 1]),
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
                    ScrollArea::vertical().drag_to_scroll(false)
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
            TabIcon::Drawn(Icon::Palette),
        ),
        (
            SettingsTab::Language,
            tr("Language"),
            TabIcon::Drawn(Icon::Globe),
        ),
        (
            SettingsTab::Defaults,
            tr("Default instance options"),
            TabIcon::Drawn(Icon::Sliders),
        ),
        (
            SettingsTab::Java,
            tr("Java installations"),
            TabIcon::Svg(SvgIcon::Java),
        ),
        (
            SettingsTab::Resources,
            tr("Resource management"),
            TabIcon::Drawn(Icon::Archive),
        ),
    ];

    for (tab, label, icon) in items {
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
            let icon_color = if selected {
                theme::accent()
            } else {
                theme::muted()
            };
            let icon_rect =
                Rect::from_center_size(pos2(rect.left() + 17.0, rect.center().y), vec2(16.0, 16.0));
            match icon {
                TabIcon::Drawn(icon) => {
                    paint_icon(ui.painter(), icon_rect, icon, icon_color, 1.5)
                }
                TabIcon::Svg(icon) => {
                    paint_svg_in_painter(app, ui.painter(), icon_rect, icon, icon_color)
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
                } else {
                    theme::text()
                },
            );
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
        SettingsTab::Defaults => settings_defaults(app, ui),
        SettingsTab::Java => settings_java(app, ui),
        SettingsTab::Resources => settings_resources(app, ui),
    }
}

fn settings_appearance(app: &mut App, ui: &mut Ui) {
    tab_heading(ui, tr("Appearance"));
    section_heading(ui, tr("Color theme"));

    let avail = ui.available_width();
    let gap = 12.0;
    let card_w = ((avail - gap * 2.0) / 3.0).min(210.0);

    let current = app.theme_choice;
    let ctx = ui.ctx().clone();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        if theme_card(
            ui,
            ThemeChoice::Oled,
            tr("Dark"),
            card_w,
            current == ThemeChoice::Oled,
        ) {
            app.set_theme(ThemeChoice::Oled, &ctx);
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
            ThemeChoice::System,
            tr("Sync with system"),
            card_w,
            current == ThemeChoice::System,
        ) {
            app.set_theme(ThemeChoice::System, &ctx);
        }
    });

    ui.add_space(22.0);
    section_heading(ui, tr("Tabs"));
    let mut tabs = app.data.default_tabs.clone();
    tabs.normalize();
    let reset_icons = reset_icon_textures(app, &ctx);
    if instance_tabs_editor(ui, "default_tabs", &mut tabs, true, &reset_icons) {
        app.data.default_tabs = tabs;
        app.save();
        if let Some(inst) = app.selected_instance() {
            if !app.visible_instance_tabs(&inst).contains(&app.tab) {
                app.tab = InstanceTab::Content;
            }
        }
    }

    ui.add_space(22.0);
    section_heading(ui, tr("Other"));
    let minimize_before = app.data.minimize_to_tray;
    toggle_row(
        ui,
        tr("Minimize to tray"),
        "",
        &mut app.data.minimize_to_tray,
        true,
    );
    if minimize_before != app.data.minimize_to_tray {
        if !app.data.minimize_to_tray {
            app.hide_tray();
        }
        app.save();
    }
    ui.add_space(6.0);
    toggle_row(
        ui,
        tr("GPU-accelerated rendering"),
        "",
        &mut app.advanced_rendering,
        true,
    );
}

fn theme_card(
    ui: &mut Ui,
    choice: ThemeChoice,
    label: &str,
    width: f32,
    is_selected: bool,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 168.0), Sense::click());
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

    let radio = pos2(rect.left() + 20.0, rect.bottom() - 26.0);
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
        pos2(rect.left() + 34.0, rect.bottom() - 26.0),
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

fn language_flag_icon(lang: i18n::Lang) -> SvgIcon {
    match lang {
        i18n::Lang::Ru => SvgIcon::FlagRu,
        i18n::Lang::En => SvgIcon::FlagEn,
        i18n::Lang::ZhTw => SvgIcon::FlagZhTw,
        i18n::Lang::ZhCn => SvgIcon::FlagZhCn,
        i18n::Lang::Ja => SvgIcon::FlagJa,
    }
}

fn settings_language(app: &mut App, ui: &mut Ui) {
    tab_heading(ui, tr("Language"));

    let search_w = ui.available_width().max(220.0);
    let _ = search_field_with_clear(
        ui,
        "language_search",
        &mut app.language_search,
        &format!("{}…", tr("Search languages")),
        search_w,
        34.0,
    );
    ui.add_space(12.0);

    let query = app.language_search.clone();
    let visible: Vec<i18n::Lang> = i18n::LANGUAGE_ORDER
        .into_iter()
        .filter(|lang| lang.matches_search(&query))
        .collect();

    if visible.is_empty() {
        let _ = empty_state_card(
            ui,
            150.0,
            Icon::Globe,
            tr("Nothing matches your search"),
            "",
        );
        return;
    }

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
                ui.add_space(56.0);
                ui.label(
                    RichText::new(tr("Language"))
                        .font(theme::semi_font(11.0))
                        .color(ASTRAL_HEADER_TEXT),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add_space(39.0);
                    ui.label(
                        RichText::new(tr("Completion"))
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
    let list_top = ui.cursor().top();

    let mut picked: Option<i18n::Lang> = None;
    let count = visible.len();
    for (index, lang) in visible.iter().copied().enumerate() {
        let last = index + 1 == count;
        let selected = i18n::lang() == lang;
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 58.0), Sense::click());
        let hovered = ui.rect_contains_pointer(rect)
            && ui
                .input(|i| i.pointer.interact_pos())
                .map_or(false, |pos| pos.x < rect.right() - 44.0);
        let rounding = if last {
            Rounding {
                sw: 14.0,
                se: 14.0,
                ..Default::default()
            }
        } else {
            Rounding::ZERO
        };
        ui.painter().rect_filled(
            rect,
            rounding,
            if hovered { ASTRAL_ROW_HOVER } else { ASTRAL_ROW },
        );
        if !last {
            ui.painter().hline(
                rect.x_range(),
                rect.bottom() - 0.5,
                Stroke::new(1.0, ASTRAL_CONTROL),
            );
        }

        let flag_rect = Rect::from_min_size(
            pos2(rect.left() + 20.0, rect.center().y - 18.0),
            vec2(36.0, 36.0),
        );
        paint_svg_icon(app, ui, flag_rect, language_flag_icon(lang), None);

        let check_rect = Rect::from_center_size(
            pos2(rect.right() - 20.0, rect.center().y),
            vec2(16.0, 16.0),
        );
        let check = ui.interact(
            check_rect,
            Id::new(("language_check", lang.code())),
            Sense::click(),
        );
        paint_content_check(ui.painter(), check_rect, selected);

        let percent = i18n::completeness(lang);
        ui.painter().text(
            pos2(rect.right() - 44.0, rect.center().y),
            Align2::RIGHT_CENTER,
            format!("{percent}%"),
            theme::semi_font(12.0),
            ASTRAL_TEXT_MUTED,
        );
        ui.painter().text(
            pos2(rect.left() + 68.0, rect.center().y),
            Align2::LEFT_CENTER,
            lang.native_name(),
            theme::semi_font(13.5),
            theme::text(),
        );

        if hovered || check.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if resp.clicked() || check.clicked() {
            picked = Some(lang);
        }
    }
    ui.painter().rect_stroke(
        Rect::from_min_max(
            pos2(table_left, table_top),
            pos2(table_right, list_top + count as f32 * 58.0),
        ),
        Rounding::same(14.0),
        Stroke::new(1.0, ASTRAL_CONTROL),
    );

    if let Some(lang) = picked {
        app.set_language(lang, ui.ctx());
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
        let java_icon_color = if is_selected {
            theme::accent()
        } else {
            theme::muted()
        };
        paint_svg_in_painter(
            app,
            ui.painter(),
            Rect::from_center_size(pos2(rect.left() + 24.0, rect.center().y), vec2(18.0, 18.0)),
            SvgIcon::Java,
            java_icon_color,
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

    let max_mb = ((((crate::win::total_memory_mb() as u32) + 511) / 512) * 512).max(4096);
    let mut memory = app.data.memory_mb.clamp(1024, max_mb);
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(tr("Default memory"))
                .font(theme::semi_font(12.5))
                .color(theme::text()),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(
                RichText::new(format!("{:.1} GB", memory as f32 / 1024.0))
                    .font(theme::semi_font(12.5))
                    .color(theme::accent()),
            );
        });
    });
    ui.add_space(4.0);
    let before = memory;
    memory_slider(ui, &mut memory, max_mb, true);
    if memory != before || app.data.memory_mb != memory {
        app.data.memory_mb = memory;
        app.save();
    }

    ui.add_space(18.0);
    field_label(ui, tr("Options for new instances"));
    ui.add_space(2.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 7.0;
        for (mode, label) in [
            (DefaultOptionsMode::None, tr("Created by the game")),
            (DefaultOptionsMode::File, tr("From file")),
            (DefaultOptionsMode::Instance, tr("From instance")),
        ] {
            if chip(ui, label, app.data.default_options_mode == mode).clicked() {
                app.data.default_options_mode = mode;
                app.save();
            }
        }
    });

    match app.data.default_options_mode {
        DefaultOptionsMode::None => {}
        DefaultOptionsMode::File => {
            ui.add_space(10.0);
            let path = app.data.default_options_path.clone();
            let exists = path
                .as_deref()
                .map(|path| std::path::Path::new(path).is_file())
                .unwrap_or(false);
            let label = match path.as_deref() {
                Some(path) if exists => std::path::Path::new(path)
                    .file_name()
                    .map(|name| name.to_string_lossy().to_string())
                    .unwrap_or_else(|| path.to_owned()),
                Some(_) => tr("File not found").to_owned(),
                None => tr("No file selected").to_owned(),
            };
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(label)
                        .font(theme::mono_font(10.5))
                        .color(if path.is_some() && !exists {
                            theme::red()
                        } else {
                            theme::muted()
                        }),
                );
                if ui.button(tr("Choose options.txt")).clicked() {
                    if let Some(picked) = rfd::FileDialog::new()
                        .add_filter("options.txt", &["txt"])
                        .pick_file()
                    {
                        app.data.default_options_path = Some(picked.display().to_string());
                        app.save();
                    }
                }
            });
        }
        DefaultOptionsMode::Instance => {
            ui.add_space(10.0);
            let choices: Vec<(String, String)> = app
                .data
                .instances
                .iter()
                .map(|inst| (inst.id.clone(), inst.name.clone()))
                .collect();
            let selected_name = app
                .data
                .default_options_instance
                .as_ref()
                .and_then(|id| app.data.instance(id))
                .map(|inst| inst.name.clone())
                .unwrap_or_else(|| tr("Select instance").to_owned());
            let mut selected = app.data.default_options_instance.clone();
            egui::ComboBox::from_id_salt("default_options_instance")
                .selected_text(selected_name)
                .width(280.0)
                .show_ui(ui, |ui| {
                    for (id, name) in choices {
                        ui.selectable_value(&mut selected, Some(id), name);
                    }
                });
            if selected != app.data.default_options_instance {
                app.data.default_options_instance = selected;
                app.save();
            }
            if let Some(inst) = app
                .data
                .default_options_instance
                .as_ref()
                .and_then(|id| app.data.instance(id))
            {
                if !app.paths.instance_dir(inst).join("options.txt").exists() {
                    ui.label(
                        RichText::new(tr("This instance has no options.txt yet"))
                            .font(theme::regular_font(10.5))
                            .color(theme::muted()),
                    );
                }
            }
        }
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
    paint_svg_in_painter(
        app,
        ui.painter(),
        Rect::from_center_size(pos2(rect.left() + 24.0, rect.center().y), vec2(18.0, 18.0)),
        SvgIcon::FolderOpen,
        theme::accent(),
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
    Reinstall(String),
    Delete(String),
}

fn memory_slider(ui: &mut Ui, value: &mut u32, max_mb: u32, enabled: bool) {
    let min: u32 = 1024;
    let max: u32 = max_mb.max(4096);
    let step: u32 = 512;
    let width = ui.available_width().max(200.0);
    let (rect, resp) = ui.allocate_exact_size(
        vec2(width, 42.0),
        if enabled {
            Sense::click_and_drag()
        } else {
            Sense::hover()
        },
    );
    let rect = Rect::from_min_size(
        pos2(rect.min.x.round(), rect.min.y.round()),
        vec2(width.round(), 42.0),
    );
    let track = Rect::from_min_max(
        pos2(rect.left() + 8.0, rect.top() + 7.0),
        pos2(rect.right() - 8.0, rect.top() + 11.0),
    );
    if enabled && (resp.clicked() || resp.dragged()) {
        if let Some(p) = resp.interact_pointer_pos() {
            let t = ((p.x - track.left()) / track.width()).clamp(0.0, 1.0);
            let raw = (min as f32 + t * (max - min) as f32) as u32;
            *value = (((raw + step / 2) / step) * step).clamp(min, max);
        }
    }
    let t = ((*value).saturating_sub(min) as f32) / (max - min) as f32;
    let painter = ui.painter();
    let active_color = if enabled {
        theme::accent()
    } else {
        blend_color(theme::accent(), 0.35, ASTRAL_CONTROL)
    };
    painter.rect_filled(track, Rounding::same(2.0), ASTRAL_CONTROL);
    if t > 0.0 {
        let fill = Rect::from_min_max(
            track.min,
            pos2(track.left() + track.width() * t, track.bottom()),
        );
        painter.rect_filled(fill, Rounding::same(2.0), active_color);
    }

    let major_gbs = [2u32, 4, 6, 8, 12, 16, 24, 32, 48, 64, 96, 128, 192, 256];
    let mut marks: Vec<(u32, f32, f32)> = Vec::new();
    let mut last_label_x = f32::NEG_INFINITY;
    for gb in major_gbs {
        let mb = gb * 1024;
        if mb > max {
            continue;
        }
        let mt = (mb - min) as f32 / (max - min) as f32;
        let x = (track.left() + track.width() * mt).round();
        let label_x = x.clamp(rect.left() + 14.0, rect.right() - 14.0);
        if label_x - last_label_x < 32.0 {
            continue;
        }
        last_label_x = label_x;
        marks.push((gb, x, label_x));
    }
    let tick_color = if enabled {
        Color32::from_rgba_unmultiplied(255, 255, 255, 220)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 90)
    };
    for (_, x, _) in &marks {
        painter.vline(
            *x,
            (track.top() - 3.5)..=(track.bottom() + 3.5),
            Stroke::new(1.5, tick_color),
        );
    }

    let hx = (track.left() + track.width() * t).round();
    painter.circle_filled(pos2(hx, track.center().y), 6.5, active_color);
    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    for (gb, _, label_x) in marks {
        let mb = gb * 1024;
        let color = if enabled && *value == mb {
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
                ScrollArea::vertical().drag_to_scroll(false)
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
                                memory_slider(ui, &mut config.memory_mb, max_mb, true);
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

fn server_stat_row(ui: &mut Ui, label: &str, value: &str) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, Rounding::same(8.0), theme::card());
    let center_y = rect.center().y.round();
    painter.text(
        pos2(rect.left() + 12.0, center_y),
        Align2::LEFT_CENTER,
        label,
        theme::regular_font(11.5),
        theme::muted(),
    );
    let clip = Rect::from_min_max(
        pos2(rect.left() + 150.0, rect.top()),
        pos2(rect.right() - 12.0, rect.bottom()),
    );
    painter.with_clip_rect(clip).text(
        pos2(rect.right() - 12.0, center_y),
        Align2::RIGHT_CENTER,
        value,
        theme::semi_font(11.5),
        theme::text(),
    );
}

fn localized_gamemode(gamemode: &str) -> String {
    match gamemode.to_ascii_lowercase().as_str() {
        "survival" => tr("Survival").to_owned(),
        "creative" => tr("Creative").to_owned(),
        "adventure" => tr("Adventure").to_owned(),
        "spectator" => tr("Spectator").to_owned(),
        _ => gamemode.to_owned(),
    }
}

fn server_stats_overlay(app: &mut App, ctx: &egui::Context) {
    if !app.server_stats_open {
        return;
    }
    let Some(inst) = app.selected_instance() else {
        app.server_stats_open = false;
        return;
    };
    let config = crate::server::ServerConfig::load(&app.paths, &inst);
    let folder = config.folder_path(&app.paths, &inst);
    let (address, gamemode) = crate::server::server_summary(&folder);
    let running = app
        .server
        .as_ref()
        .filter(|server| server.instance_id == inst.id);
    let session = running.map(|server| server.started.elapsed().as_secs());
    let address = running
        .map(|server| server.metrics.address.clone())
        .unwrap_or(address);
    let gamemode = running
        .map(|server| server.metrics.gamemode.clone())
        .unwrap_or(gamemode);
    let total = inst.server_uptime.saturating_add(session.unwrap_or(0));
    let sessions = inst.server_sessions;
    let average = if sessions > 0 { total / sessions } else { 0 };
    let last = inst
        .server_last_started
        .map(format_relative)
        .unwrap_or_else(|| tr("Never").to_owned());
    let mods = std::fs::read_dir(folder.join("mods"))
        .map(|entries| {
            entries
                .flatten()
                .filter(|entry| {
                    entry
                        .path()
                        .extension()
                        .map(|ext| ext.eq_ignore_ascii_case("jar"))
                        .unwrap_or(false)
                })
                .count()
        })
        .unwrap_or(0);
    let rows: Vec<(&'static str, String)> = vec![
        (
            tr("Current session"),
            session
                .map(format_uptime)
                .unwrap_or_else(|| tr("Not running").to_owned()),
        ),
        (tr("Total uptime"), format_uptime_long(total)),
        (tr("Starts"), sessions.to_string()),
        (
            tr("Average session"),
            if sessions > 0 {
                format_uptime_long(average)
            } else {
                "—".to_owned()
            },
        ),
        (tr("Last start"), last),
        (tr("Address"), address),
        (tr("Game mode"), localized_gamemode(&gamemode)),
        (
            tr("Allocated memory"),
            format!("{:.1} GiB", config.memory_mb.max(1024) as f32 / 1024.0),
        ),
        (tr("Mods"), mods.to_string()),
        (tr("Server folder"), folder.display().to_string()),
    ];
    let mut close = false;
    modal_overlay(app, ctx, 540.0, 552.0, |ui, app| {
        close = modal_header(
            app,
            ui,
            tr("Server statistics"),
            Some(HeaderIcon::Vector(Icon::Clock)),
        );
        let footer_h = 60.0;
        let body_h = (ui.available_height() - footer_h).max(200.0);
        ui.allocate_ui_with_layout(
            vec2(ui.available_width(), body_h),
            Layout::top_down(Align::Min),
            |ui| {
                ScrollArea::vertical().drag_to_scroll(false)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.add_space(10.0);
                        ui.horizontal(|ui| {
                            ui.add_space(20.0);
                            ui.vertical(|ui| {
                                ui.set_width((ui.available_width() - 20.0).max(280.0));
                                ui.spacing_mut().item_spacing.y = 5.0;
                                for (label, value) in &rows {
                                    server_stat_row(ui, label, value);
                                }
                                ui.add_space(8.0);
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
        let close_rect = Rect::from_center_size(
            pos2(rect.right() - 24.0 - 42.0, rect.center().y),
            vec2(84.0, 36.0),
        );
        if secondary_button_at(ui, close_rect, tr("Close")).clicked() {
            close = true;
        }
    });
    if close || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        app.server_stats_open = false;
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
                    ScrollArea::vertical().drag_to_scroll(false)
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
            InstanceSettingsAction::Reinstall(id) => {
                app.instance_draft = None;
                app.start_reinstall(&id);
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
            InstanceSettingsTab::Launch,
            tr("Launch"),
            Some(Icon::Sliders),
        ),
        (InstanceSettingsTab::Hooks, tr("Hooks"), Some(Icon::Share)),
        (InstanceSettingsTab::Tabs, tr("Tabs"), Some(Icon::Grid)),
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

fn tab_heading(ui: &mut Ui, label: &str) {
    ui.label(
        RichText::new(label)
            .font(theme::semi_font(18.0))
            .color(theme::text()),
    );
    ui.add_space(14.0);
}

fn section_heading(ui: &mut Ui, label: &str) {
    ui.label(
        RichText::new(label)
            .font(theme::semi_font(15.0))
            .color(theme::text()),
    );
    ui.add_space(6.0);
}

fn info_row(ui: &mut Ui, label: &str, value: &str) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::hover());
    let painter = ui.painter();
    painter.text(
        pos2(rect.left(), rect.center().y),
        Align2::LEFT_CENTER,
        label,
        theme::regular_font(12.0),
        ASTRAL_TEXT_MUTED,
    );
    painter.text(
        pos2(rect.right(), rect.center().y),
        Align2::RIGHT_CENTER,
        value,
        theme::semi_font(12.0),
        ASTRAL_WHITE,
    );
}

fn info_divider(ui: &mut Ui) {
    ui.add_space(3.0);
    let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter()
        .rect_filled(line, Rounding::ZERO, ASTRAL_SURFACE_4);
    ui.add_space(3.0);
}

fn toggle_row(
    ui: &mut Ui,
    title: &str,
    subtitle: &str,
    value: &mut bool,
    enabled: bool,
) -> bool {
    let has_subtitle = !subtitle.is_empty();
    let height = if has_subtitle { 44.0 } else { 32.0 };
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let title_y = if has_subtitle {
        rect.top() + 11.0
    } else {
        rect.center().y
    };
    ui.painter().text(
        pos2(rect.left(), title_y),
        Align2::LEFT_CENTER,
        title,
        theme::regular_font(12.5),
        if enabled { theme::text() } else { theme::muted() },
    );
    if has_subtitle {
        let clip = Rect::from_min_max(
            pos2(rect.left(), rect.top() + 17.0),
            pos2(rect.right() - 54.0, rect.bottom()),
        );
        let painter = ui.painter().with_clip_rect(clip);
        painter.text(
            pos2(rect.left(), rect.top() + 28.0),
            Align2::LEFT_CENTER,
            subtitle,
            theme::regular_font(10.5),
            if enabled { theme::muted() } else { theme::dim() },
        );
    }
    let switch = Rect::from_center_size(
        pos2(rect.right() - 20.0, rect.center().y),
        vec2(38.0, 22.0),
    );
    if enabled {
        let resp = switch_at(ui, switch, *value, ("toggle_row", title));
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if resp.clicked() {
            *value = !*value;
            return true;
        }
    } else {
        let bg = if *value {
            blend_color(theme::accent(), 0.35, ASTRAL_CONTROL)
        } else {
            theme::card_hover()
        };
        ui.painter().rect_filled(switch, Rounding::same(11.0), bg);
        let cx = if *value {
            switch.right() - 11.0
        } else {
            switch.left() + 11.0
        };
        ui.painter().circle_filled(
            pos2(cx, switch.center().y),
            8.0,
            blend_color(Color32::WHITE, 0.55, bg),
        );
    }
    false
}

fn secondary_button_enabled(ui: &mut Ui, label: &str, enabled: bool) -> Response {
    if enabled {
        return secondary_button(ui, label);
    }
    let width = ui
        .fonts(|f| {
            f.layout_no_wrap(label.to_owned(), theme::semi_font(12.5), theme::text())
                .size()
                .x
        })
        + 28.0;
    let (rect, _) = ui.allocate_exact_size(vec2(width.max(74.0), 34.0), Sense::hover());
    rounded_border(ui.painter(), rect, 8.0, theme::card(), theme::border_soft());
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        theme::semi_font(12.5),
        theme::muted(),
    );
    ui.interact(
        rect,
        Id::new((
            "secondary_disabled",
            label,
            rect.min.x as i32,
            rect.min.y as i32,
        )),
        Sense::hover(),
    )
}

fn current_java_path(
    override_on: bool,
    override_path: &str,
    global_path: &Option<String>,
    global_java: Option<&JavaInfo>,
) -> String {
    if override_on {
        let trimmed = override_path.trim();
        if !trimmed.is_empty() {
            return trimmed.to_owned();
        }
    }
    if let Some(path) = global_path
        .as_deref()
        .map(str::trim)
        .filter(|path| !path.is_empty())
    {
        return path.to_owned();
    }
    global_java
        .map(|info| info.path.display().to_string())
        .unwrap_or_default()
}

#[derive(Clone, Copy)]
struct TabsDragState {
    index: usize,
    start: egui::Pos2,
    grab_dx: f32,
    grab_dy: f32,
    active: bool,
}

fn tab_bar_icon(tab: InstanceTab) -> Icon {
    match tab {
        InstanceTab::Content => Icon::Cube,
        InstanceTab::Files => Icon::File,
        InstanceTab::Screenshots => Icon::Image,
        InstanceTab::Worlds => Icon::Globe,
        InstanceTab::Logs => Icon::Terminal,
        InstanceTab::Server => Icon::Server,
    }
}

struct ResetIconTextures {
    idle: Option<egui::TextureId>,
    hover: Option<egui::TextureId>,
    folder_open: Option<egui::TextureId>,
    package: Option<egui::TextureId>,
}

fn reset_icon_textures(app: &mut App, ctx: &egui::Context) -> ResetIconTextures {
    ResetIconTextures {
        idle: svg_icon_texture(app, ctx, SvgIcon::Restart, Some(theme::muted())),
        hover: svg_icon_texture(app, ctx, SvgIcon::Restart, Some(theme::text())),
        folder_open: svg_icon_texture(app, ctx, SvgIcon::FolderOpen, Some(Color32::WHITE)),
        package: svg_icon_texture(app, ctx, SvgIcon::Package, Some(Color32::WHITE)),
    }
}

fn tabs_reset_button(
    ui: &mut Ui,
    enabled: bool,
    reset_icons: &ResetIconTextures,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(
        vec2(28.0, 28.0),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let hovered = enabled && resp.hovered();
    if hovered {
        ui.painter()
            .rect_filled(rect, Rounding::same(8.0), ASTRAL_CONTROL);
    }
    let icon_rect = Rect::from_center_size(rect.center(), vec2(16.0, 16.0));
    let texture = if hovered {
        reset_icons.hover
    } else {
        reset_icons.idle
    };
    let tint = if enabled {
        Color32::WHITE
    } else {
        Color32::from_white_alpha(90)
    };
    if let Some(texture) = texture {
        ui.painter().image(
            texture,
            icon_rect,
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
            tint,
        );
    } else {
        paint_icon(
            ui.painter(),
            icon_rect,
            Icon::Refresh,
            if hovered {
                theme::text()
            } else {
                theme::muted()
            },
            1.4,
        );
    }
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let resp = resp.on_hover_text(tr("Reset tab order and visibility"));
    enabled && resp.clicked()
}

/// Editable tab strip used in the Tabs settings. It uses the same pill style,
/// spacing and icons as the instance page tab bar, and wraps onto a second row
/// when the settings column is too narrow to keep full-size padding.
fn tabs_order_bar(
    ui: &mut Ui,
    salt: &str,
    order: &mut Vec<InstanceTab>,
    visible: [bool; 6],
    enabled: bool,
    reset_icons: &ResetIconTextures,
) -> bool {
    const PILL_H: f32 = 30.0;
    const INNER_PAD: f32 = 2.0;
    const PAD: f32 = 9.0;
    const ICON_SIZE: f32 = 16.0;
    const ICON_GAP: f32 = 7.0;
    const PILL_SPACING: f32 = 8.0;
    const ROW_GAP: f32 = 8.0;

    let avail = ui.available_width().max(160.0);
    let max_content_w = (avail - INNER_PAD * 2.0).max(80.0);
    let mut font_size = 13.0f32;
    let mut widths_by_tab = [0.0f32; 6];
    loop {
        for tab in InstanceTab::ALL {
            let text_w = ui
                .fonts(|f| {
                    f.layout_no_wrap(
                        tab_name(tab).to_owned(),
                        theme::semi_font(font_size),
                        ASTRAL_WHITE,
                    )
                    .size()
                    .x
                });
            widths_by_tab[tab.index()] = PAD * 2.0 + ICON_SIZE + ICON_GAP + text_w;
        }
        let widest = widths_by_tab.iter().copied().fold(0.0f32, f32::max);
        if widest <= max_content_w || font_size <= 9.5 {
            break;
        }
        font_size -= 0.5;
    }

    let compute_slots = |order: &[InstanceTab], widths: &[f32; 6]| -> ([f32; 6], [f32; 6], f32) {
        let mut xs = [0.0f32; 6];
        let mut ys = [0.0f32; 6];
        let mut x = 0.0f32;
        let mut y = 0.0f32;
        for tab in order.iter().copied() {
            let w = widths[tab.index()];
            if x > 0.0 && x + w > max_content_w + 0.01 {
                x = 0.0;
                y += PILL_H + ROW_GAP;
            }
            xs[tab.index()] = x;
            ys[tab.index()] = y;
            x += w + PILL_SPACING;
        }
        (xs, ys, y + PILL_H)
    };

    let (mut slot_x, mut slot_y, content_h) = compute_slots(order, &widths_by_tab);
    let bar_h = content_h + INNER_PAD * 2.0;
    let (alloc, _) = ui.allocate_exact_size(vec2(avail, bar_h), Sense::hover());
    let origin = alloc.min + vec2(INNER_PAD, INNER_PAD);

    let rect_for = |tab: InstanceTab, xs: &[f32; 6], ys: &[f32; 6]| -> Rect {
        Rect::from_min_size(
            pos2(origin.x + xs[tab.index()], origin.y + ys[tab.index()]),
            vec2(widths_by_tab[tab.index()], PILL_H),
        )
    };

    let anim_id = Id::new(("tabs_bar_anim", salt));
    let mut anim: [(f32, f32); 6] = ui
        .memory(|m| m.data.get_temp::<[(f32, f32); 6]>(anim_id))
        .unwrap_or_else(|| {
            let mut a = [(0.0f32, 0.0f32); 6];
            for tab in InstanceTab::ALL {
                a[tab.index()] = (slot_x[tab.index()], slot_y[tab.index()]);
            }
            a
        });

    let id = Id::new(("tabs_order_bar", salt));
    let (pointer, down, pressed, dt) = ui.input(|i| {
        (
            i.pointer.interact_pos(),
            i.pointer.primary_down(),
            i.pointer.primary_pressed(),
            i.stable_dt.clamp(0.001, 0.05),
        )
    });
    let rects: Vec<Rect> = order
        .iter()
        .copied()
        .map(|tab| rect_for(tab, &slot_x, &slot_y))
        .collect();
    let hovered_index = pointer.and_then(|p| rects.iter().position(|rect| rect.contains(p)));
    let mut state: Option<TabsDragState> = ui.memory(|m| m.data.get_temp(id));
    let mut changed = false;
    if enabled {
        if pressed {
            if let Some(index) = hovered_index {
                if let Some(p) = pointer {
                    let rect = rects[index];
                    state = Some(TabsDragState {
                        index,
                        start: p,
                        grab_dx: (p.x - rect.left()).clamp(0.0, rect.width()),
                        grab_dy: (p.y - rect.top()).clamp(0.0, rect.height()),
                        active: false,
                    });
                }
            }
        }
        if down {
            if let (Some(mut drag), Some(p)) = (state, pointer) {
                if !drag.active && (p - drag.start).length() > 4.0 {
                    drag.active = true;
                }
                if drag.active && drag.index < order.len() {
                    let target = rects
                        .iter()
                        .enumerate()
                        .min_by(|(_, a), (_, b)| {
                            let da = a.center().distance_sq(p);
                            let db = b.center().distance_sq(p);
                            da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
                        })
                        .map(|(index, _)| index);
                    if let Some(target) = target {
                        if target != drag.index {
                            let next = if target > drag.index {
                                drag.index + 1
                            } else {
                                drag.index.saturating_sub(1)
                            };
                            if next < order.len() && next != drag.index {
                                order.swap(drag.index, next);
                                drag.index = next;
                                changed = true;
                            }
                        }
                    }
                }
                state = Some(drag);
            }
        } else {
            state = None;
        }
        match state {
            Some(drag) => {
                ui.memory_mut(|m| m.data.insert_temp(id, drag));
            }
            None => {
                ui.memory_mut(|m| m.data.remove::<TabsDragState>(id));
            }
        }
    } else {
        state = None;
    }

    let active_drag = state.filter(|drag| drag.active);
    let (new_slot_x, new_slot_y, new_content_h) = compute_slots(order, &widths_by_tab);
    slot_x = new_slot_x;
    slot_y = new_slot_y;
    let content_h = new_content_h;
    let mut bar_w = INNER_PAD * 2.0;
    for tab in order.iter().copied() {
        bar_w = bar_w.max(INNER_PAD + slot_x[tab.index()] + widths_by_tab[tab.index()] + INNER_PAD);
    }
    let mut targets = [(0.0f32, 0.0f32); 6];
    for tab in InstanceTab::ALL {
        targets[tab.index()] = (slot_x[tab.index()], slot_y[tab.index()]);
    }
    if let Some(drag) = active_drag {
        if let (Some(p), Some(tab)) = (pointer, order.get(drag.index).copied()) {
            let width = widths_by_tab[tab.index()];
            let max_x = (bar_w - INNER_PAD * 2.0 - width).max(0.0);
            let max_y = (content_h - PILL_H).max(0.0);
            let rel_x = (p.x - drag.grab_dx - origin.x).clamp(0.0, max_x);
            let rel_y = (p.y - drag.grab_dy - origin.y).clamp(0.0, max_y);
            targets[tab.index()] = (rel_x, rel_y);
        }
    }
    let follow = 1.0 - (-dt * 24.0).exp();
    let mut animating = false;
    for tab in InstanceTab::ALL {
        let i = tab.index();
        let dx = targets[i].0 - anim[i].0;
        let dy = targets[i].1 - anim[i].1;
        if dx.abs() > 0.05 || dy.abs() > 0.05 {
            anim[i].0 += dx * follow;
            anim[i].1 += dy * follow;
            if (targets[i].0 - anim[i].0).abs() > 0.05 || (targets[i].1 - anim[i].1).abs() > 0.05
            {
                animating = true;
            }
        } else {
            anim[i] = targets[i];
        }
    }
    ui.memory_mut(|m| m.data.insert_temp(anim_id, anim));
    if animating || active_drag.is_some() {
        ui.ctx().request_repaint();
    }

    let painter = ui.painter().clone();
    let bar_rect = Rect::from_min_size(alloc.min, vec2(bar_w, bar_h));
    painter.rect_filled(bar_rect, Rounding::same(12.0), ASTRAL_HEADER);
    painter.rect_stroke(
        bar_rect,
        Rounding::same(12.0),
        Stroke::new(1.0, ASTRAL_SURFACE_5),
    );

    let drag_index = active_drag.map(|drag| drag.index);
    let drag_tab = active_drag.and_then(|drag| order.get(drag.index).copied());
    let paint_pill = |painter: &egui::Painter,
                      rect: Rect,
                      tab: InstanceTab,
                      hovered: bool,
                      dragged: bool| {
        if dragged {
            painter.rect_filled(rect, Rounding::same(9.0), ASTRAL_TAB_ACTIVE);
            painter.rect_stroke(
                rect,
                Rounding::same(9.0),
                Stroke::new(1.0, theme::accent()),
            );
        } else if hovered && enabled {
            painter.rect_filled(rect, Rounding::same(9.0), ASTRAL_CONTROL);
        }
        let hidden = !visible[tab.index()];
        let (mut text_color, mut icon_color) = if dragged {
            (theme::accent(), theme::accent())
        } else if hidden {
            (
                blend_color(ASTRAL_WHITE, 0.35, ASTRAL_HEADER),
                blend_color(ASTRAL_PRIMARY, 0.35, ASTRAL_HEADER),
            )
        } else {
            (ASTRAL_WHITE, ASTRAL_PRIMARY)
        };
        if !enabled {
            text_color = blend_color(text_color, 0.45, ASTRAL_HEADER);
            icon_color = blend_color(icon_color, 0.45, ASTRAL_HEADER);
        }
        let icon_rect = Rect::from_center_size(
            pos2(rect.left() + PAD + ICON_SIZE / 2.0, rect.center().y),
            vec2(ICON_SIZE, ICON_SIZE),
        );
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        match tab {
            InstanceTab::Content => {
                if let Some(texture) = reset_icons.package {
                    painter.image(texture, icon_rect, uv, icon_color);
                } else {
                    paint_icon(painter, icon_rect, tab_bar_icon(tab), icon_color, 1.4);
                }
            }
            InstanceTab::Files => {
                if let Some(texture) = reset_icons.folder_open {
                    painter.image(texture, icon_rect, uv, icon_color);
                } else {
                    paint_icon(painter, icon_rect, Icon::File, icon_color, 1.4);
                }
            }
            _ => paint_icon(painter, icon_rect, tab_bar_icon(tab), icon_color, 1.4),
        }
        painter.text(
            pos2(rect.left() + PAD + ICON_SIZE + ICON_GAP, rect.center().y),
            Align2::LEFT_CENTER,
            tab_name(tab),
            theme::semi_font(font_size),
            text_color,
        );
    };

    for (index, tab) in order.iter().copied().enumerate() {
        if drag_index == Some(index) {
            continue;
        }
        let rect = Rect::from_min_size(
            pos2(origin.x + anim[tab.index()].0, origin.y + anim[tab.index()].1),
            vec2(widths_by_tab[tab.index()], PILL_H),
        );
        let hovered = enabled && drag_index.is_none() && hovered_index == Some(index);
        paint_pill(&painter, rect, tab, hovered, false);
    }
    if let Some(tab) = drag_tab {
        let rect = Rect::from_min_size(
            pos2(origin.x + anim[tab.index()].0, origin.y + anim[tab.index()].1),
            vec2(widths_by_tab[tab.index()], PILL_H),
        );
        paint_pill(&painter, rect, tab, true, true);
    }

    if enabled {
        if drag_index.is_some() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        } else if hovered_index.is_some() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
        }
    }
    changed
}

fn instance_tabs_editor(
    ui: &mut Ui,
    salt: &str,
    tabs: &mut InstanceTabs,
    enabled: bool,
    reset_icons: &ResetIconTextures,
) -> bool {
    tabs.normalize();
    let mut changed = false;
    changed |= toggle_row(
        ui,
        tr("Show Files tab"),
        "",
        &mut tabs.show_files,
        enabled,
    );
    ui.add_space(2.0);
    changed |= toggle_row(
        ui,
        tr("Show Screenshots tab"),
        "",
        &mut tabs.show_screenshots,
        enabled,
    );
    ui.add_space(2.0);
    changed |= toggle_row(
        ui,
        tr("Show Worlds tab"),
        "",
        &mut tabs.show_worlds,
        enabled,
    );
    ui.add_space(2.0);
    changed |= toggle_row(
        ui,
        tr("Show Logs tab"),
        "",
        &mut tabs.show_logs,
        enabled,
    );
    ui.add_space(2.0);
    changed |= toggle_row(
        ui,
        tr("Show Local server tab"),
        "",
        &mut tabs.show_server,
        enabled,
    );
    ui.add_space(14.0);
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(tr("Tab order"))
                .font(theme::semi_font(12.5))
                .color(if enabled { theme::text() } else { theme::muted() }),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if tabs_reset_button(ui, enabled, reset_icons) {
                *tabs = InstanceTabs::default();
                changed = true;
            }
        });
    });
    ui.add_space(6.0);
    let visible = [
        true,
        tabs.show_files,
        tabs.show_screenshots,
        tabs.show_worlds,
        tabs.show_logs,
        tabs.show_server,
    ];
    changed |= tabs_order_bar(ui, salt, &mut tabs.order, visible, enabled, reset_icons);
    changed
}

fn instance_settings_content(app: &mut App, ui: &mut Ui) -> InstanceSettingsAction {
    let ctx = ui.ctx().clone();
    let reset_icons = reset_icon_textures(app, &ctx);
    let draft_id = app
        .instance_draft
        .as_ref()
        .map(|draft| draft.id.clone());
    let icon_path = app
        .instance_draft
        .as_ref()
        .and_then(|draft| draft.icon_path.clone());
    let icon_texture = icon_path
        .as_deref()
        .and_then(|path| app.texture_for(&ctx, path));
    let cube_icon = astral_icon_texture(app, &ctx, AstralIcon::CubeWire);
    let instance_meta = draft_id
        .as_deref()
        .and_then(|id| app.data.instance(id))
        .cloned();
    let is_horizon = instance_meta
        .as_ref()
        .map(|inst| inst.loader.is_horizon())
        .unwrap_or(false);
    let global_memory = app.data.memory_mb;
    let global_java = app.java.clone();
    let global_java_path = app.data.java_path.clone();
    let global_tabs = app.data.default_tabs.clone();
    let install_active = draft_id
        .as_deref()
        .map(|id| app.install_for(id).is_some())
        .unwrap_or(false);
    let game_running = draft_id
        .as_deref()
        .map(|id| {
            app.running
                .as_ref()
                .map(|run| run.instance_id == id)
                .unwrap_or(false)
        })
        .unwrap_or(false);
    let Some(draft) = app.instance_draft.as_mut() else {
        return InstanceSettingsAction::None;
    };

    let mut action = InstanceSettingsAction::None;
    match draft.tab {
        InstanceSettingsTab::General => {
            tab_heading(ui, tr("General"));

            ui.horizontal(|ui| {
                let (icon_rect, _) = ui.allocate_exact_size(vec2(76.0, 76.0), Sense::hover());
                let painter = ui.painter().clone();
                painter.rect_filled(icon_rect, Rounding::same(12.0), ASTRAL_SURFACE_4);
                painter.rect_stroke(
                    icon_rect,
                    Rounding::same(12.0),
                    Stroke::new(1.0, ASTRAL_SURFACE_5),
                );
                if let Some(texture) = icon_texture {
                    paint_rounded_texture(ui, icon_rect.shrink(4.0), 8.0, texture, Color32::WHITE);
                } else if let Some(texture) = cube_icon {
                    egui::Image::new(egui::load::SizedTexture::new(texture, vec2(40.0, 40.0)))
                        .tint(ASTRAL_PRIMARY)
                        .paint_at(
                            ui,
                            Rect::from_center_size(icon_rect.center(), vec2(40.0, 40.0)),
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
                    }
                });
            });
            ui.add_space(16.0);
            field_label(ui, tr("Name"));
            ui.add_sized(
                [ui.available_width(), 36.0],
                egui::TextEdit::singleline(&mut draft.name)
                    .vertical_align(Align::Center)
                    .margin(Margin::symmetric(10.0, 8.0)),
            );

            ui.add_space(18.0);
            section_heading(ui, tr("Information"));
            if let Some(inst) = &instance_meta {
                egui::Frame::none()
                    .fill(ASTRAL_ROW)
                    .rounding(Rounding::same(10.0))
                    .stroke(Stroke::new(1.0, ASTRAL_CONTROL))
                    .inner_margin(Margin::symmetric(12.0, 6.0))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.spacing_mut().item_spacing.y = 0.0;
                        info_row(ui, tr("Loader"), inst.loader.name());
                        info_divider(ui);
                        info_row(
                            ui,
                            tr("Loader version"),
                            if inst.loader_version.is_empty() {
                                tr("not installed")
                            } else {
                                inst.loader_version.as_str()
                            },
                        );
                        info_divider(ui);
                        info_row(ui, tr("Game version"), &inst.mc);
                    });
            }

            ui.add_space(18.0);
            section_heading(ui, tr("Instance management"));
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if secondary_button(ui, tr("Duplicate instance")).clicked() {
                    action = InstanceSettingsAction::Duplicate(draft.id.clone());
                }
                let can_reinstall = !install_active && !game_running;
                let reinstall_label = if install_active {
                    tr("Reinstalling…")
                } else {
                    tr("Reinstall")
                };
                if secondary_button_enabled(ui, reinstall_label, can_reinstall).clicked() {
                    action = InstanceSettingsAction::Reinstall(draft.id.clone());
                }
            });
            ui.add_space(18.0);
            section_heading_red(ui, tr("Danger zone"));
            if draft.confirm_delete {
                ui.label(
                    RichText::new(tr(
                        "Delete this instance and its saves/mods? This cannot be undone.",
                    ))
                    .font(theme::regular_font(11.5))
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
                        Color32::BLACK,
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
            } else {
                if accent_button_at(
                    ui,
                    Rect::from_min_size(ui.cursor().min, vec2(150.0, 36.0)),
                    tr("Delete instance"),
                    true,
                    theme::red(),
                    Color32::BLACK,
                    Some(("delete_instance", draft.id.as_str())),
                )
                .clicked()
                {
                    draft.confirm_delete = true;
                }
                ui.allocate_space(vec2(150.0, 36.0));
            }
        }
        InstanceSettingsTab::Launch => {
            tab_heading(ui, tr("Launch"));

            section_heading(ui, tr("Window"));
            if toggle_row(
                ui,
                tr("Custom window resolution"),
                "",
                &mut draft.resolution_override,
                true,
            ) {
                if draft.width.trim().is_empty() {
                    draft.width = "854".to_owned();
                }
                if draft.height.trim().is_empty() {
                    draft.height = "480".to_owned();
                }
            }
            ui.add_space(4.0);
            ui.add_enabled_ui(draft.resolution_override, |ui| {
                ui.horizontal(|ui| {
                    ui.add_sized(
                        [104.0, 34.0],
                        egui::TextEdit::singleline(&mut draft.width)
                            .hint_text(tr("Width"))
                            .vertical_align(Align::Center)
                            .margin(Margin::symmetric(10.0, 7.0)),
                    );
                    ui.label(RichText::new("×").color(theme::muted()));
                    ui.add_sized(
                        [104.0, 34.0],
                        egui::TextEdit::singleline(&mut draft.height)
                            .hint_text(tr("Height"))
                            .vertical_align(Align::Center)
                            .margin(Margin::symmetric(10.0, 7.0)),
                    );
                });
            });
            ui.add_space(6.0);
            toggle_row(
                ui,
                tr("Fullscreen"),
                "",
                &mut draft.fullscreen,
                true,
            );

            if !is_horizon {
                ui.add_space(14.0);
                section_heading(ui, "Java");
                toggle_row(
                    ui,
                    tr("Override Java runtime"),
                    "",
                    &mut draft.java_override,
                    true,
                );
                let current_java_path = current_java_path(
                    draft.java_override,
                    &draft.java_path,
                    &global_java_path,
                    global_java.as_ref(),
                );
                let mut shown_java_path = if draft.java_override {
                    draft.java_path.clone()
                } else {
                    current_java_path
                };
                ui.add_space(4.0);
                ui.add_enabled_ui(draft.java_override, |ui| {
                    ui.horizontal(|ui| {
                        let browse_w = 98.0;
                        let field_w = (ui.available_width() - browse_w - 8.0).max(120.0);
                        let field = if draft.java_override {
                            &mut draft.java_path
                        } else {
                            &mut shown_java_path
                        };
                        ui.add_sized(
                            [field_w, 36.0],
                            egui::TextEdit::singleline(field)
                                .hint_text(tr("Auto-detect"))
                                .vertical_align(Align::Center)
                                .margin(Margin::symmetric(10.0, 8.0)),
                        );
                        if secondary_button(ui, tr("Browse…")).clicked() && draft.java_override {
                            if let Some(path) = rfd::FileDialog::new()
                                .add_filter("Java", &["exe"])
                                .pick_file()
                            {
                                draft.java_path = path.display().to_string();
                            }
                        }
                    });
                });

                ui.add_space(14.0);
                section_heading(ui, tr("Memory"));
                toggle_row(
                    ui,
                    tr("Override default memory"),
                    "",
                    &mut draft.memory_override,
                    true,
                );
                let max_mb =
                    ((((crate::win::total_memory_mb() as u32) + 511) / 512) * 512).max(4096);
                let base_memory = if draft.memory_override {
                    draft.memory_mb
                } else {
                    global_memory
                };
                let mut effective_memory = base_memory.clamp(1024, max_mb);
                ui.add_space(2.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(tr("Allocated memory"))
                            .font(theme::semi_font(12.0))
                            .color(if draft.memory_override {
                                theme::text()
                            } else {
                                theme::muted()
                            }),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!(
                                "{:.1} GB",
                                effective_memory as f32 / 1024.0
                            ))
                            .font(theme::semi_font(12.0))
                            .color(if draft.memory_override {
                                theme::accent()
                            } else {
                                theme::muted()
                            }),
                        );
                    });
                });
                memory_slider(ui, &mut effective_memory, max_mb, draft.memory_override);
                if draft.memory_override && effective_memory != draft.memory_mb {
                    draft.memory_mb = effective_memory;
                }
            }

            ui.add_space(14.0);
            section_heading(ui, tr("Launch arguments"));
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
            ui.add_space(10.0);
            toggle_row(
                ui,
                tr("Disable logs"),
                "",
                &mut draft.disable_logs,
                true,
            );
        }
        InstanceSettingsTab::Hooks => {
            tab_heading(ui, tr("Hooks"));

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
        InstanceSettingsTab::Tabs => {
            tab_heading(ui, tr("Tabs"));
            let mut follows_defaults = draft.tabs.is_none();
            if toggle_row(
                ui,
                tr("Use defaults from Settings → Appearance"),
                "",
                &mut follows_defaults,
                true,
            ) {
                if follows_defaults {
                    draft.tabs = None;
                } else {
                    draft.tabs = Some(global_tabs.clone());
                }
            }
            ui.add_space(10.0);
            if let Some(tabs) = draft.tabs.as_mut() {
                let _ = instance_tabs_editor(ui, "instance_tabs", tabs, true, &reset_icons);
            } else {
                let mut preview = global_tabs.clone();
                let _ =
                    instance_tabs_editor(ui, "instance_tabs", &mut preview, false, &reset_icons);
            }
        }
    }
    action
}

fn section_heading_red(ui: &mut Ui, label: &str) {
    ui.label(
        RichText::new(label)
            .font(theme::semi_font(15.0))
            .color(theme::red()),
    );
    ui.add_space(6.0);
}

fn field_label(ui: &mut Ui, text: &str) {
    ui.label(
        RichText::new(text)
            .font(theme::semi_font(12.5))
            .color(theme::text()),
    );
    ui.add_space(6.0);
}



// ---------------------------------------------------------------------------
// Toasts
// ---------------------------------------------------------------------------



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
        } else if fill == theme::stop() {
            theme::stop_hover()
        } else if fill == theme::red() {
            theme::stop_hover()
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
    Compass,
    Grid,
    Image,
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
    File,
    Share,
    Cube,
    Box,
    Import,
    Download,
    Upload,
    Check,
    Shield,
    Sliders,
    Archive,
    Globe,
    Palette,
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
        Icon::Image => {
            let frame = Rect::from_center_size(c, vec2(r * 1.7, r * 1.35));
            painter.rect_stroke(frame, Rounding::same(2.0), stroke);
            painter.circle_stroke(c + vec2(-r * 0.38, -r * 0.24), r * 0.15, stroke);
            painter.add(Shape::line(
                vec![
                    c + vec2(-r * 1.5 * 0.42, r * 0.36),
                    c + vec2(-r * 0.14, -r * 0.06),
                    c + vec2(r * 0.12, r * 0.18),
                    c + vec2(r * 0.38, -r * 0.04),
                    c + vec2(r * 0.7, r * 0.36),
                ],
                stroke,
            ));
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
    painter.rect_filled(rect, Rounding::same(rounding), ASTRAL_SURFACE_4);
    if let Some(border) = border {
        painter.rect_stroke(rect, Rounding::same(rounding), Stroke::new(1.0, border));
    }
    paint_astral_icon(
        app,
        ui,
        Rect::from_center_size(
            rect.center(),
            vec2(rect.width() * 0.62, rect.height() * 0.62),
        ),
        AstralIcon::CubeWire,
        ASTRAL_PRIMARY,
    );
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
            SvgIcon::Package,
            SvgIcon::Plus,
            SvgIcon::X,
            SvgIcon::Eraser,
            SvgIcon::ArrowDown,
            SvgIcon::Download,
            SvgIcon::Restart,
            SvgIcon::FlagRu,
            SvgIcon::FlagEn,
            SvgIcon::FlagZhTw,
            SvgIcon::FlagZhCn,
            SvgIcon::FlagJa,
            SvgIcon::Java,
            SvgIcon::Trash,
            SvgIcon::More,
            SvgIcon::Minus,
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

    #[test]
    fn title_selection_extracts_char_range() {
        let make = |title: &str, anchor, focus| crate::app::ContentTitleSelection {
            instance_id: "inst".to_owned(),
            key: "key".to_owned(),
            title: title.to_owned(),
            anchor,
            focus,
            rect: Rect::NOTHING,
        };
        let forward = make("Allium Shaders", 7, 14);
        assert_eq!(forward.range(), (7, 14));
        assert_eq!(forward.selected_text().as_deref(), Some("Shaders"));

        let backward = make("Allium Shaders", 14, 7);
        assert_eq!(backward.range(), (7, 14));
        assert_eq!(backward.selected_text().as_deref(), Some("Shaders"));

        let empty = make("Allium Shaders", 5, 5);
        assert_eq!(empty.selected_text(), None);

        let cyrillic = make("Привет мир", 7, 10);
        assert_eq!(cyrillic.selected_text().as_deref(), Some("мир"));
    }
}
