use crate::app::{
    App, CreateStep, InstanceSettingsTab, InstanceTab, Page, SettingsTab, ThemeChoice,
    VersionMode,
};
use crate::i18n::{self, tr};
use crate::mc;
use crate::modrinth;
use crate::model::{
    format_bytes, format_playtime, format_relative, is_valid_username, open_folder, Instance, Loader,
};
use crate::theme;
use eframe::egui::{
    self, pos2, vec2, Align, Align2, Color32, Id, Layout, Margin, Mesh, Rect, Response, RichText,
    Rounding, ScrollArea, Sense, Shape, Stroke, Ui, Vec2,
};
use std::collections::HashSet;

const PAD: f32 = 24.0;

pub fn draw(app: &mut App, ctx: &egui::Context) {
    let screen = ctx.screen_rect();

    egui::SidePanel::left("sidebar")
        .exact_width(64.0)
        .resizable(false)
        .frame(
            egui::Frame::none()
                .fill(theme::sidebar())
                .inner_margin(Margin::same(0.0)),
        )
        .show(ctx, |ui| sidebar(app, ui));

    egui::SidePanel::right("right_panel")
        .exact_width(300.0)
        .resizable(false)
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
                .inner_margin(Margin::same(0.0)),
        )
        .show(ctx, |ui| {
            let base_page = match app.page {
                Page::Create | Page::Settings => app.previous_page.unwrap_or(Page::Home),
                page => page,
            };
            top_bar(app, ui, base_page);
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
    if app.account_modal {
        account_modal_overlay(app, ctx);
    }

    // Subtle border between the main area and the right panel.
    let x = screen.right() - 300.0;
    ctx.layer_painter(egui::LayerId::new(
        egui::Order::Background,
        Id::new("panel_border"),
    ))
    .vline(
        x,
        screen.y_range(),
        Stroke::new(1.0, theme::border_soft()),
    );
}

// ---------------------------------------------------------------------------
// Chrome
// ---------------------------------------------------------------------------

fn sidebar(app: &mut App, ui: &mut Ui) {
    ui.add_space(14.0);
    ui.vertical_centered(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(38.0, 38.0), Sense::hover());
        paint_logo(ui.painter(), rect);
    });
    ui.add_space(16.0);

    ui.vertical_centered(|ui| {
        ui.spacing_mut().item_spacing.y = 6.0;
        if nav_button(ui, Icon::Home, app.page == Page::Home, tr("Home")).clicked() {
            app.go_home();
        }
        if nav_button(ui, Icon::Grid, app.page == Page::Library, tr("Library")).clicked() {
            app.selected = None;
            app.previous_page = None;
            app.page = Page::Library;
        }

        ui.add_space(6.0);
        let (line, _) = ui.allocate_exact_size(vec2(26.0, 1.0), Sense::hover());
        ui.painter()
            .rect_filled(line, Rounding::ZERO, theme::border_soft());
        ui.add_space(4.0);

        let instances = app.data.instances.clone();
        let list_height = (ui.available_height() - 178.0).max(90.0);
        ScrollArea::vertical()
            .id_salt("sidebar_instances")
            .max_height(list_height)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.spacing_mut().item_spacing.y = 7.0;
                    let mut allocate_icon = |app: &mut App, inst: &Instance, draft: bool| {
                        let (rect, resp) =
                            ui.allocate_exact_size(vec2(40.0, 40.0), Sense::click());
                        let selected = !draft
                            && app.selected.as_deref() == Some(inst.id.as_str())
                            && app.page == Page::Instance;
                        if selected {
                            ui.painter().rect_stroke(
                                rect.expand(2.0),
                                Rounding::same(10.0),
                                Stroke::new(2.0, theme::accent()),
                            );
                        } else if draft {
                            ui.painter().rect_stroke(
                                rect.expand(2.0),
                                Rounding::same(10.0),
                                Stroke::new(1.5, theme::accent().gamma_multiply(0.7)),
                            );
                        }
                        paint_instance_icon(app, ui, &ui.painter().clone(), rect, inst);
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
                    };

                    for inst in &instances {
                        allocate_icon(app, inst, false);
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
                        allocate_icon(app, &draft, true);
                    }
                    ui.add_space(3.0);
                    if nav_button(ui, Icon::Plus, app.page == Page::Create, tr("Create instance"))
                        .clicked()
                    {
                        app.open_create();
                    }
                });
            });
    });

    ui.with_layout(Layout::bottom_up(Align::Center), |ui| {
        ui.add_space(12.0);
        let avatar = avatar_rect(ui, vec2(34.0, 34.0));
        paint_avatar(ui.painter(), avatar, &app.data.account);
        let resp = ui.interact(avatar, Id::new("sidebar_avatar"), Sense::click());
        if resp.clicked() {
            app.open_settings();
            app.settings_tab = SettingsTab::Defaults;
            app.account_buf = app.data.account.clone();
        }
        resp.on_hover_text(tr("Account"));

        ui.add_space(6.0);
        if nav_button(ui, Icon::Settings, app.page == Page::Settings, tr("Settings")).clicked() {
            app.open_settings();
        }
        ui.add_space(6.0);
    });
}

fn avatar_rect(ui: &mut Ui, size: Vec2) -> Rect {
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    rect
}

fn nav_button(ui: &mut Ui, icon: Icon, selected: bool, tooltip: &str) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(44.0, 40.0), Sense::click());
    let hovered = resp.hovered();
    if selected || hovered {
        ui.painter().rect_filled(
            rect,
            Rounding::same(10.0),
            if selected { theme::card() } else { theme::card_hover() },
        );
    }
    let color = if selected {
        theme::accent()
    } else if hovered {
        theme::text()
    } else {
        theme::muted()
    };
    paint_icon(ui.painter(), rect.shrink(10.0), icon, color, 1.7);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.on_hover_text(tooltip)
}

fn top_bar(app: &mut App, ui: &mut Ui, base_page: Page) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(width, 52.0), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, Rounding::ZERO, theme::bg());
    painter.hline(
        rect.x_range(),
        rect.bottom() - 0.5,
        Stroke::new(1.0, theme::border_soft()),
    );

    let back_rect = Rect::from_center_size(
        pos2(rect.left() + 28.0, rect.center().y),
        vec2(32.0, 32.0),
    );
    let enabled = base_page != Page::Home;
    let back_resp = ui.interact(
        back_rect,
        Id::new("nav_back"),
        if enabled { Sense::click() } else { Sense::hover() },
    );
    if back_resp.hovered() && enabled {
        painter.rect_filled(back_rect, Rounding::same(8.0), theme::card_hover());
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    paint_icon(
        painter,
        back_rect.shrink(9.0),
        Icon::Back,
        if enabled { theme::text() } else { theme::dim() },
        1.7,
    );
    if back_resp.clicked() && enabled {
        app.go_home();
    }

    let title = breadcrumb(app, base_page);
    painter.text(
        pos2(rect.left() + 54.0, rect.center().y),
        Align2::LEFT_CENTER,
        &title,
        theme::regular_font(13.0),
        theme::muted(),
    );

    // Status pill on the right.
    let (status_text, status_color) = if let Some(running) = &app.running {
        if let Some(inst) = app.data.instance(&running.instance_id) {
            (format!("{} {}", inst.name, tr("running")), theme::accent())
        } else {
            (tr("Game running").to_owned(), theme::accent())
        }
    } else {
        (tr("No instances running").to_owned(), theme::dim())
    };
    let galley = ui.fonts(|f| {
        f.layout_no_wrap(status_text, theme::regular_font(12.0), theme::muted())
    });
    let pill_w = galley.size().x + 34.0;
    let pill = Rect::from_center_size(
        pos2(rect.right() - 16.0 - pill_w / 2.0, rect.center().y),
        vec2(pill_w, 28.0),
    );
    painter.rect_filled(pill, Rounding::same(14.0), theme::card());
    painter.rect_stroke(
        pill,
        Rounding::same(14.0),
        Stroke::new(1.0, theme::border_soft()),
    );
    painter.circle_filled(
        pos2(pill.left() + 13.0, pill.center().y),
        4.0,
        status_color,
    );
    painter.galley(
        pos2(pill.left() + 23.0, pill.center().y - galley.size().y / 2.0),
        galley,
        theme::muted(),
    );
}

