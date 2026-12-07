// Emulador de terminal mínimo (VT/ANSI) do JRCNEXUS Desktop.
// Interpreta os bytes do servidor numa grade de tela, pra suportar apps de tela cheia
// (claude, htop, nano, menus com setas) COM cores. Usa o parser `vte` (Rust puro).

use vte::{Params, Perform};

pub type Rgb = (u8, u8, u8);

#[derive(Clone, Copy)]
pub struct Cell {
    pub ch: char,
    pub fg: Option<Rgb>,
    pub bg: Option<Rgb>,
    pub bold: bool,
}

impl Cell {
    const BLANK: Cell = Cell { ch: ' ', fg: None, bg: None, bold: false };
    fn is_blank(&self) -> bool {
        self.ch == ' ' && self.fg.is_none() && self.bg.is_none()
    }
}

/// Um trecho contíguo de uma linha com a mesma cor/estilo, pronto pra desenhar.
pub struct Run {
    pub text: String,
    pub fg: Option<Rgb>,
    pub bg: Option<Rgb>,
    pub bold: bool,
}

/// Máximo de linhas guardadas no histórico de rolagem (scrollback).
const SCROLLBACK_MAX: usize = 5000;

pub struct Screen {
    pub cols: usize,
    pub rows: usize,
    pub cells: Vec<Vec<Cell>>,
    pub cx: usize,
    pub cy: usize,
    // Linhas que já saíram pelo topo da tela, guardadas para rolar pra cima.
    scrollback: Vec<Vec<Cell>>,
    // Atributos SGR correntes (None = cor padrão do tema).
    cur_fg: Option<Rgb>,
    cur_bg: Option<Rgb>,
    cur_bold: bool,
    // Respostas que o terminal deve mandar de volta ao servidor (consultas de cursor/atributos).
    pub replies: Vec<u8>,
}

impl Screen {
    fn new(cols: usize, rows: usize) -> Self {
        Self {
            cols,
            rows,
            cells: vec![vec![Cell::BLANK; cols]; rows],
            cx: 0,
            cy: 0,
            scrollback: Vec::new(),
            cur_fg: None,
            cur_bg: None,
            cur_bold: false,
            replies: Vec::new(),
        }
    }

    fn newline(&mut self) {
        self.cy += 1;
        if self.cy >= self.rows {
            // A linha do topo some da tela: guarda no histórico (com limite).
            let gone = self.cells.remove(0);
            self.scrollback.push(gone);
            if self.scrollback.len() > SCROLLBACK_MAX {
                let extra = self.scrollback.len() - SCROLLBACK_MAX;
                self.scrollback.drain(..extra);
            }
            self.cells.push(vec![Cell::BLANK; self.cols]);
            self.cy = self.rows - 1;
        }
    }

    /// Interpreta o SGR (cores/atributos). `flat` junta todos os parâmetros e
    /// subparâmetros numa sequência (cobre tanto 38;5;n quanto 38:5:n).
    fn sgr(&mut self, params: &Params) {
        let flat: Vec<u16> = params.iter().flat_map(|p| p.iter().copied()).collect();
        if flat.is_empty() {
            self.cur_fg = None;
            self.cur_bg = None;
            self.cur_bold = false;
            return;
        }
        let mut i = 0;
        while i < flat.len() {
            let code = flat[i];
            match code {
                0 => {
                    self.cur_fg = None;
                    self.cur_bg = None;
                    self.cur_bold = false;
                }
                1 => self.cur_bold = true,
                22 => self.cur_bold = false,
                30..=37 => self.cur_fg = Some(ansi16((code - 30) as u8)),
                90..=97 => self.cur_fg = Some(ansi16((code - 90 + 8) as u8)),
                39 => self.cur_fg = None,
                40..=47 => self.cur_bg = Some(ansi16((code - 40) as u8)),
                100..=107 => self.cur_bg = Some(ansi16((code - 100 + 8) as u8)),
                49 => self.cur_bg = None,
                38 | 48 => {
                    // Cor estendida: 5;<idx> (256) ou 2;<r>;<g>;<b> (truecolor).
                    let target_fg = code == 38;
                    let color = match flat.get(i + 1).copied() {
                        Some(5) => {
                            let idx = flat.get(i + 2).copied().unwrap_or(0) as u8;
                            i += 2;
                            Some(xterm256(idx))
                        }
                        Some(2) => {
                            let r = flat.get(i + 2).copied().unwrap_or(0) as u8;
                            let g = flat.get(i + 3).copied().unwrap_or(0) as u8;
                            let b = flat.get(i + 4).copied().unwrap_or(0) as u8;
                            i += 4;
                            Some((r, g, b))
                        }
                        _ => None,
                    };
                    if target_fg {
                        self.cur_fg = color;
                    } else {
                        self.cur_bg = color;
                    }
                }
                _ => {} // negrito/itálico/sublinhado etc.: ignorados (cor é o essencial).
            }
            i += 1;
        }
    }
}

