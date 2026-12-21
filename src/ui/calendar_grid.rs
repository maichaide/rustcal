use crate::app::{CalendarSubView, RustCalApp};
use crate::models::{Event, EventUrgency};
use crate::ui::parse_hex_color;
use chrono::{Datelike, Duration, Local, NaiveDate, Timelike};
use eframe::egui::{self, Color32, RichText, Stroke};
use lunar_lite::{solar_to_lunar, SolarDate};

pub fn render_calendar_workspace(app: &mut RustCalApp, ui: &mut egui::Ui) {
    let fg_color = parse_hex_color(&app.theme.fg_color);

    // 顶部日期导航与子视图切换栏
    ui.horizontal_wrapped(|ui| {
        if ui.button("◀ 上一周期").clicked() {
            app.shift_selected_date(-1);
        }
        if ui.button("今天 (T)").clicked() {
            app.selected_date = Local::now().date_naive();
            app.selected_year_month = None;
        }
        if ui.button("下一周期 ▶").clicked() {
            app.shift_selected_date(1);
        }

        ui.separator();
        ui.heading(
            RichText::new(format!(
                "{}年 {:02}月 {:02}日 ({})",
                app.selected_date.year(),
                app.selected_date.month(),
                app.selected_date.day(),
                weekday_cn(app.selected_date.weekday())
            ))
            .color(fg_color),
        );
        if let Some(lunar_text) = lunar_date_text(app.selected_date) {
            ui.label(RichText::new(lunar_text).size(12.0).color(Color32::from_rgb(180, 83, 9)));
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button("➕ 新建日程 (N)").clicked() {
                app.open_new_event_modal(app.selected_date);
            }
            ui.separator();
            if ui.selectable_label(app.sub_view == CalendarSubView::Year, "年视图").clicked() {
                app.sub_view = CalendarSubView::Year;
                app.selected_year_month = None;
            }
            if ui.selectable_label(app.sub_view == CalendarSubView::Day, "日视图").clicked() {
                app.sub_view = CalendarSubView::Day;
                app.selected_year_month = None;
            }
            if ui.selectable_label(app.sub_view == CalendarSubView::Week, "周视图").clicked() {
                app.sub_view = CalendarSubView::Week;
                app.selected_year_month = None;
            }
            if ui.selectable_label(app.sub_view == CalendarSubView::Month, "月视图").clicked() {
                app.sub_view = CalendarSubView::Month;
                app.selected_year_month = None;
                app.selected_date = Local::now().date_naive();
            }
        });
    });

    ui.separator();

    // 精确计算左右分栏宽度，防止窗口缩放时月视图溢出覆盖右侧区域
    let total_avail_w = ui.available_width();
    let total_avail_h = ui.available_height();
    let gap = 10.0;
    let left_w = ((total_avail_w - gap) * 0.56).max(280.0);
    let right_w = (total_avail_w - gap - left_w).max(240.0);

    ui.horizontal_top(|ui| {
        // 左侧日历视图容器（严格限制最大宽高 + 滚动保护，彻底解决重叠）
        ui.allocate_ui_with_layout(
            egui::vec2(left_w, total_avail_h),
            egui::Layout::top_down(egui::Align::LEFT),
            |ui| {
                ui.set_max_width(left_w);
                ui.group(|ui| {
                    ui.set_min_height((total_avail_h - 8.0).max(120.0));
                    ui.set_max_width(left_w - 12.0);
                    egui::ScrollArea::both()
                        .id_salt("left_calendar_scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| match app.sub_view {
                            CalendarSubView::Month => render_month_grid(app, ui),
                            CalendarSubView::Week => render_week_view(app, ui),
                            CalendarSubView::Day => render_day_timeline(app, ui),
                            CalendarSubView::Year => render_year_view(app, ui),
                        });
                });
            },
        );

        ui.add_space(gap);

        // 右侧面板：年视图下显示全年按月日程列表，其他视图显示当日详情与冲突检查
        ui.allocate_ui_with_layout(
            egui::vec2(right_w, total_avail_h),
            egui::Layout::top_down(egui::Align::LEFT),
            |ui| {
                ui.set_max_width(right_w);
                ui.group(|ui| {
                    ui.set_min_height((total_avail_h - 8.0).max(120.0));
                    ui.set_max_width(right_w - 12.0);
                    if app.sub_view == CalendarSubView::Year {
                        render_year_all_events_panel(app, ui);
                    } else {
                        render_selected_day_inspector(app, ui);
                    }
                });
            },
        );
    });
}