fn breadcrumb(app: &App, base_page: Page) -> String {
    match base_page {
        Page::Home => tr("Home").to_owned(),
        Page::Instance => {
            let name = app
                .selected_instance()
                .map(|i| i.name)
                .unwrap_or_else(|| tr("Instance").to_owned());
            if app.catalog.is_some() {
                format!("{}  ›  {name}  ›  {}", tr("Home"), tr("Install content"))
            } else {
                format!("{}  ›  {name}  ›  {}", tr("Home"), tab_name(app.tab))
            }
        }
        Page::Library => tr("Library").to_owned(),
        Page::Create => tr("Home  ›  Create instance").to_owned(),
        Page::Settings => tr("Settings").to_owned(),
    }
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
                                    let (thumb, _) = ui.allocate_exact_size(
                                        vec2(42.0, 42.0),
                                        Sense::hover(),
                                    );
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
                                    ui.with_layout(
                                        Layout::right_to_left(Align::Center),
                                        |ui| {
                                            if secondary_button(ui, tr("Open instance"))
                                                .clicked()
                                            {
                                                app.open_instance(&inst.id);
                                            }
                                        },
                                    );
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
                                    ui.ctx()
                                        .set_cursor_icon(egui::CursorIcon::PointingHand);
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
        if running { theme::red() } else { theme::accent() },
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
            pos2(kebab_rect.center().x, kebab_rect.center().y - 6.0 + i as f32 * 6.0),
            1.6,
            theme::muted(),
        );
    }
    if kebab_resp.clicked() {
        app.open_instance(&inst.id);
        return;
    }

    let click_rect =
        Rect::from_min_max(rect.min, pos2(kebab_rect.left() - 4.0, rect.max.y));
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

    let icon_rect = Rect::from_center_size(
        pos2(rect.left() + 40.0, rect.center().y),
        vec2(36.0, 36.0),
    );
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
        Rect::from_center_size(
            pos2(rect.right() - 26.0, rect.center().y),
            vec2(18.0, 18.0),
        ),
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
                    if active { theme::text() } else { theme::muted() },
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
        Rect::from_center_size(
            pos2(rect.right() - 18.0, rect.center().y),
            vec2(16.0, 16.0),
        ),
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
        let (rect, resp) =
            ui.allocate_exact_size(vec2(ui.available_width(), 42.0), Sense::click());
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
            if notice.error { Icon::Close } else { Icon::Check },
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
        let bar = Rect::from_min_size(
            rect.min + vec2(12.0, 38.0),
            vec2(rect.width() - 24.0, 6.0),
        );
        ui.painter()
            .rect_filled(bar, Rounding::same(3.0), theme::card_active());
        let fraction = install.progress_fraction().max(if install.done { 1.0 } else { 0.03 });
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
                format!("{} / {}", format_bytes(install.current), format_bytes(install.total))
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
fn news_card(
    ui: &mut Ui,
    title: &str,
    date: &str,
    c1: Color32,
    c2: Color32,
    url: &str,
) {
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
            let path = hit
                .icon_url
                .as_ref()
                .and_then(|url| icon_paths.get(url))?;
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
        painter.rect_stroke(
            rect,
            Rounding::same(9.0),
            Stroke::new(1.0, theme::border()),
        );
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
    painter.rect_stroke(
        rect,
        Rounding::same(9.0),
        Stroke::new(1.0, theme::border()),
    );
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

    ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.add_space(PAD);
            ui.horizontal(|ui| {
                ui.add_space(PAD);
                ui.vertical(|ui| {
                    ui.set_width((ui.available_width() - PAD).max(240.0));

                    ui.horizontal(|ui| {
                        if secondary_button(ui, tr("‹  Content")).clicked() {
                            close = true;
                        }
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(tr("Install content"))
                                .font(theme::bold_font(26.0))
                                .color(theme::text()),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            egui::Frame::none()
                                .fill(theme::card())
                                .stroke(Stroke::new(1.0, theme::border_soft()))
                                .rounding(Rounding::same(14.0))
                                .inner_margin(Margin::symmetric(12.0, 6.0))
                                .show(ui, |ui| {
                                    ui.label(
                                        RichText::new(format!("{}  •  {}", inst.name, inst.mc))
                                            .font(theme::regular_font(11.0))
                                            .color(theme::muted()),
                                    );
                                });
                        });
                    });
                    ui.add_space(14.0);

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
                                let (rect, _) =
                                    ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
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
                                let (icon_rect, _) =
                                    ui.allocate_exact_size(vec2(92.0, 92.0), Sense::hover());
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
                                            "{}  •  {}  •  {} downloads",
                                            view.hit.author,
                                            project.categories.join(", "),
                                            format_downloads(project.downloads)
                                        ))
                                        .font(theme::regular_font(11.5))
                                        .color(theme::muted()),
                                    );
                                    ui.add_space(8.0);
                                    ui.horizontal(|ui| {
                                        if accent_button(ui, tr("Install"), true).clicked() {
                                            app.install_catalog_project(view.hit.clone());
                                        }
                                        if secondary_icon_button(
                                            ui,
                                            tr("Open in browser"),
                                            Icon::Globe,
                                        )
                                        .clicked()
                                        {
                                            ui.ctx().open_url(egui::OpenUrl::new_tab(
                                                catalog_project_url(&view.hit),
                                            ));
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
                                RichText::new(format!(
                                    "{} ({})",
                                    tr("Versions"),
                                    view.versions.len()
                                ))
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
                                let (row, _) = ui.allocate_exact_size(
                                    vec2(ui.available_width(), 48.0),
                                    Sense::hover(),
                                );
                                ui.painter().rect_filled(
                                    row,
                                    Rounding::same(8.0),
                                    theme::card(),
                                );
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
                                        if chip(ui, "CurseForge", catalog.source == crate::app::CatalogSource::CurseForge).clicked() {
                                            new_source = Some(crate::app::CatalogSource::CurseForge);
                                        }
                                        if chip(ui, "Modrinth", catalog.source == crate::app::CatalogSource::Modrinth).clicked() {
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
                        if response.lost_focus()
                            && ui.input(|i| i.key_pressed(egui::Key::Enter))
                        {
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
                                        .selectable_label(
                                            catalog.category.is_none(),
                                            tr("All categories"),
                                        )
                                        .clicked()
                                    {
                                        new_category = Some(None);
                                    }
                                    for (slug, label) in
                                        catalog_categories(&catalog.project_type)
                                    {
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
                                RichText::new(format!(
                                    "{}: {}",
                                    tr("Found"),
                                    catalog.total_hits
                                ))
                                .font(theme::regular_font(10.5))
                                .color(theme::dim()),
                            );
                        }
                    });
                    ui.add_space(12.0);

                    if catalog.loading {
                        ui.horizontal(|ui| {
                            let (rect, _) =
                                ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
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
                        let (rect, _) = ui.allocate_exact_size(
                            vec2(ui.available_width(), 130.0),
                            Sense::hover(),
                        );
                        ui.painter().rect_filled(rect, Rounding::same(12.0), theme::card());
                        ui.painter().text(
                            rect.center(),
                            Align2::CENTER_CENTER,
                            tr("No results. Try a different query or content type."),
                            theme::regular_font(12.0),
                            theme::muted(),
                        );
                    }

                    for hit in &catalog.results {
                        let (rect, _) = ui.allocate_exact_size(
                            vec2(ui.available_width(), 104.0),
                            Sense::hover(),
                        );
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
                        let icon_rect =
                            Rect::from_min_size(rect.min + vec2(14.0, 20.0), vec2(64.0, 64.0));
                        paint_catalog_icon(
                            app,
                            ui,
                            &painter,
                            icon_rect,
                            hit,
                            &catalog.icon_paths,
                        );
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
                                "{}  •  {} downloads  •  {}",
                                hit.author,
                                format_downloads(hit.downloads),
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
                            ui.painter().rect_filled(
                                browser,
                                Rounding::same(7.0),
                                theme::card_active(),
                            );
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
                            ui.ctx().open_url(egui::OpenUrl::new_tab(
                                catalog_project_url(hit),
                            ));
                        }

                        let click_rect = Rect::from_min_max(
                            rect.min,
                            pos2(browser.left() - 4.0, rect.max.y),
                        );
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
                            if secondary_button(ui, tr("‹  Previous")).clicked()
                                && catalog.page > 0
                            {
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
                            if secondary_button(ui, tr("Next  ›")).clicked()
                                && catalog.page + 1 < pages
                            {
                                new_page = Some(catalog.page + 1);
                            }
                        });
                    }
                    ui.add_space(24.0);
                });
            });
        });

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
    let Some(inst) = app.selected_instance() else {
        app.go_home();
        return;
    };

    if app.catalog.is_some() {
        content_installer_page(app, ui, &inst);
        return;
    }

    ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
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

                    let (header_rect, _) = ui.allocate_exact_size(
                        vec2(ui.available_width(), 70.0),
                        Sense::hover(),
                    );
                    let painter = ui.painter().with_clip_rect(header_rect);
                    let thumb =
                        Rect::from_min_size(header_rect.min + vec2(0.0, 1.0), vec2(66.0, 66.0));
                    paint_instance_icon(app, ui, &painter, thumb, &inst);
                    painter.text(
                        pos2(thumb.right() + 14.0, header_rect.top() + 20.0),
                        Align2::LEFT_CENTER,
                        &inst.name,
                        theme::bold_font(27.0),
                        theme::text(),
                    );
                    painter.text(
                        pos2(thumb.right() + 14.0, header_rect.top() + 48.0),
                        Align2::LEFT_CENTER,
                        format!(
                            "{}  •  {}",
                            inst.meta_line(),
                            if inst.playtime > 0 {
                                format_playtime(inst.playtime)
                            } else {
                                tr("0 minutes").to_owned()
                            }
                        ),
                        theme::regular_font(12.0),
                        theme::muted(),
                    );

                    let button_w = 96.0;
                    let button_rect = Rect::from_center_size(
                        pos2(header_rect.right() - button_w / 2.0, header_rect.center().y),
                        vec2(button_w, 34.0),
                    );
                    let (label, fill, fg, enabled) = if running {
                        (tr("■  Stop"), theme::red(), Color32::WHITE, true)
                    } else if installing {
                        (tr("Installing…"), theme::card_active(), theme::muted(), false)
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
                        pos2(button_rect.left() - 22.0, header_rect.center().y),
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
                    paint_icon(
                        &gear_painter,
                        gear_rect.shrink(9.0),
                        Icon::Settings,
                        if gear.hovered() { theme::text() } else { theme::muted() },
                        1.5,
                    );
                    if gear.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if gear.clicked() {
                        app.open_instance_settings(&inst.id);
                    }

                    ui.add_space(12.0);
                    tabs(app, ui);
                    ui.add_space(14.0);

                    match app.tab {
                        InstanceTab::Content => content_tab(app, ui, &inst),
                        InstanceTab::Files => files_tab(app, ui, &inst),
                        InstanceTab::Worlds => worlds_tab(app, ui, &inst),
                        InstanceTab::Server => server_tab(app, ui, &inst),
                        InstanceTab::Logs => logs_tab(app, ui, &inst),
                    }
                    ui.add_space(24.0);
                });
            });
        });
}