impl Perform for Screen {
    fn print(&mut self, c: char) {
        if self.cx >= self.cols {
            self.cx = 0;
            self.newline();
        }
        self.cells[self.cy][self.cx] =
            Cell { ch: c, fg: self.cur_fg, bg: self.cur_bg, bold: self.cur_bold };
        self.cx += 1;
    }

    fn execute(&mut self, byte: u8) {
        match byte {
            b'\n' => self.newline(),
            b'\r' => self.cx = 0,
            0x08 => {
                if self.cx > 0 {
                    self.cx -= 1;
                }
            }
            b'\t' => {
                self.cx = ((self.cx / 8) + 1) * 8;
                if self.cx >= self.cols {
                    self.cx = self.cols - 1;
                }
            }
            _ => {}
        }
    }

    fn csi_dispatch(&mut self, params: &Params, _intermediates: &[u8], _ignore: bool, action: char) {
        let first = params.iter().next().and_then(|p| p.first().copied()).unwrap_or(0) as usize;
        match action {
            'H' | 'f' => {
                let mut it = params.iter();
                let row = it.next().and_then(|p| p.first().copied()).unwrap_or(1).max(1) as usize;
                let col = it.next().and_then(|p| p.first().copied()).unwrap_or(1).max(1) as usize;
                self.cy = (row - 1).min(self.rows - 1);
                self.cx = (col - 1).min(self.cols - 1);
            }
            'A' => self.cy = self.cy.saturating_sub(first.max(1)),
            'B' => self.cy = (self.cy + first.max(1)).min(self.rows - 1),
            'C' => self.cx = (self.cx + first.max(1)).min(self.cols - 1),
            'D' => self.cx = self.cx.saturating_sub(first.max(1)),
            'G' => self.cx = first.saturating_sub(1).min(self.cols - 1),
            'd' => self.cy = first.saturating_sub(1).min(self.rows - 1),
            'J' => match first {
                0 => {
                    for x in self.cx..self.cols {
                        self.cells[self.cy][x] = Cell::BLANK;
                    }
                    for y in (self.cy + 1)..self.rows {
                        for c in self.cells[y].iter_mut() {
                            *c = Cell::BLANK;
                        }
                    }
                }
                1 => {
                    for y in 0..self.cy {
                        for c in self.cells[y].iter_mut() {
                            *c = Cell::BLANK;
                        }
                    }
                    for x in 0..=self.cx.min(self.cols - 1) {
                        self.cells[self.cy][x] = Cell::BLANK;
                    }
                }
                _ => {
                    for row in self.cells.iter_mut() {
                        for c in row.iter_mut() {
                            *c = Cell::BLANK;
                        }
                    }
                    self.cx = 0;
                    self.cy = 0;
                }
            },
            'K' => match first {
                1 => {
                    for x in 0..=self.cx.min(self.cols - 1) {
                        self.cells[self.cy][x] = Cell::BLANK;
                    }
                }
                2 => {
                    for c in self.cells[self.cy].iter_mut() {
                        *c = Cell::BLANK;
                    }
                }
                _ => {
                    for x in self.cx..self.cols {
                        self.cells[self.cy][x] = Cell::BLANK;
                    }
                }
            },
            'm' => self.sgr(params),
            // Consultas que o programa espera resposta (senão ele trava):
            'n' => match first {
                6 => {
                    // Device Status Report: posição do cursor.
                    let r = format!("\x1b[{};{}R", self.cy + 1, self.cx + 1);
                    self.replies.extend_from_slice(r.as_bytes());
                }
                5 => self.replies.extend_from_slice(b"\x1b[0n"),
                _ => {}
            },
            'c' => {
                // Device Attributes: finge ser um VT102.
                self.replies.extend_from_slice(b"\x1b[?6c");
            }
            _ => {}
        }
    }
}

