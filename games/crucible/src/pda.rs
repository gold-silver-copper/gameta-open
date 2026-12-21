//! Diegetic live `engine/tui` (`ratatui`) Handheld Field Tablet (`Tab`) and
//! Command Bunker Signal Console CRT rendered onto the in-world bunker monitor.

use crate::bridge::RadioNet;
use gpu::Gpu;
use tui::{
    Terminal, Theme,
    ratatui::{
        Frame,
        layout::{Constraint, Layout},
        style::{Color, Modifier, Style},
        widgets::{Block, Borders, Gauge, List, ListItem, Paragraph, Row, Table},
    },
};
use vehicles::Telemetry;

#[derive(Clone)]
pub struct PdaSnapshot {
    pub in_vehicle: bool,
    pub speed_kmh: f32,
    pub rpm: f32,
    pub rpm_limit: f32,
    pub gear: usize,
    pub chassis_integrity_pct: u32,
    pub gate_breached: bool,
    pub bunker_reached: bool,
    pub blood_pct: f32,
    pub bleeding: bool,
    pub opfor_alive: usize,
    pub opfor_total: usize,
    pub weapon_label: String,
    pub radio_on: bool,
    pub grid: String,
    pub radio_net: RadioNet,
    pub log_lines: Vec<String>,
}

impl PdaSnapshot {
    #[allow(clippy::too_many_arguments)]
    pub fn from_telemetry(
        tel: &Telemetry,
        in_vehicle: bool,
        broken_beams: usize,
        gate_breached: bool,
        bunker_reached: bool,
        blood_pct: f32,
        bleeding: bool,
        opfor_alive: usize,
        opfor_total: usize,
        weapon_label: String,
        radio_on: bool,
        grid: String,
        radio_net: RadioNet,
        log_lines: Vec<String>,
    ) -> Self {
        let integrity = 100u32.saturating_sub((broken_beams as u32).saturating_mul(6));
        Self {
            in_vehicle,
            speed_kmh: (tel.speed.abs() * 3.6) as f32,
            rpm: tel.rpm as f32,
            rpm_limit: tel.limit.max(1000.0) as f32,
            gear: tel.gear,
            chassis_integrity_pct: integrity.max(25),
            gate_breached,
            bunker_reached,
            blood_pct,
            bleeding,
            opfor_alive,
            opfor_total,
            weapon_label,
            radio_on,
            grid,
            radio_net,
            log_lines,
        }
    }

    pub fn objective_short(&self) -> String {
        if !self.gate_breached {
            "BREACH SOUTH CHECKPOINT".to_owned()
        } else if !self.bunker_reached {
            if self.opfor_alive > 0 {
                format!("CLEAR COURTYARD ({} HOSTILES)", self.opfor_alive)
            } else {
                "ACCESS BUNKER TERMINAL".to_owned()
            }
        } else {
            "BUNKER TERMINAL LINKED".to_owned()
        }
    }
}

pub fn tactical_theme() -> Theme {
    Theme {
        foreground: gpu::rgb(0xc8d4bc),
        background: gpu::rgb(0x0b100e).with_alpha(0.95),
        ..Theme::default()
    }
}

pub fn crt_theme() -> Theme {
    Theme {
        foreground: gpu::rgb(0x9be2a6),
        background: gpu::rgb(0x060d09),
        ..Theme::default()
    }
}

pub fn make_terminal(gpu: &Gpu, format: gpu::wgpu::TextureFormat, crt: bool) -> Terminal {
    tui::terminal(
        gpu,
        format,
        if crt { crt_theme() } else { tactical_theme() },
    )
}