fn tabs(app: &mut App, ui: &mut Ui) {
    ui.horizontal(|ui| {
        for (tab, label) in [
            (InstanceTab::Content, tr("Content")),
            (InstanceTab::Files, tr("Files")),
            (InstanceTab::Worlds, tr("Worlds")),
            (InstanceTab::Server, tr("Local server")),
            (InstanceTab::Logs, tr("Logs")),
        ] {
            let active = app.tab == tab;
            let galley = ui.fonts(|f| {
                f.layout_no_wrap(
                    label.to_owned(),
                    if active {
                        theme::semi_font(13.0)
                    } else {
                        theme::regular_font(13.0)
                    },
                    if active { theme::accent() } else { theme::muted() },
                )
            });
            let size = vec2(galley.size().x + 26.0, 32.0);
            let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
            if active {
                ui.painter()
                    .rect_filled(rect, Rounding::same(8.0), Color32::from_rgb(21, 42, 31));
            } else if resp.hovered() {
                ui.painter()
                    .rect_filled(rect, Rounding::same(8.0), theme::card_hover());
            }
            ui.painter().galley(
                pos2(
                    rect.center().x - galley.size().x / 2.0,
                    rect.center().y - galley.size().y / 2.0,
                ),
                galley,
                if active { theme::accent() } else { theme::muted() },
            );
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if resp.clicked() {
                app.tab = tab;
            }
        }
    });
}

fn toolbar(app: &mut App, ui: &mut Ui, inst: &Instance) {
    ui.horizontal(|ui| {
        let search_w = (ui.available_width() - 400.0).max(120.0);
        ui.add_sized(
            [search_w, 34.0],
            egui::TextEdit::singleline(&mut app.mod_search)
                .hint_text(tr("Search content…"))
                .vertical_align(Align::Center)
                .margin(Margin::symmetric(10.0, 7.0)),
        );

        if accent_button(ui, tr("Install content"), true).clicked() {
            app.open_catalog(&inst.id);
        }
        if secondary_button(ui, tr("Update all")).clicked() {
            app.update_content(&inst.id);
        }
        if secondary_button(ui, tr("Open folder")).clicked() {
            open_folder(&app.paths.instance_dir(inst));
        }
    });
}

