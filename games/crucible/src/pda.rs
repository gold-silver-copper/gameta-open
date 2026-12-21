//! Diegetic live `engine/tui` (`ratatui`) Tactical PDA & 3D Bunker CRT Terminal.
//!
//! Renders real `vehicles::Telemetry` (RPM, gear, speed, broken beams),
//! `gunfight-sim` vitals/equipment/OPFOR contacts, `world::alpine::solar`
//! ephemeris, and `RadioNet` Dijkstra RF relay topology — both onto an
//! offscreen `512x384` `wgpu::TextureView` sampled on a 3D CRT monitor inside
//! the compound AND as an interactive handheld PDA overlay (`Tab`).

use crate::bridge::RadioNet;
use gpu::Gpu;
use tui::{
    Terminal, Theme,
    ratatui::{
        Frame,
        layout::{Constraint, Layout},
        style::{Color, Modifier, Style},
        widgets::{Block, Borders, Gauge, List, ListItem, Paragraph, Row, Sparkline, Table},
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
    pub broken_beams: usize,
    pub total_voxels_breached: usize,
    pub blood_pct: f32,
    pub bleeding: bool,
    pub opfor_alive: usize,
    pub rounds_in_flight: usize,
    pub weapon_label: String,
    pub radio_on: bool,
    pub sun_elev_deg: f32,
    pub sun_azim_deg: f32,
    pub grid: String,
    pub radio_net: RadioNet,
    pub rpm_history: Vec<u64>,
    pub log_lines: Vec<String>,
}

impl PdaSnapshot {
    #[allow(clippy::too_many_arguments)]
    pub fn from_telemetry(
        tel: &Telemetry,
        in_vehicle: bool,
        broken_beams: usize,
        total_voxels_breached: usize,
        blood_pct: f32,
        bleeding: bool,
        opfor_alive: usize,
        rounds_in_flight: usize,
        weapon_label: String,
        radio_on: bool,
        sun_elev_deg: f32,
        sun_azim_deg: f32,
        grid: String,
        radio_net: RadioNet,
        rpm_history: Vec<u64>,
        log_lines: Vec<String>,
    ) -> Self {
        Self {
            in_vehicle,
            speed_kmh: (tel.speed.abs() * 3.6) as f32,
            rpm: tel.rpm as f32,
            rpm_limit: tel.limit.max(1000.0) as f32,
            gear: tel.gear,
            broken_beams,
            total_voxels_breached,
            blood_pct,
            bleeding,
            opfor_alive,
            rounds_in_flight,
            weapon_label,
            radio_on,
            sun_elev_deg,
            sun_azim_deg,
            grid,
            radio_net,
            rpm_history,
            log_lines,
        }
    }
}

pub fn tactical_theme() -> Theme {
    Theme {
        foreground: gpu::rgb(0x9ff4a2),
        background: gpu::rgb(0x09110c).with_alpha(0.92),
        ..Theme::default()
    }
}

pub fn crt_theme() -> Theme {
    Theme {
        foreground: gpu::rgb(0x88ff96),
        background: gpu::rgb(0x050e08),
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

pub fn draw_pda(f: &mut Frame<'_>, snap: &PdaSnapshot) {
    let area = f.area();
    let outer = Block::default()
        .title(" CRUCIBLE // TACTICAL PDA & COMMS TERMINAL [TAB CLOSE | E RELAY] ")
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Green));
    let inner = outer.inner(area);
    f.render_widget(outer, area);

    let rows = Layout::vertical([
        Constraint::Length(3),
        Constraint::Min(9),
        Constraint::Length(6),
    ])
    .split(inner);
    let Some(&top_r) = rows.first() else { return };
    let Some(&mid_r) = rows.get(1) else { return };
    let Some(&bot_r) = rows.get(2) else { return };

    // Top status banner
    let mode_txt = if snap.in_vehicle {
        "MOUNTED (XPBD SOFT-BODY VEHICLE)"
    } else {
        "DISMOUNTED (CS:S SURF + GUNFIGHT-SIM)"
    };
    let arty_link = match snap.radio_net.latency_ms(0, 4) {
        Some(ms) => format!("ONLINE ({ms:.1} ms)"),
        None => "SEVERED (NO RELAY)".to_owned(),
    };
    let header = Paragraph::new(format!(
        "MODE: {mode_txt} | GRID: {} | SUN: EL {:.1}° AZ {:.0}° | ARTY RF: {arty_link}",
        snap.grid, snap.sun_elev_deg, snap.sun_azim_deg
    ))
    .block(Block::default().borders(Borders::BOTTOM))
    .style(
        Style::default()
            .fg(Color::Yellow)
            .add_modifier(Modifier::BOLD),
    );
    f.render_widget(header, top_r);

    // Middle split: Left = Vehicle Soft-Body & Engine Telemetry; Right = Combat + RF Relay Table
    let cols =
        Layout::horizontal([Constraint::Percentage(48), Constraint::Percentage(52)]).split(mid_r);
    let Some(&left_c) = cols.first() else { return };
    let Some(&right_c) = cols.get(1) else { return };

    let left_rows = Layout::vertical([
        Constraint::Length(3),
        Constraint::Length(5),
        Constraint::Min(3),
    ])
    .split(left_c);
    if let Some(&r0) = left_rows.first() {
        let ratio = (snap.rpm / snap.rpm_limit).clamp(0.0, 1.0) as f64;
        let gauge = Gauge::default()
            .block(
                Block::default()
                    .title(" 4-STROKE WAVEGUIDE ENGINE RPM ")
                    .borders(Borders::ALL),
            )
            .gauge_style(Style::default().fg(Color::LightGreen))
            .ratio(ratio)
            .label(format!(
                "{:.0} RPM | GEAR {} | {:.0} KM/H",
                snap.rpm, snap.gear, snap.speed_kmh
            ));
        f.render_widget(gauge, r0);
    }
    if let Some(&r1) = left_rows.get(1) {
        let veh_info = Paragraph::new(format!(
            "BEAMNG CHASSIS BEAMS SNAPPED : {}\nVOXPHYS MASONRY BREACHED     : {} voxels\nDASHBOARD RADIO [K]          : {}",
            snap.broken_beams,
            snap.total_voxels_breached,
            if snap.radio_on { "ON (FM SYNTH)" } else { "OFF" }
        ))
        .block(Block::default().title(" VEHICLE & VOXPHYS COUPLER ").borders(Borders::ALL));
        f.render_widget(veh_info, r1);
    }
    if let Some(&r2) = left_rows.get(2) {
        let spark = Sparkline::default()
            .block(
                Block::default()
                    .title(" ENGINE LOAD / RPM TRACE ")
                    .borders(Borders::ALL),
            )
            .data(&snap.rpm_history)
            .style(Style::default().fg(Color::Cyan));
        f.render_widget(spark, r2);
    }

    let right_rows = Layout::vertical([Constraint::Length(5), Constraint::Min(4)]).split(right_c);
    if let Some(&r0) = right_rows.first() {
        let bleed_tag = if snap.bleeding {
            " [BLEEDING!]"
        } else {
            " [STABLE]"
        };
        let combat_info = Paragraph::new(format!(
            "KIT    : {}\nVITALS : BLOOD {:3.0}%{}\nTHREAT : {} OPFOR ACTIVE | {} ROUNDS IN FLIGHT",
            snap.weapon_label, snap.blood_pct, bleed_tag, snap.opfor_alive, snap.rounds_in_flight
        ))
        .block(
            Block::default()
                .title(" GUNFIGHT-SIM TACTICAL STATUS ")
                .borders(Borders::ALL),
        );
        f.render_widget(combat_info, r0);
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
                let st = if n.online { "ONLINE" } else { "OFFLINE" };
                Row::new([n.name.to_owned(), st.to_owned(), lat])
            })
            .collect();
        let table = Table::new(
            table_rows,
            [
                Constraint::Percentage(46),
                Constraint::Percentage(27),
                Constraint::Percentage(27),
            ],
        )
        .header(
            Row::new(["RF NODE", "STATE", "DIJKSTRA"]).style(
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD),
            ),
        )
        .block(
            Block::default()
                .title(" DIJKSTRA RF COMMS GRAPH ")
                .borders(Borders::ALL),
        );
        f.render_widget(table, r1);
    }

    // Bottom live combat / telemetry transcript
    let items: Vec<ListItem<'_>> = snap
        .log_lines
        .iter()
        .rev()
        .take(4)
        .map(|s| ListItem::new(s.as_str()))
        .collect();
    let list = List::new(items).block(
        Block::default()
            .title(" LIVE TELEMETRY & RADIO LOG ")
            .borders(Borders::ALL),
    );
    f.render_widget(list, bot_r);
}
