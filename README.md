# Brochacho Paint

[![Rust](https://img.shields.io/badge/Rust-eframe%20%2F%20egui-orange?logo=rust)](https://www.rust-lang.org/)
[![Platform](https://img.shields.io/badge/platform-Linux%20%7C%20Windows-blueviolet)](#build)
[![License: MIT](https://img.shields.io/badge/license-MIT-green)](LICENSE)

A lightweight meme and image editor built with Rust (`eframe`/`egui`).

Небольшой редактор мемов и картинок на Rust (`eframe`/`egui`).

## What's Inside / Что внутри

- Canvas (`1080×1080` or photo import), layers, Undo/Redo (`Ctrl+Z` / `Ctrl+Y`), and item transforms.
  Холст (`1080×1080` или импорт фото), слои, Undo/Redo (`Ctrl+Z` / `Ctrl+Y`), трансформации объектов.
- Drawing tools: brush, eraser, shapes, flood fill, eyedropper, color picker, and brush size slider.
  Инструменты рисования: кисть, ластик, фигуры, заливка, пипетка, выбор цвета и размера.
- Random splash screen from `splashes/` on launch.
  Случайный сплэш-экран из `splashes/` при запуске.
- Icon embedded into Windows resources via `build.rs` and `winres` (`assets/logo.ico`).
  Иконка вшита в ресурсы Windows через `build.rs` и `winres` (`assets/logo.ico`).

## Build / Сборка

Run locally / Локальный запуск:

```bash
cargo run --release
```

Windows `.exe` with icon (via `mingw-w64`) / `.exe` с иконкой (через `mingw-w64`):

```bash
WINDRES=x86_64-w64-mingw32-windres cargo build --release --target x86_64-pc-windows-gnu
```

Debian `.deb`:

```bash
cargo build --release

PKG=~/deb-build/brochacho-paint_0.1.0_amd64
rm -rf "$PKG"
mkdir -p "$PKG/DEBIAN" "$PKG/usr/bin" "$PKG/usr/share/applications" "$PKG/usr/share/icons/hicolor/256x256/apps"

cp target/release/brochacho-paint "$PKG/usr/bin/brochacho-paint"
chmod 755 "$PKG/usr/bin/brochacho-paint"
cp assets/logo.png "$PKG/usr/share/icons/hicolor/256x256/apps/brochacho-paint.png"

cat << 'EOF' > "$PKG/usr/share/applications/brochacho-paint.desktop"
[Desktop Entry]
Type=Application
Name=Brochacho Paint
Exec=brochacho-paint
Icon=brochacho-paint
Categories=Graphics;2DGraphics;
Terminal=false
EOF

cat << 'EOF' > "$PKG/DEBIAN/control"
Package: brochacho-paint
Version: 0.1.0
Section: graphics
Priority: optional
Architecture: amd64
Maintainer: Bl1zzen <bl1zzen@localhost>
Description: Brochacho Paint
EOF

dpkg-deb --build --root-owner-group "$PKG" ./brochacho-paint_0.1.0_amd64.deb
```

## Files / Файлы

- `src/main.rs` — window setup, event loop, compositing, text, and integrations.
  Окно, цикл событий, композитинг, текст и интеграции.
- `src/extra.rs` — `wave_title`, menu, drawing tools, history, and projects.
  `wave_title`, меню, инструменты рисования, история и проекты.
- `build.rs` — Windows resource icon binding (`assets/logo.ico`).
  Привязка `assets/logo.ico` для Windows-сборки.
- `assets/logo.png`, `assets/logo.ico` — artwork and app icons.
  Графика и иконки.

## License / Лицензия

[MIT](LICENSE)