fn content_tab(app: &mut App, ui: &mut Ui, inst: &Instance) {
    toolbar(app, ui, inst);
    ui.add_space(10.0);

    let query = app.mod_search.trim().to_lowercase();
    let entries = modrinth::read_entries(&app.paths, inst);
    let installed_files: HashSet<String> = entries
        .iter()
        .map(|entry| entry.file_name.clone())
        .collect();

    let filtered_entries: Vec<modrinth::ContentEntry> = entries
        .iter()
        .filter(|entry| {
            query.is_empty()
                || entry.title.to_lowercase().contains(&query)
                || entry.file_name.to_lowercase().contains(&query)
        })
        .cloned()
        .collect();

    let mods = mc::scan_mods(inst, &app.paths);
    let filtered_mods: Vec<(String, bool)> = mods
        .into_iter()
        .filter(|(name, _)| !installed_files.contains(name))
        .filter(|(name, _)| query.is_empty() || name.to_lowercase().contains(&query))
        .collect();

    if filtered_entries.is_empty() && filtered_mods.is_empty() {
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
            if query.is_empty() {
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

    for entry in &filtered_entries {
        content_entry_row(app, ui, inst, entry);
        ui.add_space(6.0);
    }

    for (name, mut enabled) in filtered_mods {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 48.0), Sense::hover());
        let hovered = ui
            .input(|i| i.pointer.hover_pos())
            .map(|p| rect.contains(p))
            .unwrap_or(false);
        let painter = ui.painter();
        painter.rect_filled(
            rect,
            Rounding::same(9.0),
            if hovered {
                theme::card_hover()
            } else {
                theme::card()
            },
        );
        painter.rect_stroke(
            rect,
            Rounding::same(9.0),
            Stroke::new(1.0, theme::border_soft()),
        );

        let icon = Rect::from_min_size(rect.min + vec2(10.0, 10.0), vec2(28.0, 28.0));
        painter.rect_filled(icon, Rounding::same(7.0), Color32::from_rgb(30, 34, 44));
        paint_icon(
            painter,
            icon.shrink(8.0),
            Icon::Layers,
            theme::accent(),
            1.5,
        );
        let text_clip = Rect::from_min_max(
            pos2(icon.right() + 12.0, rect.top()),
            pos2(rect.right() - 60.0, rect.bottom()),
        );
        painter.with_clip_rect(text_clip).text(
            pos2(icon.right() + 12.0, rect.center().y),
            Align2::LEFT_CENTER,
            &name,
            theme::regular_font(13.0),
            if enabled {
                theme::text()
            } else {
                theme::muted()
            },
        );

        let switch_rect = Rect::from_center_size(
            pos2(rect.right() - 28.0, rect.center().y),
            vec2(38.0, 22.0),
        );
        let resp = switch_at(ui, switch_rect, enabled, ("mod_switch", &name));
        if resp.clicked() {
            app.toggle_mod(&inst.id, &name, !enabled);
            enabled = !enabled;
        }
        ui.add_space(6.0);
    }
}

fn content_entry_row(app: &mut App, ui: &mut Ui, inst: &Instance, entry: &modrinth::ContentEntry) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0), Sense::hover());
    let hovered = ui
        .input(|i| i.pointer.hover_pos())
        .map(|p| rect.contains(p))
        .unwrap_or(false);
    let painter = ui.painter();
    painter.rect_filled(
        rect,
        Rounding::same(9.0),
        if hovered {
            theme::card_hover()
        } else {
            theme::card()
        },
    );
    painter.rect_stroke(
        rect,
        Rounding::same(9.0),
        Stroke::new(1.0, theme::border_soft()),
    );

    let icon = Rect::from_min_size(rect.min + vec2(10.0, 10.0), vec2(32.0, 32.0));
    let icon_texture = entry
        .icon_url
        .as_deref()
        .and_then(|url| app.icon_texture_for(ui.ctx(), url));
    let color = Color32::from_rgb(
        35 + (entry.title.len() as u8 % 30),
        55 + (entry.title.len() as u8 % 40),
        55 + (entry.title.len() as u8 % 35),
    );
    painter.rect_filled(icon, Rounding::same(8.0), color);
    if let Some(texture) = icon_texture {
        painter.image(
            texture,
            icon.shrink(1.0),
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
            Color32::WHITE,
        );
    } else {
        painter.text(
            icon.center(),
            Align2::CENTER_CENTER,
            entry.title.chars().next().unwrap_or('?').to_uppercase().to_string(),
            theme::bold_font(16.0),
            theme::text(),
        );
    }

    let text_clip = Rect::from_min_max(
        pos2(icon.right() + 12.0, rect.top()),
        pos2(rect.right() - 110.0, rect.bottom()),
    );
    let text_painter = painter.with_clip_rect(text_clip);
    text_painter.text(
        pos2(icon.right() + 12.0, rect.top() + 18.0),
        Align2::LEFT_CENTER,
        &entry.title,
        theme::semi_font(13.0),
        if entry.enabled {
            theme::text()
        } else {
            theme::muted()
        },
    );
    text_painter.text(
        pos2(icon.right() + 12.0, rect.top() + 36.0),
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
        theme::regular_font(10.5),
        theme::muted(),
    );

    let switch_rect = Rect::from_center_size(
        pos2(rect.right() - 28.0, rect.center().y),
        vec2(38.0, 22.0),
    );
    let switch = switch_at(ui, switch_rect, entry.enabled, ("content_switch", &entry.project_id));
    if switch.clicked() {
        app.toggle_content_entry(&inst.id, &entry.project_id, !entry.enabled);
    }

    let delete_rect = Rect::from_center_size(
        pos2(rect.right() - 64.0, rect.center().y),
        vec2(24.0, 24.0),
    );
    let delete = ui.interact(
        delete_rect,
        Id::new(("content_delete", &entry.project_id)),
        Sense::click(),
    );
    if delete.hovered() {
        ui.painter()
            .rect_filled(delete_rect, Rounding::same(6.0), theme::card_active());
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    paint_icon(
        ui.painter(),
        delete_rect.shrink(7.0),
        Icon::Close,
        if delete.hovered() { theme::red() } else { theme::muted() },
        1.5,
    );
    if delete.clicked() {
        app.delete_content_entry(&inst.id, &entry.project_id);
    }
}

