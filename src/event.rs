//! Eventos propios que viajan desde otros hilos hacia el event loop de la ventana.

#[derive(Debug)]
pub enum UserEvent {
    /// Llegaron bytes nuevos desde la shell.
    PtyOutput(Vec<u8>),
    /// La shell terminó (por ejemplo, escribiste `exit`).
    PtyExited,
}