/// 16 cores ANSI (0-7 normais, 8-15 brilhantes) — paleta estilo VS Code, boa no escuro.
fn ansi16(i: u8) -> Rgb {
    match i {
        0 => (30, 30, 30),
        1 => (205, 49, 49),
        2 => (13, 188, 121),
        3 => (229, 229, 16),
        4 => (36, 114, 200),
        5 => (188, 63, 188),
        6 => (17, 168, 205),
        7 => (229, 229, 229),
        8 => (102, 102, 102),
        9 => (241, 76, 76),
        10 => (35, 209, 139),
        11 => (245, 245, 67),
        12 => (59, 142, 234),
        13 => (214, 112, 214),
        14 => (41, 184, 219),
        _ => (255, 255, 255),
    }
}

/// Paleta xterm de 256 cores: 0-15 ANSI, 16-231 cubo 6x6x6, 232-255 cinzas.
fn xterm256(i: u8) -> Rgb {
    if i < 16 {
        ansi16(i)
    } else if i < 232 {
        let n = i - 16;
        let r = n / 36;
        let g = (n % 36) / 6;
        let b = n % 6;
        let lvl = |v: u8| if v == 0 { 0 } else { 55 + v * 40 };
        (lvl(r), lvl(g), lvl(b))
    } else {
        let v = 8 + (i - 232) * 10;
        (v, v, v)
    }
}

pub struct Term {
    parser: vte::Parser,
    screen: Screen,
}

impl Term {
    pub fn new(cols: usize, rows: usize) -> Self {
        Self {
            parser: vte::Parser::new(),
            screen: Screen::new(cols, rows),
        }
    }

    pub fn feed(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.parser.advance(&mut self.screen, b);
        }
    }

    pub fn feed_str(&mut self, s: &str) {
        self.feed(s.as_bytes());
    }

    pub fn size(&self) -> (usize, usize) {
        (self.screen.cols, self.screen.rows)
    }

    /// Respostas pendentes para o servidor (consultas de cursor/atributos). Esvazia a fila.
    pub fn take_replies(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.screen.replies)
    }

    /// Redimensiona a grade, preservando o conteúdo que couber.
    pub fn resize(&mut self, cols: usize, rows: usize) {
        let cols = cols.max(20);
        let rows = rows.max(4);
        if cols == self.screen.cols && rows == self.screen.rows {
            return;
        }
        let mut cells = vec![vec![Cell::BLANK; cols]; rows];
        for y in 0..rows.min(self.screen.rows) {
            for x in 0..cols.min(self.screen.cols) {
                cells[y][x] = self.screen.cells[y][x];
            }
        }
        self.screen.cells = cells;
        self.screen.cols = cols;
        self.screen.rows = rows;
        self.screen.cx = self.screen.cx.min(cols - 1);
        self.screen.cy = self.screen.cy.min(rows - 1);
    }

    /// Conteúdo (histórico + tela) em trechos coloridos: um Vec de linhas, cada
    /// linha um Vec de Run. Inclui o scrollback para a rolagem pra cima.
    pub fn runs(&self) -> Vec<Vec<Run>> {
        let mut out: Vec<Vec<Run>> =
            Vec::with_capacity(self.screen.scrollback.len() + self.screen.rows);
        for row in self.screen.scrollback.iter().chain(self.screen.cells.iter()) {
            // Recorta espaços em branco (cor padrão) no fim da linha.
            let mut last = 0;
            for (i, c) in row.iter().enumerate() {
                if !c.is_blank() {
                    last = i + 1;
                }
            }
            let mut runs: Vec<Run> = Vec::new();
            for c in &row[..last] {
                if let Some(r) = runs.last_mut() {
                    if r.fg == c.fg && r.bg == c.bg && r.bold == c.bold {
                        r.text.push(c.ch);
                        continue;
                    }
                }
                runs.push(Run { text: c.ch.to_string(), fg: c.fg, bg: c.bg, bold: c.bold });
            }
            out.push(runs);
        }
        // Remove linhas totalmente vazias no fim.
        while out.len() > 1 && out.last().map(|l| l.is_empty()).unwrap_or(false) {
            out.pop();
        }
        out
    }

    /// Conteúdo (histórico + tela) como texto puro, para copiar/exportar.
    pub fn text(&self) -> String {
        let mut lines: Vec<String> = self
            .screen
            .scrollback
            .iter()
            .chain(self.screen.cells.iter())
            .map(|row| row.iter().map(|c| c.ch).collect::<String>().trim_end().to_string())
            .collect();
        while lines.len() > 1 && lines.last().map(|l| l.is_empty()).unwrap_or(false) {
            lines.pop();
        }
        lines.join("\n")
    }
}