fn files_tab(app: &mut App, ui: &mut Ui, inst: &Instance) {
    ui.horizontal(|ui| {
        if ui.button(tr("Open instance folder")).clicked() {
            open_folder(&app.paths.instance_dir(inst));
        }
        ui.label(
            RichText::new(inst.meta_line())
                .font(theme::regular_font(12.0))
                .color(theme::muted()),
        );
    });
    ui.add_space(10.0);

    let dir = app.paths.instance_dir(inst);
    let mut entries: Vec<(String, bool, u64)> = Vec::new();
    if let Ok(read) = std::fs::read_dir(&dir) {
        for entry in read.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with('.') {
                continue;
            }
            let is_dir = entry.path().is_dir();
            let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
            entries.push((name, is_dir, size));
        }
    }
    entries.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.to_lowercase().cmp(&b.0.to_lowercase())));

    if entries.is_empty() {
        ui.label(
            RichText::new(tr("Instance folder is empty — launch the game once to populate it."))
                .font(theme::regular_font(12.0))
                .color(theme::muted()),
        );
        return;
    }

    for (name, is_dir, size) in entries {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::hover());
        let hovered = ui
            .input(|i| i.pointer.hover_pos())
            .map(|p| rect.contains(p))
            .unwrap_or(false);
        if hovered {
            ui.painter()
                .rect_filled(rect, Rounding::same(8.0), theme::card_hover());
        }
        paint_icon(
            ui.painter(),
            Rect::from_min_size(rect.min + vec2(8.0, 9.0), vec2(20.0, 20.0)),
            if is_dir { Icon::Folder } else { Icon::File },
            if is_dir { theme::accent() } else { theme::muted() },
            1.5,
        );
        ui.painter().text(
            pos2(rect.left() + 38.0, rect.center().y),
            Align2::LEFT_CENTER,
            &name,
            theme::regular_font(12.5),
            theme::text(),
        );
        if !is_dir {
            ui.painter().text(
                pos2(rect.right() - 10.0, rect.center().y),
                Align2::RIGHT_CENTER,
                format_bytes(size),
                theme::regular_font(11.0),
                theme::muted(),
            );
        }
        ui.add_space(3.0);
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
                                app.world_delete_confirm =
                                    Some((inst.id.clone(), world.clone()));
                            }
                            if secondary_button(ui, tr("Open")).clicked() {
                                open_folder(
                                    &app.paths
                                        .instance_dir(inst)
                                        .join("saves")
                                        .join(&world),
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

fn server_tab(app: &mut App, ui: &mut Ui, inst: &Instance) {
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_millis(700));
    let config = crate::server::ServerConfig::load(&app.paths, inst);
    let folder = config.folder_path(&app.paths, inst);
    let running = app
        .server
        .as_ref()
        .map(|server| server.instance_id == inst.id)
        .unwrap_or(false);
    let another_running = app
        .server
        .as_ref()
        .map(|server| server.instance_id != inst.id)
        .unwrap_or(false);

    ui.horizontal(|ui| {
        ui.label(
            RichText::new(tr("Local server"))
                .font(theme::semi_font(18.0))
                .color(theme::text()),
        );
        ui.add_space(8.0);
        let (status_rect, _) = ui.allocate_exact_size(vec2(96.0, 24.0), Sense::hover());
        ui.painter().rect_filled(
            status_rect,
            Rounding::same(12.0),
            if running {
                Color32::from_rgb(21, 64, 40)
            } else {
                theme::card()
            },
        );
        ui.painter().text(
            status_rect.center(),
            Align2::CENTER_CENTER,
            if running {
                tr("Running")
            } else {
                tr("Stopped")
            },
            theme::regular_font(10.5),
            if running { theme::accent() } else { theme::muted() },
        );
    });
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        if accent_button(ui, tr("Start"), !running && !another_running).clicked() {
            app.start_server(&inst.id);
        }
        if secondary_button(ui, tr("Stop")).clicked() && running {
            app.stop_server();
        }
        if secondary_button(ui, tr("Kill")).clicked() && running {
            app.kill_server();
        }
        if secondary_button(ui, tr("Open folder")).clicked() {
            open_folder(&folder);
        }
        if secondary_button(ui, tr("Settings")).clicked() {
            if app.server_settings_open {
                app.server_settings_open = false;
            } else {
                app.open_server_settings(&inst.id);
            }
        }
    });

    if another_running {
        ui.add_space(8.0);
        ui.label(
            RichText::new(tr("Another local server is already running."))
                .font(theme::regular_font(11.0))
                .color(theme::red()),
        );
    }

    if app.server_settings_open {
        ui.add_space(12.0);
        server_settings_panel(app, ui, inst, &config);
    }

    ui.add_space(14.0);
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(tr("Console"))
                .font(theme::semi_font(13.0))
                .color(theme::text()),
        );
        if running {
            let started = app
                .server
                .as_ref()
                .map(|server| server.started.elapsed().as_secs())
                .unwrap_or(0);
            ui.label(
                RichText::new(format!(
                    "{} {}s",
                    tr("uptime"),
                    started
                ))
                .font(theme::regular_font(10.0))
                .color(theme::dim()),
            );
        }
    });
    ui.add_space(6.0);
    let log_text = if running {
        app.server
            .as_ref()
            .map(|server| server.output(400).join("\n"))
            .unwrap_or_default()
    } else {
        crate::server::tail_log(&folder, 400)
    };
    if log_text.trim().is_empty() {
        ui.label(
            RichText::new(tr("Server console is empty. Start the server to see logs here."))
                .font(theme::regular_font(11.0))
                .color(theme::muted()),
        );
    } else {
        let job = log_layout(&log_text);
        egui::Frame::none()
            .fill(Color32::from_rgb(12, 12, 15))
            .stroke(Stroke::new(1.0, theme::border_soft()))
            .rounding(Rounding::same(10.0))
            .inner_margin(Margin::same(12.0))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.set_max_height(320.0);
                ScrollArea::both()
                    .auto_shrink([false, false])
                    .stick_to_bottom(true)
                    .max_height(296.0)
                    .show(ui, |ui| {
                        ui.add(
                            egui::Label::new(job)
                                .wrap_mode(egui::TextWrapMode::Extend),
                        );
                    });
            });
    }

    ui.add_space(16.0);
    ui.label(
        RichText::new(tr("Server content"))
            .font(theme::semi_font(16.0))
            .color(theme::text()),
    );
    ui.add_space(6.0);
    if !folder.exists() {
        ui.label(
            RichText::new(tr("Server folder does not exist yet. Choose it in Settings."))
                .font(theme::regular_font(11.0))
                .color(theme::muted()),
        );
        return;
    }
    let files = crate::server::content(&folder);
    if files.is_empty() {
        ui.label(
            RichText::new(tr("No mods or other content in the server folder yet."))
                .font(theme::regular_font(11.0))
                .color(theme::muted()),
        );
        return;
    }
    for (dir, label) in crate::server::CONTENT_DIRS {
        let group: Vec<&crate::server::ServerContentFile> =
            files.iter().filter(|file| file.folder == dir).collect();
        if group.is_empty() {
            continue;
        }
        ui.add_space(8.0);
        ui.label(
            RichText::new(format!("{} ({})", tr(label), group.len()))
                .font(theme::semi_font(11.0))
                .color(theme::muted()),
        );
        ui.add_space(4.0);
        for file in group {
            let (rect, _) =
                ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::hover());
            let hovered = ui
                .input(|i| i.pointer.hover_pos())
                .map(|pointer| rect.contains(pointer))
                .unwrap_or(false);
            if hovered {
                ui.painter()
                    .rect_filled(rect, Rounding::same(8.0), theme::card_hover());
            }
            paint_icon(
                ui.painter(),
                Rect::from_min_size(rect.min + vec2(8.0, 7.0), vec2(20.0, 20.0)),
                Icon::File,
                if file.enabled { theme::accent() } else { theme::dim() },
                1.4,
            );
            ui.painter().text(
                pos2(rect.left() + 36.0, rect.center().y),
                Align2::LEFT_CENTER,
                &file.name,
                theme::regular_font(12.0),
                if file.enabled { theme::text() } else { theme::muted() },
            );
            ui.painter().text(
                pos2(rect.right() - 66.0, rect.center().y),
                Align2::RIGHT_CENTER,
                format_bytes(file.size),
                theme::regular_font(9.5),
                theme::dim(),
            );
            let switch_rect = Rect::from_center_size(
                pos2(rect.right() - 24.0, rect.center().y),
                vec2(38.0, 22.0),
            );
            if switch_at(ui, switch_rect, file.enabled, ("server_switch", &file.name)).clicked()
            {
                if let Err(error) =
                    crate::server::toggle_content(&folder, file, !file.enabled)
                {
                    app.notify_error(error);
                }
            }
        }
    }
}

