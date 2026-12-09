//! Pseudo-terminal: lanza la shell y mueve bytes entre ella y la app.
//!
//! La lectura es bloqueante, así que vive en su propio hilo. Cada vez que lee
//! algo, se lo manda al event loop con un `EventLoopProxy`.

use std::io::{Read, Write};
use std::thread;

use anyhow::{Context, Result};
use portable_pty::{native_pty_system, Child, CommandBuilder, MasterPty, PtySize};
use winit::event_loop::EventLoopProxy;

use crate::event::UserEvent;

pub struct Pty {
    master: Box<dyn MasterPty + Send>,
    writer: Box<dyn Write + Send>,
    // Lo guardamos para que el proceso hijo viva tanto como la Pty.
    _child: Box<dyn Child + Send + Sync>,
}

impl Pty {
    /// Abre una PTY del tamaño indicado y lanza la shell por defecto del usuario
    /// (`$SHELL` en Linux/macOS, `cmd`/PowerShell en Windows).
    pub fn spawn(size: PtySize, proxy: EventLoopProxy<UserEvent>) -> Result<Self> {
        let pair = native_pty_system()
            .openpty(size)
            .context("no se pudo abrir la PTY")?;

        let mut cmd = CommandBuilder::new_default_prog();
        cmd.env("TERM", "xterm-256color");
        cmd.env("COLORTERM", "truecolor");
        cmd.env("TERM_PROGRAM", "mossterm");

        let child = pair
            .slave
            .spawn_command(cmd)
            .context("no se pudo lanzar la shell")?;
        // El lado "slave" ya lo tiene la shell; nosotros nos quedamos con el "master".
        drop(pair.slave);

        let mut reader = pair.master.try_clone_reader()?;
        let writer = pair.master.take_writer()?;

        thread::Builder::new()
            .name("pty-reader".into())
            .spawn(move || {
                let mut buf = [0u8; 8192];
                loop {
                    match reader.read(&mut buf) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => {
                            // Si el event loop ya cerró, send_event falla y cortamos.
                            if proxy
                                .send_event(UserEvent::PtyOutput(buf[..n].to_vec()))
                                .is_err()
                            {
                                return;
                            }
                        }
                    }
                }
                let _ = proxy.send_event(UserEvent::PtyExited);
            })?;

        Ok(Self {
            master: pair.master,
            writer,
            _child: child,
        })
    }

    /// Manda bytes a la shell (teclas, respuestas a consultas de la terminal, etc.).
    pub fn write(&mut self, bytes: &[u8]) {
        if let Err(err) = self
            .writer
            .write_all(bytes)
            .and_then(|_| self.writer.flush())
        {
            log::warn!("error escribiendo en la PTY: {err}");
        }
    }

    /// Avisa a la shell que cambió el tamaño (para que vim, htop, etc. se acomoden).
    pub fn resize(&self, size: PtySize) {
        if let Err(err) = self.master.resize(size) {
            log::warn!("error redimensionando la PTY: {err}");
        }
    }
}