/// Compact, cohesive handheld tactical tablet (`Tab`).
pub fn draw_pda(f: &mut Frame<'_>, snap: &PdaSnapshot) {
    let area = f.area();
    let border_style = Style::default().fg(Color::DarkGray);
    let accent = Style::default().fg(Color::Yellow);
    let ok = Style::default().fg(Color::Green);

    let outer = Block::default()
        .title(" KESTREL FIELD LINK // SECTOR 04-N ")
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Gray));
    let inner = outer.inner(area);
    f.render_widget(outer, area);

    let rows = Layout::vertical([
        Constraint::Length(3),
        Constraint::Min(8),
        Constraint::Length(5),
    ])
    .split(inner);
    let Some(&top_r) = rows.first() else { return };
    let Some(&mid_r) = rows.get(1) else { return };
    let Some(&bot_r) = rows.get(2) else { return };

    let hq_link = match snap.radio_net.latency_ms(0, 4) {
        Some(ms) => format!("LINK OK ({ms:.1}ms)"),
        None => "RELAY SEVERED".to_owned(),
    };
    let header = Paragraph::new(format!(
        "GRID {}   |   STATE: {}   |   OVERWATCH: {}",
        snap.grid,
        if snap.in_vehicle { "MOUNTED" } else { "ON FOOT" },
        hq_link
    ))
    .style(accent)
    .block(Block::default().borders(Borders::BOTTOM).border_style(border_style));
    f.render_widget(header, top_r);

    let cols = Layout::horizontal([Constraint::Percentage(52), Constraint::Percentage(48)]).split(mid_r);
    let Some(&left_c) = cols.first() else { return };
    let Some(&right_c) = cols.get(1) else { return };

    let left_rows = Layout::vertical([Constraint::Length(6), Constraint::Min(4)]).split(left_c);
    if let Some(&r0) = left_rows.first() {
        let m1 = if snap.gate_breached { "[x]" } else { "[ ]" };
        let m2 = if snap.opfor_alive == 0 { "[x]" } else { "[ ]" };
        let m3 = if snap.bunker_reached { "[x]" } else { "[ ]" };
        let obj = Paragraph::new(format!(
            "{m1} Breach south checkpoint gate\n{m2} Neutralize garrison ({}/{} active)\n{m3} Reach Command Bunker console",
            snap.opfor_alive, snap.opfor_total
        ))
        .block(
            Block::default()
                .title(" OBJECTIVES ")
                .borders(Borders::ALL)
                .border_style(border_style),
        );
        f.render_widget(obj, r0);
    }
    if let Some(&r1) = left_rows.get(1) {
        let ratio = (snap.rpm / snap.rpm_limit).clamp(0.0, 1.0) as f64;
        let gauge = Gauge::default()
            .block(
                Block::default()
                    .title(format!(
                        " RECON-01 ({}% HULL) ",
                        snap.chassis_integrity_pct
                    ))
                    .borders(Borders::ALL)
                    .border_style(border_style),
            )
            .gauge_style(ok)
            .ratio(ratio)
            .label(format!(
                "{:.0} KM/H  G{}  {:.0} RPM",
                snap.speed_kmh, snap.gear, snap.rpm
            ));
        f.render_widget(gauge, r1);
    }

    let right_rows = Layout::vertical([Constraint::Length(5), Constraint::Min(4)]).split(right_c);
    if let Some(&r0) = right_rows.first() {
        let status = if snap.bleeding { "BLEEDING" } else { "NOMINAL" };
        let kit = Paragraph::new(format!(
            "KIT    : {}\nVITALS : {:3.0}% ({})\nCOMMS  : {}",
            snap.weapon_label,
            snap.blood_pct,
            status,
            if snap.radio_on { "CH-04 ACTIVE" } else { "MUTED" }
        ))
        .block(
            Block::default()
                .title(" OPERATOR ")
                .borders(Borders::ALL)
                .border_style(border_style),
        );
        f.render_widget(kit, r0);
    }
    if let Some(&r1) = right_rows.get(1) {
        let table_rows: Vec<Row<'_>> = snap
            .radio_net
            .nodes
            .iter()
            .enumerate()
            .map(|(i, n)| {
                let lat = snap
                    .radio_net
                    .latency_ms(0, i)
                    .map_or_else(|| "---".to_owned(), |ms| format!("{ms:.1}ms"));
                let st = if n.online { "UP" } else { "DOWN" };
                Row::new([n.name.to_owned(), st.to_owned(), lat])
            })
            .collect();
        let table = Table::new(
            table_rows,
            [
                Constraint::Percentage(52),
                Constraint::Percentage(22),
                Constraint::Percentage(26),
            ],
        )
        .header(
            Row::new(["RELAY", "LINK", "RTT"]).style(
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD),
            ),
        )
        .block(
            Block::default()
                .title(" SIGNAL NET [E TOGGLE] ")
                .borders(Borders::ALL)
                .border_style(border_style),
        );
        f.render_widget(table, r1);
    }

    let items: Vec<ListItem<'_>> = snap
        .log_lines
        .iter()
        .rev()
        .take(3)
        .map(|s| ListItem::new(s.as_str()))
        .collect();
    let list = List::new(items).block(
        Block::default()
            .title(" FIELD LOG ")
            .borders(Borders::ALL)
            .border_style(border_style),
    );
    f.render_widget(list, bot_r);
}