fn server_settings_panel(
    app: &mut App,
    ui: &mut Ui,
    inst: &Instance,
    _config: &crate::server::ServerConfig,
) {
    let needs_draft = app
        .server_config_draft
        .as_ref()
        .map(|(id, _)| id != &inst.id)
        .unwrap_or(true);
    if needs_draft {
        app.server_config_draft = Some((
            inst.id.clone(),
            crate::server::ServerConfig::load(&app.paths, inst),
        ));
    }
    let Some((_, mut config)) = app.server_config_draft.clone() else {
        return;
    };
    let mut save = false;
    let mut cancel = false;
    egui::Frame::none()
        .fill(theme::card())
        .stroke(Stroke::new(1.0, theme::border_soft()))
        .rounding(Rounding::same(11.0))
        .inner_margin(Margin::same(14.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(tr("Server settings"))
                        .font(theme::semi_font(13.0))
                        .color(theme::text()),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if accent_button(ui, tr("Save"), true).clicked() {
                        save = true;
                    }
                    if secondary_button(ui, tr("Cancel")).clicked() {
                        cancel = true;
                    }
                });
            });
            ui.add_space(10.0);
            field_label(ui, tr("Server folder"));
            ui.horizontal(|ui| {
                let width = (ui.available_width() - 120.0).max(160.0);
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
                    }
                }
            });
            ui.add_space(10.0);
            field_label(ui, tr("Server jar / script"));
            ui.horizontal(|ui| {
                let width = (ui.available_width() - 250.0).max(140.0);
                ui.add_sized(
                    [width, 34.0],
                    egui::TextEdit::singleline(&mut config.jar)
                        .hint_text("server.jar / run.bat")
                        .vertical_align(Align::Center)
                        .margin(Margin::symmetric(10.0, 7.0)),
                );
                if secondary_button(ui, tr("Browse…")).clicked() {
                    if let Some(path) = rfd::FileDialog::new()
                        .add_filter("Server jar / script", &["jar", "bat", "cmd", "sh"])
                        .pick_file()
                    {
                        config.jar = path.display().to_string();
                    }
                }
                if secondary_button(ui, tr("Detect")).clicked() {
                    let folder = std::path::PathBuf::from(config.folder.trim());
                    if let Some(jar) = crate::server::detect_jar(&folder) {
                        config.jar = jar
                            .strip_prefix(&folder)
                            .unwrap_or(&jar)
                            .display()
                            .to_string();
                    } else {
                        app.notify_error(tr("No server jar found in the server folder"));
                    }
                }
            });
            ui.add_space(10.0);
            field_label(ui, tr("Java path (optional)"));
            ui.horizontal(|ui| {
                let width = (ui.available_width() - 120.0).max(160.0);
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
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(tr("Memory"))
                        .font(theme::regular_font(11.5))
                        .color(theme::muted()),
                );
                ui.add(
                    egui::Slider::new(&mut config.memory_mb, 1024..=16384)
                        .step_by(512.0)
                        .suffix(" MB"),
                );
            });
            ui.add_space(8.0);
            field_label(ui, tr("JVM arguments (optional)"));
            ui.add(
                egui::TextEdit::singleline(&mut config.jvm_args)
                    .hint_text("-XX:+UseG1GC")
                    .desired_width(f32::INFINITY),
            );
            ui.add_space(8.0);
            field_label(ui, tr("Server arguments"));
            ui.add(
                egui::TextEdit::singleline(&mut config.server_args)
                    .hint_text("nogui")
                    .desired_width(f32::INFINITY),
            );
            ui.add_space(6.0);
            settings_toggle_row(
                ui,
                tr("Accept Minecraft EULA for this server"),
                "",
                &mut config.eula,
            );
        });
    if save {
        app.save_server_config(&inst.id, config);
    } else if cancel {
        app.server_settings_open = false;
        app.server_config_draft = None;
    } else if let Some((_, current)) = app.server_config_draft.as_mut() {
        *current = config;
    }
}

fn logs_tab(app: &mut App, ui: &mut Ui, inst: &Instance) {
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_secs(1));
    let log_text = mc::tail_log(inst, &app.paths, 400);
    ui.horizontal(|ui| {
        if ui.button(tr("Refresh")).clicked() {
            app.log_refresh = app.log_refresh.wrapping_add(1);
            ui.ctx().request_repaint();
        }
        if ui.button(tr("Copy log")).clicked() {
            ui.ctx().copy_text(log_text.clone());
            app.notify(tr("Log copied to clipboard"));
        }
        if ui.button(tr("Open logs folder")).clicked() {
            open_folder(&app.paths.instance_logs(inst));
        }
    });
    ui.add_space(8.0);

    let job = log_layout(&log_text);
    egui::Frame::none()
        .fill(Color32::from_rgb(12, 12, 15))
        .stroke(Stroke::new(1.0, theme::border_soft()))
        .rounding(Rounding::same(10.0))
        .inner_margin(Margin::same(12.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_max_height(420.0);
            ScrollArea::both()
                .auto_shrink([false, false])
                .max_height(396.0)
                .show(ui, |ui| {
                    ui.add(
                        egui::Label::new(job).wrap_mode(egui::TextWrapMode::Extend),
                    );
                });
        });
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
            egui::Frame::none()
                .fill(theme::panel())
                .stroke(Stroke::new(1.0, theme::border()))
                .rounding(Rounding::same(14.0))
                .show(ui, |ui| {
                    ui.set_width(w);
                    ui.set_height(h);
                    add(ui, app);
                });
        });
}

