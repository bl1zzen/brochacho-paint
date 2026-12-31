# Brochacho Paint

[![Rust](https://img.shields.io/badge/Rust-eframe%20%2F%20egui-orange?logo=rust)](https://www.rust-lang.org/)
[![Platform](https://img.shields.io/badge/platform-Linux%20%7C%20Windows-blueviolet)](#сборка)
[![License: MIT](https://img.shields.io/badge/license-MIT-green)](LICENSE)

Небольшой редактор мемов и картинок на Rust (`eframe`/`egui`) с локальным сохранением проектов и кросс-сборкой под Debian (`.deb`) и Windows (`.exe`).

## Что внутри

- Главное меню с анимированным заголовком `BROCHACHO paint`, лентой проектов и удалением.
- Холст (`1080×1080` или импорт фото), слои, Undo/Redo (`Ctrl+Z` / `Ctrl+Y`), трансформации объектов.
- Инструменты рисования: кисть, ластик, фигуры, заливка, пипетка, выбор цвета и размера.
- Случайный мемный сплэш-экран из `splashes/` при запуске.
- Иконка вшита в ресурсы Windows через `build.rs` и `winres` (`assets/logo.ico`).

## Сборка

Локальный запуск:

```bash
cargo run --release