fn render_month_grid(app: &mut RustCalApp, ui: &mut egui::Ui) {
    let year = app.selected_date.year();
    let month = app.selected_date.month();
    let first_day = NaiveDate::from_ymd_opt(year, month, 1).unwrap();
    let start_offset = first_day.weekday().num_days_from_monday() as i64;
    let grid_start = first_day - Duration::days(start_offset);
    let today = Local::now().date_naive();

    let date_fg_color = parse_hex_color(&app.theme.month_date_fg_color);
    let custom_cell_bg = if app.theme.month_cell_transparent {
        Color32::TRANSPARENT
    } else {
        parse_hex_color(&app.theme.month_cell_bg_color)
    };

    // 图例说明条（紧凑换行布局）
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("色条图例：").size(11.0).color(date_fg_color));
        for urg in EventUrgency::all() {
            let c = parse_hex_color(urg.bar_hex());
            let (rect, _) = ui.allocate_exact_size(egui::vec2(14.0, 4.0), egui::Sense::hover());
            ui.painter().rect_filled(rect, 2.0_f32, c);
            let short_name = match urg {
                EventUrgency::ImportantUrgent => "重要紧急",
                EventUrgency::ImportantNotUrgent => "重要不紧急",
                EventUrgency::NormalNotUrgent => "一般不紧急",
                EventUrgency::NormalUrgent => "一般紧急",
                EventUrgency::ReminderOnly => "仅供提醒",
            };
            ui.label(RichText::new(short_name).size(10.5).color(date_fg_color));
            ui.add_space(2.0);
        }
    });
    ui.add_space(4.0);

    // 精确扣除列间距与边框开销，计算紧凑自适应单元格尺寸
    let spacing_x = 3.0;
    let spacing_y = 3.0;
    let avail_w = ui.available_width().max(245.0);
    let col_w = ((avail_w - spacing_x * 6.0) / 7.0).floor().max(32.0);
    // 高度根据可用空间自适应缩放（在 42px ~ 54px 之间紧凑显示，避免撑爆窗口）
    let avail_h = (ui.available_height() - 32.0).max(260.0);
    let cell_h = ((avail_h - spacing_y * 5.0) / 6.0).clamp(42.0, 54.0);

    let headers = ["一", "二", "三", "四", "五", "六", "日"];
    egui::Grid::new("month_grid_header")
        .num_columns(7)
        .spacing([spacing_x, 2.0])
        .min_col_width(col_w)
        .max_col_width(col_w)
        .show(ui, |ui| {
            for h in headers {
                ui.vertical_centered(|ui| {
                    ui.label(
                        RichText::new(format!("周{}", h))
                            .size(11.5)
                            .strong()
                            .color(date_fg_color),
                    );
                });
            }
            ui.end_row();
        });

    ui.separator();

    // 保存每个日期单元格的位置，稍后在单元格上方绘制跨天连续色条。
    let mut month_cell_rects: Vec<egui::Rect> = Vec::with_capacity(42);
    egui::Grid::new("month_grid_cells")
        .num_columns(7)
        .spacing([spacing_x, spacing_y])
        .min_col_width(col_w)
        .max_col_width(col_w)
        .show(ui, |ui| {
            for row in 0..6 {
                for col in 0..7 {
                    let cell_date = grid_start + Duration::days(row * 7 + col);
                    let is_current_month = cell_date.month() == month;
                    let is_selected = cell_date == app.selected_date;
                    let is_today = cell_date == today;

                    let day_events = app.visible_events_on(cell_date);
                    let has_events = !day_events.is_empty();

                    let border_stroke = if is_selected {
                        Stroke::new(1.8_f32, Color32::from_rgb(37, 99, 235))
                    } else if is_today {
                        Stroke::new(1.4_f32, Color32::from_rgb(220, 38, 38))
                    } else {
                        Stroke::new(0.6_f32, Color32::from_rgba_unmultiplied(148, 163, 184, 85))
                    };

                    let inner_pad = 3.0;
                    let frame = egui::Frame::NONE
                        .fill(custom_cell_bg)
                        .corner_radius(egui::CornerRadius::same(4))
                        .inner_margin(inner_pad)
                        .stroke(border_stroke);

                    let cell_resp = frame.show(ui, |ui| {
                        let content_w = (col_w - inner_pad * 2.0 - 2.0).max(20.0);
                        ui.set_min_width(content_w);
                        ui.set_max_width(content_w);
                        ui.set_min_height(cell_h);
                        ui.set_max_height(cell_h);

                        // 颜色使用默认或用户自定义颜色；非本月日期适当降低透明度区分
                        let num_color = if is_current_month {
                            date_fg_color
                        } else {
                            Color32::from_rgba_unmultiplied(
                                date_fg_color.r(),
                                date_fg_color.g(),
                                date_fg_color.b(),
                                105,
                            )
                        };

                        ui.vertical_centered(|ui| {
                            let mut day_text = RichText::new(format!("{}", cell_date.day()))
                                .size(13.0)
                                .color(num_color);

                            // 若当天有日程安排或为今天，日期字体显示为粗体
                            if has_events || is_today {
                                day_text = day_text.strong();
                            }
                            if is_today {
                                day_text = day_text.underline();
                            }

                            if ui
                                .add(egui::Label::new(day_text).sense(egui::Sense::click()))
                                .clicked()
                            {
                                app.selected_date = cell_date;
                            }

                            if let Some(lunar_text) = lunar_date_text(cell_date) {
                                ui.label(
                                    RichText::new(lunar_text)
                                        .size(9.5)
                                        .color(if is_current_month {
                                            Color32::from_rgb(180, 83, 9)
                                        } else {
                                            Color32::from_rgba_unmultiplied(180, 83, 9, 105)
                                        }),
                                );
                            }

                            ui.add_space(1.0);

                        });
                    });

                    month_cell_rects.push(cell_resp.response.rect);
                    if cell_resp.response.interact(egui::Sense::click()).clicked() {
                        app.selected_date = cell_date;
                    }
                }
                ui.end_row();
            }
        });

    // 每周单独分配色条泳道：跨天日程在相邻日期格之间绘制成连续横条。
    let all_events = app.events.clone();
    let max_span = all_events.iter().map(|e| (e.end_time.date() - e.start_time.date()).num_days().max(0)).max().unwrap_or(0);
    let painter = ui.painter().clone();
    for week in 0..6 {
        let week_start = grid_start + Duration::days((week * 7) as i64);
        let week_end = week_start + Duration::days(6);
        let mut segments: Vec<(NaiveDate, NaiveDate, EventUrgency, String)> = Vec::new();
        for ev in &all_events {
            if !app.is_calendar_visible(&ev.calendar_id) { continue; }
            let first = week_start - Duration::days(max_span.min(366));
            for offset in 0..=(week_end - first).num_days() {
                let occurrence = first + Duration::days(offset);
                if !ev.is_occurrence_start(occurrence) { continue; }
                let occurrence_end = occurrence + Duration::days((ev.end_time.date() - ev.start_time.date()).num_days().max(0));
                if occurrence_end < week_start || occurrence > week_end { continue; }
                segments.push((occurrence.max(week_start), occurrence_end.min(week_end), ev.urgency, ev.summary.clone()));
            }
        }
        segments.sort_by_key(|(start, end, _, _)| (*start, *end));
        let mut lane_ends: Vec<NaiveDate> = Vec::new();
        for (start, end, urgency, _summary) in segments {
            let lane = lane_ends.iter().position(|last| *last < start).unwrap_or_else(|| {
                lane_ends.push(start.pred_opt().unwrap_or(start)); lane_ends.len() - 1
            });
            lane_ends[lane] = end;
            if lane >= 4 { continue; }
            let start_col = (start - week_start).num_days() as usize;
            let end_col = (end - week_start).num_days() as usize;
            let left = month_cell_rects[week * 7 + start_col].left() + 3.0;
            let right = month_cell_rects[week * 7 + end_col].right() - 3.0;
            let y = month_cell_rects[week * 7].top() + 35.0 + lane as f32 * 4.2;
            let rect = egui::Rect::from_min_max(egui::pos2(left, y), egui::pos2(right, y + 3.2));
            painter.rect_filled(rect, 1.0, parse_hex_color(urgency.bar_hex()));
        }
    }
}

