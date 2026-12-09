# 🌿 Mossterm

> A cozy terminal emulator where pixel-art critters live, react to your commands and grow alongside you.

Mossterm es una terminal escrita en Rust con estética pixel art: fondos animados que van rotando, y bichitos que viven en tu pantalla y reaccionan a lo que hacés. Si falla un comando, se ponen tristes. Si una compilación tarda, se duermen. Si hacés `git push`, festejan.

![Mossterm, etapa 1](docs/etapa-1.png)

## Estado

🚧 **Etapa 1**: ya anda como terminal básica.

## Roadmap

- [x] **Etapa 1**: ventana, shell en una PTY, texto con fuente bitmap 8x8, colores ANSI/256/truecolor, cursor y scroll con la rueda
- [ ] **Etapa 2**: terminal completa (selección y copiar/pegar, mouse, caracteres anchos, parpadeo del cursor, renderizar solo lo que cambió)
- [ ] **Etapa 3**: fondos pixel art en capas con parallax, que roten cada X minutos y con transiciones
- [ ] **Etapa 4**: personajes animados a partir de archivos de Aseprite (`.ase`)
- [ ] **Etapa 5**: integración con la shell (OSC 133) para que los personajes reaccionen a los comandos
- [ ] **Etapa 6**: skins configurables en TOML con recarga en caliente

## Cómo correrlo

Necesitás [Rust](https://rustup.rs) (stable).

```bash
git clone https://github.com/JuanBona/Mossterm
cd Mossterm
cargo run --release
```

En Linux puede que necesites las librerías de desarrollo de X11/Wayland (`libxkbcommon-dev`, `libwayland-dev`). En Windows y macOS anda directo.

Para ver logs de debug: `RUST_LOG=debug cargo run`.

## Arquitectura

```text
 teclado ──► App ──► Pty (writer) ──► shell
                                        │
 pantalla ◄── Renderer ◄── Terminal ◄── hilo lector ◄─┘
                            (alacritty_terminal)   (UserEvent::PtyOutput)
```

| Módulo | Qué hace |
|---|---|
| `main.rs` | Arranca el event loop de winit |
| `app.rs` | Une todo: ventana, eventos, resize y redibujado |
| `pty.rs` | Lanza la shell en una pseudo-terminal y lee su salida en un hilo aparte |
| `terminal.rs` | Envuelve a `alacritty_terminal`, que interpreta las secuencias ANSI y mantiene la grilla |
| `input.rs` | Traduce las teclas a los bytes que espera la shell |
| `render/` | Dibuja la grilla píxel por píxel en un framebuffer (CPU, con `softbuffer`) |

### Decisiones

- **Rendering por CPU con `softbuffer`**: para pixel art alcanza y sobra, y el código se entiende fácil. Si más adelante hacen falta shaders, solo hay que pasar `render/` a `wgpu`.
- **`alacritty_terminal`** para el parser VT y la grilla, así no reinventamos años de casos borde.
- **`portable-pty`** para que funcione igual en Linux, macOS y Windows.

## Licencia

MIT
