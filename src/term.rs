// Emulador de terminal mínimo (VT/ANSI) do JRCNEXUS Desktop.
// Interpreta os bytes do servidor numa grade de tela, pra suportar apps de tela cheia
// (claude, htop, nano, menus com setas). Usa o parser `vte` (Rust puro).

use vte::{Params, Perform};

pub struct Screen {
    pub cols: usize,
    pub rows: usize,
    pub cells: Vec<Vec<char>>,
    pub cx: usize,
    pub cy: usize,
    // Respostas que o terminal deve mandar de volta ao servidor (consultas de cursor/atributos).
    pub replies: Vec<u8>,
}

impl Screen {
    fn new(cols: usize, rows: usize) -> Self {
        Self {
            cols,
            rows,
            cells: vec![vec![' '; cols]; rows],
            cx: 0,
            cy: 0,
            replies: Vec::new(),
        }
    }

    fn newline(&mut self) {
        self.cy += 1;
        if self.cy >= self.rows {
            self.cells.remove(0);
            self.cells.push(vec![' '; self.cols]);
            self.cy = self.rows - 1;
        }
    }
}

impl Perform for Screen {
    fn print(&mut self, c: char) {
        if self.cx >= self.cols {
            self.cx = 0;
            self.newline();
        }
        self.cells[self.cy][self.cx] = c;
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
                        self.cells[self.cy][x] = ' ';
                    }
                    for y in (self.cy + 1)..self.rows {
                        for c in self.cells[y].iter_mut() {
                            *c = ' ';
                        }
                    }
                }
                1 => {
                    for y in 0..self.cy {
                        for c in self.cells[y].iter_mut() {
                            *c = ' ';
                        }
                    }
                    for x in 0..=self.cx.min(self.cols - 1) {
                        self.cells[self.cy][x] = ' ';
                    }
                }
                _ => {
                    for row in self.cells.iter_mut() {
                        for c in row.iter_mut() {
                            *c = ' ';
                        }
                    }
                    self.cx = 0;
                    self.cy = 0;
                }
            },
            'K' => match first {
                1 => {
                    for x in 0..=self.cx.min(self.cols - 1) {
                        self.cells[self.cy][x] = ' ';
                    }
                }
                2 => {
                    for c in self.cells[self.cy].iter_mut() {
                        *c = ' ';
                    }
                }
                _ => {
                    for x in self.cx..self.cols {
                        self.cells[self.cy][x] = ' ';
                    }
                }
            },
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
        let mut cells = vec![vec![' '; cols]; rows];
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

    /// Conteúdo da tela como texto (linhas), para desenhar no egui.
    pub fn render(&self) -> String {
        let mut lines: Vec<String> = self
            .screen
            .cells
            .iter()
            .map(|row| row.iter().collect::<String>().trim_end().to_string())
            .collect();
        // remove linhas vazias no fim
        while lines.len() > 1 && lines.last().map(|l| l.is_empty()).unwrap_or(false) {
            lines.pop();
        }
        lines.join("\n")
    }
}