fn render_week_view(app: &mut RustCalApp, ui: &mut egui::Ui) {
    let offset = app.selected_date.weekday().num_days_from_monday() as i64;
    let monday = app.selected_date - Duration::days(offset);
    let fg_color = parse_hex_color(&app.theme.fg_color);

    ui.heading(RichText::new("本周日程概览").color(fg_color));
    ui.separator();
    for i in 0..7 {
        let d = monday + Duration::days(i);
        let is_sel = d == app.selected_date;
        ui.horizontal(|ui| {
            let title = format!("{} ({})", d.format("%m-%d"), weekday_cn(d.weekday()));
            if ui
                .selectable_label(is_sel, RichText::new(title).strong().color(fg_color))
                .clicked()
            {
                app.selected_date = d;
            }
            if let Some(lunar_text) = lunar_date_text(d) {
                ui.label(RichText::new(format!("  {}", lunar_text)).size(11.0).color(Color32::from_rgb(180, 83, 9)));
            }
        });
        let evs = app.visible_events_on(d);
        if evs.is_empty() {
            ui.label(RichText::new("  无日程").color(Color32::GRAY).size(12.0));
        } else {
            for ev in evs {
                let color = parse_hex_color(ev.urgency.bar_hex());
                let time_tag = if ev.is_all_day {
                    "[全天]".to_string()
                } else {
                    format!(
                        "{}-{}",
                        ev.start_time.format("%H:%M"),
                        ev.end_time.format("%H:%M")
                    )
                };
                ui.label(RichText::new(format!("  ■ {} {}", time_tag, ev.summary)).color(color));
            }
        }
        ui.separator();
    }
}