/// Tailored in-world Command Bunker CRT console display (`512x384` offscreen texture).
pub fn draw_bunker_crt(f: &mut Frame<'_>, snap: &PdaSnapshot) {
    let area = f.area();
    let border = Style::default().fg(Color::Green);
    let outer = Block::default()
        .title(" OUTPOST KESTREL // COMMAND SIGNAL CONSOLE ")
        .borders(Borders::ALL)
        .border_style(border);
    let inner = outer.inner(area);
    f.render_widget(outer, area);

    let rows = Layout::vertical([
        Constraint::Length(4),
        Constraint::Min(7),
        Constraint::Length(5),
    ])
    .split(inner);
    let Some(&r0) = rows.first() else { return };
    let Some(&r1) = rows.get(1) else { return };
    let Some(&r2) = rows.get(2) else { return };

    let perim = if snap.gate_breached {
        "ALERT: SOUTH BARRICADE BREACHED"
    } else {
        "PERIMETER: SEALED"
    };
    let hq = match snap.radio_net.latency_ms(3, 4) {
        Some(ms) => format!("UPLINK ACTIVE ({ms:.1} ms)"),
        None => "UPLINK OFFLINE".to_owned(),
    };
    let top = Paragraph::new(format!(
        "SECTOR 04-N  |  {perim}\nGARRISON: {}/{} ACTIVE   |   {hq}",
        snap.opfor_alive, snap.opfor_total
    ))
    .style(Style::default().fg(Color::LightGreen))
    .block(Block::default().borders(Borders::BOTTOM).border_style(border));
    f.render_widget(top, r0);

    let table_rows: Vec<Row<'_>> = snap
        .radio_net
        .nodes
        .iter()
        .enumerate()
        .map(|(i, n)| {
            let lat = snap
                .radio_net
                .latency_ms(3, i)
                .map_or_else(|| "NO ROUTE".to_owned(), |ms| format!("{ms:.1} ms"));
            let st = if n.online { "ONLINE" } else { "OFFLINE" };
            Row::new([n.name.to_owned(), st.to_owned(), lat])
        })
        .collect();
    let table = Table::new(
        table_rows,
        [
            Constraint::Percentage(46),
            Constraint::Percentage(24),
            Constraint::Percentage(30),
        ],
    )
    .header(
        Row::new(["STATION", "STATE", "BUNKER RTT"]).style(
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        ),
    )
    .block(
        Block::default()
            .title(" RELAY TOPOLOGY ")
            .borders(Borders::ALL)
            .border_style(border),
    );
    f.render_widget(table, r1);

    let items: Vec<ListItem<'_>> = snap
        .log_lines
        .iter()
        .rev()
        .take(3)
        .map(|s| ListItem::new(s.as_str()))
        .collect();
    let list = List::new(items).block(
        Block::default()
            .title(" INTERCEPT LOG ")
            .borders(Borders::ALL)
            .border_style(border),
    );
    f.render_widget(list, r2);
}
