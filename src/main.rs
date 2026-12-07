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
            .with_min_inner_size([960.0, 600.0])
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

    // Chevron ">"
    let p_top = (82.0, 72.0);
    let p_mid = (142.0, 120.0);
    let p_bot = (82.0, 168.0);
    let chev_th = 16.0;
    // Underscore "_"
    let u_a = (92.0, 186.0);
    let u_b = (190.0, 186.0);
    let und_th = 15.0;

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
            let d_ch = dist_seg(fx, fy, p_top, p_mid).min(dist_seg(fx, fy, p_mid, p_bot));
            let d_un = dist_seg(fx, fy, u_a, u_b);
            let a_ch = (chev_th / 2.0 + 0.5 - d_ch).clamp(0.0, 1.0);
            let a_un = (und_th / 2.0 + 0.5 - d_un).clamp(0.0, 1.0);
            let w = a_ch.max(a_un);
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