fn render_day_timeline(app: &mut RustCalApp, ui: &mut egui::Ui) {
    let fg_color = parse_hex_color(&app.theme.fg_color);
    ui.heading(RichText::new(format!("{} 时间轴", app.selected_date)).color(fg_color));
    if let Some(lunar_text) = lunar_date_text(app.selected_date) {
        ui.label(RichText::new(lunar_text).size(12.0).color(Color32::from_rgb(180, 83, 9)));
    }
    let evs = app.visible_events_on(app.selected_date);

    let all_day: Vec<&Event> = evs.iter().filter(|e| e.is_all_day).collect();
    if !all_day.is_empty() {
        ui.group(|ui| {
            ui.label(RichText::new("📌 全天事件").strong().color(fg_color));
            for ev in all_day {
                ui.label(
                    RichText::new(format!("■ {}", ev.summary))
                        .color(parse_hex_color(ev.urgency.bar_hex())),
                );
            }
        });
    }

    for hour in 0..24 {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!("{:02}:00", hour))
                    .monospace()
                    .color(Color32::GRAY),
            );
            ui.separator();
            for ev in &evs {
                if !ev.is_all_day && ev.start_time.hour() == hour {
                    ui.label(
                        RichText::new(format!(
                            "[{}-{}] {}",
                            ev.start_time.format("%H:%M"),
                            ev.end_time.format("%H:%M"),
                            ev.summary
                        ))
                        .color(parse_hex_color(ev.urgency.bar_hex()))
                        .strong(),
                    );
                }
            }
        });
    }
}

