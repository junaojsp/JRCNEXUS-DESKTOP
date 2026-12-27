// JRCNEXUS Desktop — ponto de entrada.
// Stack: Rust + egui/eframe 0.32 (mesma base do ManagerPro Desktop), nativo via winit/glow.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::Arc;

use eframe::egui;

mod app;
mod ftp;
mod model;
mod sftp;
mod ssh;
mod telnet;
mod term;
mod theme;
mod vault;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([720.0, 520.0])
            .with_maximized(true)
            .with_title("JRCNEXUS Desktop")
            .with_icon(Arc::new(build_icon())),
        ..Default::default()
    };

    eframe::run_native(
        "JRCNEXUS Desktop",
        options,
        Box::new(|cc| Ok(Box::new(app::JrcNexusApp::new(cc)))),
    )
}

/// Ícone do app gerado em código: quadrado arredondado indigo com o prompt ">_".
fn build_icon() -> egui::IconData {
    let size: u32 = 256;
    let s = size as f32;
    let mut rgba = vec![0u8; (size * size * 4) as usize];

    let cx = s / 2.0;
    let half = s / 2.0 - 8.0;
    let r = 48.0;

    // Marca "nexus": nó central ligado a 3 nós.
    let cyg = s / 2.0;
    let node_rad = 64.0;
    let line_th = 13.0;
    let node_r = 15.0;
    let center_r = 22.0;
    let base = -std::f32::consts::FRAC_PI_2;
    let t = std::f32::consts::TAU / 3.0;
    let nodes = [
        (cx + node_rad * base.cos(), cyg + node_rad * base.sin()),
        (cx + node_rad * (base + t).cos(), cyg + node_rad * (base + t).sin()),
        (cx + node_rad * (base + 2.0 * t).cos(), cyg + node_rad * (base + 2.0 * t).sin()),
    ];

    for y in 0..size {
        for x in 0..size {
            let fx = x as f32 + 0.5;
            let fy = y as f32 + 0.5;

            // SDF de quadrado arredondado para o fundo
            let qx = (fx - cx).abs() - (half - r);
            let qy = (fy - cx).abs() - (half - r);
            let mx = qx.max(0.0);
            let my = qy.max(0.0);
            let d = (mx * mx + my * my).sqrt() + qx.max(qy).min(0.0) - r;
            let bg_a = (0.5 - d).clamp(0.0, 1.0);
            if bg_a <= 0.0 {
                continue;
            }

            // Fundo azul Nexus com leve gradiente vertical
            let g = (fy / s) * 26.0;
            let mut rr = (0x3b as f32).clamp(0.0, 255.0);
            let mut gg = (0x82 as f32 - g).clamp(0.0, 255.0);
            let mut bb = (0xf6 as f32 - g).clamp(0.0, 255.0);

            // Glifo ">_" em branco
            let mut w = 0.0f32;
            for &(nx, ny) in &nodes {
                let dl = dist_seg(fx, fy, (cx, cyg), (nx, ny));
                let a_line = (line_th / 2.0 + 0.5 - dl).clamp(0.0, 1.0);
                let dn = ((fx - nx).powi(2) + (fy - ny).powi(2)).sqrt();
                let a_node = (node_r + 0.5 - dn).clamp(0.0, 1.0);
                w = w.max(a_line).max(a_node);
            }
            let dc = ((fx - cx).powi(2) + (fy - cyg).powi(2)).sqrt();
            w = w.max((center_r + 0.5 - dc).clamp(0.0, 1.0));
            rr = rr * (1.0 - w) + 255.0 * w;
            gg = gg * (1.0 - w) + 255.0 * w;
            bb = bb * (1.0 - w) + 255.0 * w;

            let idx = ((y * size + x) * 4) as usize;
            rgba[idx] = rr as u8;
            rgba[idx + 1] = gg as u8;
            rgba[idx + 2] = bb as u8;
            rgba[idx + 3] = (bg_a * 255.0) as u8;
        }
    }

    egui::IconData { rgba, width: size, height: size }
}

/// Distância de um ponto ao segmento a-b.
fn dist_seg(px: f32, py: f32, a: (f32, f32), b: (f32, f32)) -> f32 {
    let (ax, ay) = a;
    let (bx, by) = b;
    let dx = bx - ax;
    let dy = by - ay;
    let l2 = dx * dx + dy * dy;
    let t = if l2 <= 0.0 {
        0.0
    } else {
        (((px - ax) * dx + (py - ay) * dy) / l2).clamp(0.0, 1.0)
    };
    let qx = ax + t * dx;
    let qy = ay + t * dy;
    ((px - qx).powi(2) + (py - qy).powi(2)).sqrt()
}