fn modal_header(ui: &mut Ui, title: &str, icon: Option<Icon>) -> bool {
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
        paint_icon(
            &painter,
            Rect::from_center_size(pos2(x + 9.0, cy), vec2(18.0, 18.0)),
            icon,
            theme::text(),
            1.6,
        );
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
        .fonts(|f| {
            f.layout_no_wrap(label.to_owned(), theme::semi_font(12.5), theme::text())
        })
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
    rounded_border(
        ui.painter(),
        rect,
        8.0,
        fill,
        theme::border(),
    );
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
        .fonts(|f| {
            f.layout_no_wrap(label.to_owned(), theme::semi_font(12.0), theme::text())
        })
        .size()
        .x
        + 54.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(width.max(120.0), 34.0), Sense::click());
    let fill = if resp.hovered() {
        theme::card_hover()
    } else {
        theme::card()
    };
    rounded_border(
        ui.painter(),
        rect,
        8.0,
        fill,
        theme::border(),
    );
    paint_icon(
        ui.painter(),
        Rect::from_center_size(
            pos2(rect.left() + 18.0, rect.center().y),
            vec2(15.0, 15.0),
        ),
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
            Rect::from_center_size(
                pos2(rect.left() + 15.0, rect.center().y),
                vec2(12.0, 12.0),
            ),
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
        if modal_header(ui, tr("Create instance"), None) {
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
            RichText::new(
                tr("An instance is a Minecraft setup with a specific loader, version, and mods."),
            )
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
    paint_icon(
        painter,
        icon_rect.shrink(12.0),
        icon,
        theme::text(),
        1.5,
    );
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
                                egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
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
                                        egui::TextEdit::singleline(
                                            &mut app.create.loader_version,
                                        )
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
                                            egui::ScrollArea::vertical()
                                                .max_height(260.0)
                                                .show(ui, |ui| {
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
                                                });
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
            let (rect, resp) =
                ui.allocate_exact_size(vec2(30.0, 30.0), Sense::click());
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
        if modal_header(ui, tr("Add account"), Some(Icon::Cup)) {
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

fn settings_modal_overlay(app: &mut App, ctx: &egui::Context) {
    modal_overlay(app, ctx, 960.0, 624.0, |ui, app| {
        if modal_header(ui, tr("Settings"), Some(Icon::Settings)) {
            app.close_modal();
            return;
        }
        let body_h = ui.available_height();
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(
                vec2(228.0, body_h),
                Layout::top_down(Align::Min),
                |ui| settings_nav(app, ui),
            );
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
        (SettingsTab::Appearance, tr("Appearance"), Icon::Palette, false),
        (SettingsTab::Language, tr("Language"), Icon::Globe, true),
        (SettingsTab::Privacy, tr("Privacy"), Icon::Shield, false),
        (SettingsTab::Java, tr("Java installations"), Icon::Cup, false),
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
                Rect::from_center_size(
                    pos2(rect.left() + 17.0, rect.center().y),
                    vec2(16.0, 16.0),
                ),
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
                ui.painter().rect_filled(
                    badge,
                    Rounding::same(9.0),
                    Color32::from_rgb(20, 61, 38),
                );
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
                    RichText::new(format!(
                        "Ferrum Launcher {}",
                        env!("CARGO_PKG_VERSION")
                    ))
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
        if theme_card(ui, ThemeChoice::Dark, tr("Dark"), card_w, current == ThemeChoice::Dark) {
            app.set_theme(ThemeChoice::Dark, &ctx);
        }
        if theme_card(ui, ThemeChoice::Light, tr("Light"), card_w, current == ThemeChoice::Light) {
            app.set_theme(ThemeChoice::Light, &ctx);
        }
        if theme_card(ui, ThemeChoice::Oled, tr("OLED"), card_w, current == ThemeChoice::Oled) {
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
    painter.circle_stroke(radio, 7.0, Stroke::new(1.2, if is_selected { theme::accent() } else { theme::muted() }));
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
        let half = Rect::from_min_max(
            rect.center_top(),
            pos2(rect.right(), rect.bottom()),
        );
        painter.rect_filled(
            half,
            Rounding { nw: 0.0, ne: 7.0, sw: 0.0, se: 7.0 },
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
    let switch = Rect::from_center_size(
        pos2(rect.right() - 20.0, rect.center().y),
        vec2(38.0, 22.0),
    );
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
        ui.painter().rect_filled(
            badge,
            Rounding::same(9.0),
            Color32::from_rgb(20, 61, 38),
        );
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
        let (rect, resp) =
            ui.allocate_exact_size(vec2(ui.available_width(), 54.0), Sense::click());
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
            RichText::new(tr("No Java installations were found. Install a JDK/JRE and rescan."))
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
        let (rect, resp) =
            ui.allocate_exact_size(vec2(ui.available_width(), 58.0), Sense::click());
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
            Rect::from_center_size(
                pos2(rect.left() + 24.0, rect.center().y),
                vec2(18.0, 18.0),
            ),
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
        if accent_button(ui, tr("Save nickname"), is_valid_username(app.account_buf.trim()))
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
    ui.painter().rect_filled(rect, Rounding::same(9.0), theme::card());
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

fn instance_settings_overlay(app: &mut App, ctx: &egui::Context) {
    if app.instance_draft.is_none() {
        return;
    }
    modal_overlay(app, ctx, 800.0, 640.0, |ui, app| {
        if modal_header(ui, tr("Instance settings"), Some(Icon::Settings)) {
            app.instance_draft = None;
            return;
        }
        let footer_h = 62.0;
        let body_h = (ui.available_height() - footer_h).max(220.0);
        let mut action = InstanceSettingsAction::None;
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(
                vec2(190.0, body_h),
                Layout::top_down(Align::Min),
                |ui| instance_settings_nav(app, ui),
            );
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
    let Some(draft) = app.instance_draft.as_ref() else {
        return;
    };
    let current = draft.tab;
    let items = [
        (InstanceSettingsTab::General, tr("General"), Icon::Settings),
        (InstanceSettingsTab::JavaMemory, tr("Java & memory"), Icon::Cup),
        (InstanceSettingsTab::Launch, tr("Launch"), Icon::Sliders),
        (InstanceSettingsTab::Hooks, tr("Hooks"), Icon::Share),
        (InstanceSettingsTab::Danger, tr("Danger"), Icon::Close),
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
            paint_icon(
                ui.painter(),
                Rect::from_center_size(
                    pos2(rect.left() + 17.0, rect.center().y),
                    vec2(16.0, 16.0),
                ),
                icon,
                if selected {
                    theme::accent()
                } else if tab == InstanceSettingsTab::Danger {
                    theme::red()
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
    let icon_seed = app.instance_draft.as_ref().and_then(|draft| draft.icon_seed);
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
                    let (rect, resp) =
                        ui.allocate_exact_size(vec2(30.0, 30.0), Sense::click());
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
                RichText::new(tr("Duplicate the instance, or delete it together with its folder."))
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
                    RichText::new(tr("Delete this instance and its saves/mods? This cannot be undone."))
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
                        RichText::new(tr("Pick a version and loader. Minecraft is installed on first launch."))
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
                                        app.create.loader_version =
                                            if loader == Loader::Forge && app.create.mc == "1.20.1" {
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

fn settings_section(
    ui: &mut Ui,
    title: &str,
    app: &mut App,
    add: impl FnOnce(&mut Ui, &mut App),
) {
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
        if modal_header(ui, tr("Browse content"), Some(Icon::Search)) {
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
                paint_spinner(ui.painter(), rect, ui.input(|i| i.time) as f32, theme::accent());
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
                            RichText::new(
                                tr("No results. Try a different query or content type."),
                            )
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
        hit.title.chars().next().unwrap_or('?').to_uppercase().to_string(),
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
            "{}  •  {} downloads",
            hit.author,
            format_downloads(hit.downloads)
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
    let label = if installed { tr("Installed") } else { tr("Install") };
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
        .or_else(|| {
            app.installs
                .iter()
                .find(|install| install.error.is_some())
        })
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
                                format!("{} • {:.0}s", install.phase, install.started.elapsed().as_secs_f32())
                            };
                            ui.label(
                                RichText::new(status)
                                    .font(theme::regular_font(11.0))
                                    .color(if install.error.is_some() {
                                        theme::red()
                                    } else if install.done {
                                        theme::accent()
                                    } else {
                                        theme::muted()
                                    }),
                            );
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
                        progress_bar(ui, frac, if install.done { theme::accent() } else { theme::accent() });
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
                    if notice.error { theme::red() } else { theme::border() },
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
        .fonts(|f| {
            f.layout_no_wrap(
                label.to_owned(),
                theme::semi_font(12.5),
                theme::on_accent(),
            )
        })
        .size()
        .x
        + 34.0;
    let (rect, _) = ui.allocate_exact_size(vec2(width.max(80.0), 34.0), Sense::hover());
    let resp = ui.interact(
        rect,
        Id::new(("accent_btn", label, rect.min.x as i32, rect.min.y as i32)),
        if enabled { Sense::click() } else { Sense::hover() },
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
    let resp = ui.interact(rect, id, if enabled { Sense::click() } else { Sense::hover() });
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
    ui.painter().rect_filled(rect, Rounding::same(9.0), actual_fill);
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
    let resp = ui.interact(
        rect,
        Id::new(("switch", salt.0, salt.1)),
        Sense::click(),
    );
    let bg = if on {
        theme::accent()
    } else {
        Color32::from_rgb(58, 58, 66)
    };
    ui.painter().rect_filled(rect, Rounding::same(rect.height() / 2.0), bg);
    let cx = if on {
        rect.right() - rect.height() / 2.0
    } else {
        rect.left() + rect.height() / 2.0
    };
    ui.painter()
        .circle_filled(pos2(cx, rect.center().y), rect.height() / 2.0 - 2.0, Color32::WHITE);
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
        ui.painter()
            .rect_filled(filled, Rounding::same(3.0), color);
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
    Settings,
    Plus,
    Search,
    Back,
    Forward,
    Close,
    ChevronDown,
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
}

fn paint_icon(
    painter: &egui::Painter,
    rect: Rect,
    icon: Icon,
    color: Color32,
    thickness: f32,
) {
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
                [c + vec2(-r * 0.72, -r * 0.05), c + vec2(-r * 0.72, r * 0.86)],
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
            let dir = vec2(0.55, -0.75);
            painter.line_segment([c - dir * r * 0.55, c + dir * r * 0.55], stroke);
            painter.circle_filled(c, r * 0.12, color);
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
        Icon::Settings => {
            painter.circle_stroke(c, r * 0.38, stroke);
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::TAU / 8.0;
                let dir = vec2(a.cos(), a.sin());
                painter.line_segment([c + dir * r * 0.52, c + dir * r * 0.78], stroke);
            }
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
            let rect = Rect::from_center_size(c, vec2(r * 1.7, r * 1.2));
            painter.rect_stroke(rect, Rounding::same(2.0), stroke);
            painter.line_segment(
                [
                    rect.left_top() + vec2(0.0, r * 0.15),
                    rect.left_top() + vec2(r * 0.7, r * 0.15),
                ],
                stroke,
            );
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
            painter.line_segment([c + vec2(-r * 0.75, r * 0.4), c + vec2(-r * 0.75, r * 0.75)], stroke);
            painter.line_segment([c + vec2(r * 0.75, r * 0.4), c + vec2(r * 0.75, r * 0.75)], stroke);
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
            painter.line_segment([c + vec2(-r * 0.75, r * 0.4), c + vec2(-r * 0.75, r * 0.75)], stroke);
            painter.line_segment([c + vec2(r * 0.75, r * 0.4), c + vec2(r * 0.75, r * 0.75)], stroke);
            painter.line_segment([c + vec2(-r * 0.75, r * 0.75), c + vec2(r * 0.75, r * 0.75)], stroke);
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
            let cup = Rect::from_min_max(
                c + vec2(-r * 0.55, -r * 0.55),
                c + vec2(r * 0.35, r * 0.75),
            );
            painter.rect_stroke(cup, Rounding::same(3.0), stroke);
            painter.circle_stroke(c + vec2(r * 0.5, r * 0.05), r * 0.3, stroke);
            painter.line_segment([c + vec2(-r * 0.7, r * 0.85), c + vec2(r * 0.5, r * 0.85)], stroke);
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
            painter.line_segment([c + vec2(0.0, -r * 0.9), c + vec2(0.0, r * 0.9)], stroke);
            painter.circle_stroke(c, r * 0.45, stroke);
        }
        Icon::Palette => {
            painter.circle_stroke(c, r * 0.9, stroke);
            painter.circle_filled(c + vec2(-r * 0.35, -r * 0.2), r * 0.13, color);
            painter.circle_filled(c + vec2(r * 0.15, -r * 0.45), r * 0.13, color);
            painter.circle_filled(c + vec2(r * 0.45, r * 0.05), r * 0.13, color);
            painter.circle_filled(c + vec2(0.0, r * 0.35), r * 0.13, color);
        }
        Icon::Download => {
            painter.line_segment([c + vec2(-r * 0.75, r * 0.4), c + vec2(-r * 0.75, r * 0.75)], stroke);
            painter.line_segment([c + vec2(r * 0.75, r * 0.4), c + vec2(r * 0.75, r * 0.75)], stroke);
            painter.line_segment([c + vec2(-r * 0.75, r * 0.75), c + vec2(r * 0.75, r * 0.75)], stroke);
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
        theme::bold_font(19.0),
        theme::text(),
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
    painter.rect_stroke(
        rect,
        Rounding::same(8.0),
        Stroke::new(1.0, theme::border()),
    );
}

fn paint_thumb(painter: &egui::Painter, rect: Rect, seed: u64) {
    const PALETTES: [(Color32, Color32); 8] = [
        (Color32::from_rgb(44, 128, 82), Color32::from_rgb(24, 74, 50)),
        (Color32::from_rgb(63, 112, 176), Color32::from_rgb(30, 56, 104)),
        (Color32::from_rgb(132, 89, 186), Color32::from_rgb(70, 43, 112)),
        (Color32::from_rgb(198, 118, 55), Color32::from_rgb(112, 60, 26)),
        (Color32::from_rgb(174, 72, 79), Color32::from_rgb(98, 36, 45)),
        (Color32::from_rgb(48, 139, 142), Color32::from_rgb(22, 78, 84)),
        (Color32::from_rgb(96, 105, 124), Color32::from_rgb(48, 54, 68)),
        (Color32::from_rgb(176, 148, 58), Color32::from_rgb(99, 78, 24)),
    ];
    let index = (seed % PALETTES.len() as u64) as usize;
    let (top, bottom) = PALETTES[index];
    painter.rect_filled(rect, Rounding::same(9.0), bottom);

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
            painter.circle_stroke(
                art.center(),
                art.width() * 0.36,
                Stroke::new(3.0, fg),
            );
            painter.circle_filled(
                art.center(),
                art.width() * 0.2,
                Color32::from_rgb(76, 216, 146),
            );
        }
    }
    painter.rect_stroke(
        rect,
        Rounding::same(9.0),
        Stroke::new(1.0, theme::border()),
    );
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
    if let Some(path) = inst.icon_path.as_ref() {
        if let Some(texture) = app.texture_for(ui.ctx(), path) {
            painter.rect_filled(rect, Rounding::same(8.0), theme::card());
            painter.image(
                texture,
                rect.shrink(2.0),
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                Color32::WHITE,
            );
            painter.rect_stroke(
                rect,
                Rounding::same(8.0),
                Stroke::new(1.0, theme::border()),
            );
            return;
        }
    }
    paint_thumb(painter, rect, instance_seed(inst));
}

fn seed(text: &str) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in text.bytes() {
        hash ^= byte as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}