fn render_year_view(app: &mut RustCalApp, ui: &mut egui::Ui) {
    let year = app.selected_date.year();
    let fg_color = parse_hex_color(&app.theme.fg_color);
    ui.heading(RichText::new(format!("{} 年月份导航", year)).color(fg_color));
    ui.label(
        RichText::new("点击月份，在右侧查看该月全部日程；搜索框内容会同步过滤日程。")
            .size(12.0)
            .color(Color32::GRAY),
    );
    ui.separator();

    let spacing = 8.0;
    let col_w = ((ui.available_width() - spacing * 2.0) / 3.0).max(80.0);

    egui::Grid::new("year_grid")
        .num_columns(3)
        .spacing([spacing, spacing])
        .min_col_width(col_w)
        .max_col_width(col_w)
        .show(ui, |ui| {
            for m in 1..=12 {
                let first = NaiveDate::from_ymd_opt(year, m, 1).unwrap();
                let is_cur_m = app.selected_date.month() == m;

                // 统计该月日程总数
                let days_in_m = days_in_month(year, m);
                let mut month_ev_count = 0usize;
                for d in 1..=days_in_m {
                    if let Some(date) = NaiveDate::from_ymd_opt(year, m, d) {
                        month_ev_count += app.visible_events_on(date).len();
                    }
                }

                ui.group(|ui| {
                    ui.set_min_width(col_w - 12.0);
                    if ui
                        .selectable_label(
                            is_cur_m,
                            RichText::new(format!("📅 {} 月", m)).strong().color(fg_color),
                        )
                        .clicked()
                    {
                        app.selected_date = first;
                        app.selected_year_month = Some(m);
                    }
                    let count_text = if month_ev_count > 0 {
                        RichText::new(format!("共 {} 项日程", month_ev_count))
                            .strong()
                            .size(12.0)
                            .color(Color32::from_rgb(37, 99, 235))
                    } else {
                        RichText::new("暂无日程")
                            .size(12.0)
                            .color(Color32::GRAY)
                    };
                    ui.label(count_text);
                });
                if m % 3 == 0 {
                    ui.end_row();
                }
            }
        });
}

/// 年视图右侧专属面板：默认展示全年；点击月份后只展示该月日程。
fn render_year_all_events_panel(app: &mut RustCalApp, ui: &mut egui::Ui) {
    let year = app.selected_date.year();
    let fg_color = parse_hex_color(&app.theme.fg_color);
    let selected_month = app.selected_year_month;

    let panel_title = match selected_month {
        Some(m) => format!("📆 {} 年 {:02} 月日程明细", year, m),
        None => format!("📆 {} 年全年日程明细（按月汇总）", year),
    };
    ui.heading(RichText::new(panel_title).color(fg_color));
    ui.separator();

    let mut edit_target: Option<Event> = None;
    let mut delete_id: Option<String> = None;
    let mut jump_to_date: Option<NaiveDate> = None;

    egui::ScrollArea::vertical()
        .id_salt("year_all_events_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let mut total_year_events = 0usize;

            let months: Vec<u32> = selected_month.map(|m| vec![m]).unwrap_or_else(|| (1..=12).collect());
            for m in months {
                let days = days_in_month(year, m);
                let mut month_entries: Vec<(NaiveDate, Event)> = Vec::new();
                for d in 1..=days {
                    if let Some(date) = NaiveDate::from_ymd_opt(year, m, d) {
                        for ev in app.visible_events_on(date) {
                            month_entries.push((date, ev));
                        }
                    }
                }

                total_year_events += month_entries.len();

                ui.group(|ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!("📂 {} 年 {:02} 月", year, m))
                                .strong()
                                .size(14.5)
                                .color(fg_color),
                        );
                        ui.label(
                            RichText::new(format!("({} 项)", month_entries.len()))
                                .size(12.0)
                                .color(if month_entries.is_empty() {
                                    Color32::GRAY
                                } else {
                                    Color32::from_rgb(37, 99, 235)
                                }),
                        );
                    });

                    if month_entries.is_empty() {
                        ui.label(
                            RichText::new("  本月暂无日程安排")
                                .size(12.0)
                                .color(Color32::GRAY),
                        );
                    } else {
                        ui.add_space(2.0);
                        for (date, ev) in month_entries {
                            let urg_color = parse_hex_color(ev.urgency.bar_hex());
                            ui.horizontal_wrapped(|ui| {
                                ui.colored_label(urg_color, "■");

                                let date_btn = ui.add(
                                    egui::Label::new(
                                        RichText::new(format!(
                                            "{:02}-{:02} ({})",
                                            date.month(),
                                            date.day(),
                                            weekday_cn(date.weekday())
                                        ))
                                        .monospace()
                                        .size(12.0)
                                        .color(Color32::from_rgb(37, 99, 235)),
                                    )
                                    .sense(egui::Sense::click()),
                                );
                                if date_btn.on_hover_text("点击跳转到该日").clicked() {
                                    jump_to_date = Some(date);
                                }

                                let time_str = if ev.is_all_day {
                                    "[全天]".to_string()
                                } else {
                                    format!(
                                        "{}-{}",
                                        ev.start_time.format("%H:%M"),
                                        ev.end_time.format("%H:%M")
                                    )
                                };
                                ui.label(
                                    RichText::new(time_str)
                                        .size(12.0)
                                        .color(Color32::GRAY),
                                );

                                ui.label(
                                    RichText::new(&ev.summary)
                                        .strong()
                                        .size(13.0)
                                        .color(fg_color),
                                );

                                if ui.small_button("✏").on_hover_text("编辑日程").clicked() {
                                    edit_target = Some(ev.clone());
                                }
                                if ui.small_button("🗑").on_hover_text("删除日程").clicked() {
                                    delete_id = Some(ev.id.clone());
                                }
                            });
                        }
                    }
                });
                ui.add_space(4.0);
            }

            if total_year_events == 0 {
                ui.add_space(8.0);
                ui.label(
                    RichText::new(format!("{} 年全年暂无任何日程记录。", year))
                        .color(Color32::GRAY),
                );
            }
        });

    if let Some(d) = jump_to_date {
        app.selected_date = d;
        app.sub_view = CalendarSubView::Day;
    }
    if let Some(ev) = edit_target {
        app.open_edit_event_modal(ev);
    }
    if let Some(id) = delete_id {
        app.remove_event(&id);
    }
}

