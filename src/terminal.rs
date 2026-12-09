//! Estado de la terminal: grilla de celdas, cursor, colores, modos...
//!
//! Todo el trabajo duro (entender las secuencias de escape ANSI/VT) lo hace
//! `alacritty_terminal`. Nosotros solo le pasamos bytes y leemos el resultado.

use std::sync::mpsc::{self, Receiver, Sender};

use alacritty_terminal::event::{Event, EventListener};
use alacritty_terminal::grid::{Dimensions, Scroll};
use alacritty_terminal::term::{Config, Term, TermMode};
use alacritty_terminal::vte::ansi::Processor;

/// Tamaño de la grilla en celdas. Implementamos el trait `Dimensions`
/// que pide alacritty_terminal para saber cuántas filas y columnas hay.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GridSize {
    pub columns: usize,
    pub lines: usize,
}

impl Dimensions for GridSize {
    fn total_lines(&self) -> usize {
        self.lines
    }

    fn screen_lines(&self) -> usize {
        self.lines
    }

    fn columns(&self) -> usize {
        self.columns
    }
}

/// Recibe los eventos que emite la terminal (cambio de título, campana,
/// respuestas que hay que mandarle a la shell...) y los encola en un canal.
#[derive(Clone)]
pub struct Listener(Sender<Event>);

impl EventListener for Listener {
    fn send_event(&self, event: Event) {
        let _ = self.0.send(event);
    }
}

pub struct Terminal {
    term: Term<Listener>,
    parser: Processor,
    events: Receiver<Event>,
}

impl Terminal {
    pub fn new(size: GridSize) -> Self {
        let (tx, rx) = mpsc::channel();
        let config = Config {
            scrolling_history: 10_000,
            ..Config::default()
        };
        Self {
            term: Term::new(config, &size, Listener(tx)),
            parser: Processor::new(),
            events: rx,
        }
    }

    /// Procesa bytes que vinieron de la shell.
    pub fn feed(&mut self, bytes: &[u8]) {
        self.parser.advance(&mut self.term, bytes);
    }

    pub fn resize(&mut self, size: GridSize) {
        self.term.resize(size);
    }

    /// Mueve la vista por el historial (positivo = hacia arriba).
    pub fn scroll(&mut self, scroll: Scroll) {
        self.term.scroll_display(scroll);
    }

    /// ¿La app de la shell pidió "modo cursor de aplicación"? (vim, less, etc.)
    pub fn app_cursor(&self) -> bool {
        self.term.mode().contains(TermMode::APP_CURSOR)
    }

    pub fn term(&self) -> &Term<Listener> {
        &self.term
    }

    /// Saca todos los eventos pendientes que generó la terminal.
    pub fn drain_events(&self) -> impl Iterator<Item = Event> + '_ {
        self.events.try_iter()
    }
}
