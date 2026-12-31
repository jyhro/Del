<!-- prettier-ignore -->
<div align="center">

<img src="docs/banner.svg" alt="del — CLI de borrado seguro con papelera, historial y restauración" width="100%">

# del

**Eliminá archivos sin perder la opción de recuperarlos.**  
Papelera, historial, restauración y borrado permanente desde la terminal.

[![Release](https://img.shields.io/github/v/release/jyhro/Del?style=flat-square&label=release)](https://github.com/jyhro/Del/releases/latest)
[![CI](https://img.shields.io/github/actions/workflow/status/jyhro/Del/ci.yml?style=flat-square&label=CI)](https://github.com/jyhro/Del/actions/workflows/ci.yml)
[![License](https://img.shields.io/badge/license-MIT-yellow?style=flat-square)](LICENSE)
[![Rust](https://img.shields.io/badge/Rust-1.95%20(edition%202024)-orange?style=flat-square)](https://www.rust-lang.org/)
![Linux](https://img.shields.io/badge/Linux-✓-success?style=flat-square)
![macOS](https://img.shields.io/badge/macOS-✓-success?style=flat-square)
![Windows](https://img.shields.io/badge/Windows-✓-success?style=flat-square)

[Características](#características) • [Instalación](#instalación) • [Uso](#uso) • [Cómo funciona](#cómo-funciona) • [Desarrollo](#desarrollo) • [Documentación](#documentación)

</div>

`del` mueve archivos y carpetas a la papelera y anota cada eliminación en un historial, así podés recuperarlos si te equivocás. Si necesitás borrar de verdad, `-p` sobrescribe el contenido antes de eliminar el archivo.

> [!TIP]
> Probá cualquier operación destructiva con `del --dry-run` primero. No mueve ni borra nada.

## Características

| Área | Qué hace |
| --- | --- |
| Papelera | Nativa en macOS (`~/.Trash`) y freedesktop en Linux (`Trash/files` + `Trash/info`). En Windows usa una carpeta propia por ahora. |
| Restauración | Última eliminación con `del undo`, por índice con `del -r N`, o a otra carpeta con `--restore-to`. |
| Historial | Filtros por fecha, nombre, extensión y tamaño; exportación e importación CSV/JSON; estadísticas con `del stats`. |
| Patrones | Globs, `--exclude`, límite de papelera con purga LRU y simulación con `--dry-run`. |
| Borrado permanente | Pasada de ceros, dos pasadas aleatorias, `--verify` y bloqueo de puntos de montaje. |
| Interfaz | Salida con `rich_rust`, `--verbose`/`--quiet`, confirmaciones `--yes`/`--no` y español por defecto con inglés básico. |

## Instalación

> [!NOTE]
> Requiere Rust 1.95 o superior (edition 2024).

Desde el código fuente:

```bash
git clone https://github.com/jyhro/Del.git
cd Del
./install.sh          # Unix/macOS
# o
./install.ps1         # Windows (PowerShell)
```

Este proyecto no está publicado en crates.io. El crate `del` pertenece a [SauersML/rm](https://github.com/SauersML/rm), el proyecto original en el que está basado este fork.

## Uso

### Eliminar y simular

```bash
del archivo.txt
del archivo1.txt archivo2.txt mi_carpeta/
del --dry-run archivo.txt
```

### Restaurar

```bash
del -r                 # última eliminación
del -r 3               # entrada 3 del historial
del undo               # atajo para la última
del undo --restore-to ./recuperados
```

### Historial

```bash
del --history
del --history --name reporte --ext pdf
del --history --date 2026-01-31 --min-size 10KB --max-size 2MB
del --history --export csv
del --history --export json
del --import historial.json
del stats
```

### Patrones y límite de papelera

```bash
del "*.log" --exclude importante.log
del archivo.txt --max-trash-size 100MB
del archivo.txt --max-trash-size 100MB --dry-run
```

### Borrado permanente

```bash
del -p sensible.log
del -p --verify sensible.log
```

### Nombres que empiezan con `-`

```bash
del -- -archivo-raro.txt
```

### Confirmaciones y salida

```bash
del -p --yes archivo.txt       # omite confirmación
del --clear-history --no       # cancela sin preguntar
del --verbose archivo.txt
del --quiet archivo.txt
DEL_LANG=en del --help
```

## Cómo funciona

Al eliminar, el archivo se renombra con un sufijo de timestamp y se mueve a la papelera. El historial guarda la ruta original, el nombre, la ruta en la papelera, el timestamp y el tamaño.

El formato actual del historial empieza con `v2|` y escapa `%`, `|`, saltos de línea y retorno de carro. Las entradas anteriores sin prefijo se siguen leyendo.

| Plataforma | Papelera | Historial |
| --- | --- | --- |
| macOS | `~/.Trash` | `~/.local/share/del_history` |
| Linux | `$XDG_DATA_HOME/Trash/files` (o `~/.local/share/Trash/files`) | `$XDG_DATA_HOME/del_history` |
| Windows | `%USERPROFILE%\AppData\Local\Temp\Trash` | `%USERPROFILE%\AppData\Local\del_history` |

### Borrado permanente (`-p`)

El borrado permanente hace, por defecto:

1. XOR en memoria con bytes de `OsRng`.
2. Una pasada de ceros (verificable con `--verify`).
3. Dos pasadas de sobrescritura con datos aleatorios.
4. Eliminación del archivo.

Los archivos vacíos se eliminan sin sobrescritura. Los directorios se recorren recursivamente sin cruzar puntos de montaje.

> [!WARNING]
> El borrado permanente sobrescribe el contenido, pero no garantiza eliminación forense en SSD, sistemas copy-on-write (APFS/Btrfs), snapshots o hard links.

## Idiomas

| Idioma | Código | Estado | Cobertura actual | Objetivo |
| --- | --- | --- | --- | --- |
| Español | `es` | Soportado, default | 100% | 100% |
| Inglés | `en` | Soportado, parcial | ≈70% estimado | 100% (#47) |
| Portugués | `pt` | Planificado | 0% | 100% (#47) |

La cobertura y los próximos idiomas se detallan en [docs/FICHA_TECNICA.md](docs/FICHA_TECNICA.md).

## Estructura del proyecto

```txt
src/
├── main.rs        # Entrada, rutas por plataforma y orquestación
├── cli.rs         # Parseo de argumentos, globs y Command
├── domain.rs      # Tipos de dominio, errores, Summary y estadísticas
├── history.rs     # Historial con lock y escritura atómica
├── trash.rs       # Papelera, restauración, purga y trashinfo
├── permanent.rs   # Sobrescritura y borrado permanente
├── backup.rs      # Exportación/importación CSV y JSON
├── i18n.rs        # Capa de traducción ES/EN
└── output.rs      # Salida en terminal, prompts y verbosidad
```

La lógica de negocio no imprime ni lee stdin. `output.rs` concentra la presentación.

## Desarrollo

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test                     # 102 unitarios + 4 de integración
cargo test --test cli_smoke    # smoke tests de la CLI
cargo build --release
```

La CI corre en Ubuntu, macOS y Windows. Las pruebas de integración usan un `HOME`/`USERPROFILE` temporal y no tocan la papelera real.

## Documentación

- [Ficha técnica y roadmap](docs/FICHA_TECNICA.md)
- [Documentación general](docs/README.md)
- [Guía de contribución (ES)](docs/es/CONTRIBUTING.md) · [English](docs/en/CONTRIBUTING.md)
- [Issues abiertos](https://github.com/jyhro/Del/issues)

<div align="center">
<sub>Basado en <a href="https://github.com/SauersML/rm">SauersML/rm</a> · Licencia <a href="LICENSE">MIT</a> · Salida con <a href="https://crates.io/crates/rich_rust">rich_rust</a></sub>
</div>