fn render_selected_day_inspector(app: &mut RustCalApp, ui: &mut egui::Ui) {
    let fg_color = parse_hex_color(&app.theme.fg_color);
    ui.horizontal(|ui| {
        ui.heading(
            RichText::new(format!("📋 {} 日程详情与冲突检查", app.selected_date)).color(fg_color),
        );
        if let Some(lunar_text) = lunar_date_text(app.selected_date) {
            ui.label(RichText::new(lunar_text).size(12.0).color(Color32::from_rgb(180, 83, 9)));
        }
    });
    ui.separator();

    let day_events = app.visible_events_on(app.selected_date);

    // 冲突检测提示
    let mut conflicts = Vec::new();
    for i in 0..day_events.len() {
        for j in (i + 1)..day_events.len() {
            if day_events[i].conflicts_with(&day_events[j], app.selected_date) {
                conflicts.push((day_events[i].summary.clone(), day_events[j].summary.clone()));
            }
        }
    }

    if !conflicts.is_empty() {
        egui::Frame::NONE
            .fill(Color32::from_rgb(185, 28, 28))
            .corner_radius(egui::CornerRadius::same(4))
            .inner_margin(6.0_f32)
            .show(ui, |ui| {
                ui.label(RichText::new("⚠ 检测到时间冲突：").strong().color(Color32::WHITE));
                for (a, b) in conflicts {
                    ui.label(
                        RichText::new(format!("  • 「{}」 与 「{}」 时间重叠", a, b))
                            .color(Color32::from_rgb(254, 226, 226)),
                    );
                }
            });
        ui.add_space(6.0);
    }

    let mut edit_target: Option<Event> = None;
    let mut delete_action: Option<(String, u8)> = None;
    let mut skip_once_ev: Option<Event> = None;

    egui::ScrollArea::vertical()
        .id_salt("day_inspector_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if day_events.is_empty() {
                ui.label(RichText::new("当日暂无预约日程，按 N 键快速添加。").color(Color32::GRAY));
            }

            for ev in &day_events {
                let urg_color = parse_hex_color(ev.urgency.bar_hex());
                ui.group(|ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.colored_label(urg_color, "■");
                        ui.label(RichText::new(&ev.summary).strong().size(15.0).color(fg_color));
                        ui.label(
                            RichText::new(format!("[{}]", ev.urgency.label()))
                                .size(11.5)
                                .color(urg_color),
                        );
                        if ev.recurrence != crate::models::Recurrence::None {
                            ui.label(
                                RichText::new(format!("[重复: {}]", ev.recurrence.label()))
                                    .size(11.0)
                                    .color(Color32::from_rgb(37, 99, 235)),
                            );
                        }
                    });

                    let time_desc = if ev.is_all_day {
                        if ev.start_time.date() == ev.end_time.date() { "全天事件".to_string() }
                        else { format!("{} 至 {}（全天）", ev.start_time.date(), ev.end_time.date()) }
                    } else if ev.start_time.date() == ev.end_time.date() {
                        format!("{} ~ {}", ev.start_time.format("%H:%M"), ev.end_time.format("%H:%M"))
                    } else {
                        format!("{} ~ {}", ev.start_time.format("%Y-%m-%d %H:%M"), ev.end_time.format("%Y-%m-%d %H:%M"))
                    };
                    ui.label(RichText::new(format!("🕒 {}", time_desc)).color(fg_color));

                    if let Some(rem) = ev.reminder_minutes {
                        ui.label(
                            RichText::new(format!("🔔 提前 {} 分钟提醒", rem))
                                .size(12.0)
                                .color(Color32::from_rgb(180, 83, 9)),
                        );
                    }

                    if !ev.description.is_empty() {
                        ui.label(RichText::new(&ev.description).size(12.5).color(fg_color));
                    }

                    ui.horizontal(|ui| {
                        if ui.small_button("✏ 编辑").clicked() {
                            edit_target = Some(ev.clone());
                        }
                        if ev.recurrence != crate::models::Recurrence::None {
                            if ui.small_button("⏭ 跳过本日(例外)").clicked() {
                                skip_once_ev = Some(ev.clone());
                            }
                        }
                        if ev.recurrence != crate::models::Recurrence::None {
                            if ui.small_button("🗑 仅删除本次").on_hover_text("只跳过当前日期的实例").clicked() {
                                delete_action = Some((ev.id.clone(), 0));
                            }
                            if ui.small_button("⏭ 删除本次及以后").on_hover_text("保留此前实例，截断后续重复").clicked() {
                                delete_action = Some((ev.id.clone(), 1));
                            }
                            if ui.small_button("✖ 删除整个系列").clicked() {
                                delete_action = Some((ev.id.clone(), 2));
                            }
                        } else if ui.small_button("🗑 删除整个日程").clicked() {
                            // 普通跨天日程始终作为一个整体删除，不能只删除其中一天。
                            delete_action = Some((ev.id.clone(), 2));
                        }
                    });
                });
            }
        });

    if let Some(ev) = edit_target {
        app.open_edit_event_modal(ev);
    }
    if let Some(mut ev) = skip_once_ev {
        ev.exception_dates.push(app.selected_date);
        app.save_event(ev);
    }
    if let Some((id, mode)) = delete_action {
        app.delete_event_occurrence(&id, app.selected_date, mode);
    }
}

/// 将公历日期转换为农历日期显示文本。超出算法支持范围时不显示农历。
fn lunar_date_text(date: NaiveDate) -> Option<String> {
    let lunar = solar_to_lunar(SolarDate {
        year: date.year(),
        month: date.month() as u8,
        day: date.day() as u8,
    })
    .ok()?;

    const MONTH_NAMES: [&str; 12] = [
        "正月", "二月", "三月", "四月", "五月", "六月", "七月", "八月", "九月", "十月", "冬月", "腊月",
    ];
    const DAY_NAMES: [&str; 31] = [
        "", "初一", "初二", "初三", "初四", "初五", "初六", "初七", "初八", "初九", "初十",
        "十一", "十二", "十三", "十四", "十五", "十六", "十七", "十八", "十九", "二十",
        "廿一", "廿二", "廿三", "廿四", "廿五", "廿六", "廿七", "廿八", "廿九", "三十",
    ];

    let month_index = usize::from(lunar.month.saturating_sub(1));
    let day_index = usize::from(lunar.day);
    let month_name = MONTH_NAMES.get(month_index)?;
    let day_name = DAY_NAMES.get(day_index)?;

    if lunar.day == 1 {
        Some(format!("{}{}", if lunar.is_leap_month { "闰" } else { "" }, month_name))
    } else {
        Some((*day_name).to_owned())
    }
}

fn days_in_month(year: i32, month: u32) -> u32 {
    let next_month = if month == 12 {
        NaiveDate::from_ymd_opt(year + 1, 1, 1).unwrap()
    } else {
        NaiveDate::from_ymd_opt(year, month + 1, 1).unwrap()
    };
    (next_month - Duration::days(1)).day()
}

fn weekday_cn(w: chrono::Weekday) -> &'static str {
    match w {
        chrono::Weekday::Mon => "周一",
        chrono::Weekday::Tue => "周二",
        chrono::Weekday::Wed => "周三",
        chrono::Weekday::Thu => "周四",
        chrono::Weekday::Fri => "周五",
        chrono::Weekday::Sat => "周六",
        chrono::Weekday::Sun => "周日",
    }
}