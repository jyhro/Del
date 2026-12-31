<p align="center">
  <img src="docs/banner.svg" alt="del — CLI de borrado seguro con papelera, historial y restauración" width="100%">
</p>

<p align="center">
  <a href="https://github.com/jyhro/Del/releases/latest"><img src="https://img.shields.io/github/v/release/jyhro/Del?label=release" alt="Último release"></a>
  <a href="https://github.com/jyhro/Del/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/jyhro/Del/ci.yml?label=CI" alt="Estado de CI"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-green" alt="Licencia MIT"></a>
  <img src="https://img.shields.io/badge/Rust-2024-orange" alt="Rust edition 2024">
</p>

# del

`del` es una herramienta de línea de comandos para eliminar archivos y carpetas sin perder la opción de recuperarlos. Por defecto manda los elementos a la papelera y guarda un historial; cuando hace falta borrar de verdad, ofrece sobrescritura con verificación opcional.

Funciona en Linux, macOS y Windows.

## Qué incluye

- Papelera nativa en macOS (`~/.Trash`) y estructura freedesktop en Linux (`Trash/files` + `Trash/info`). En Windows usa una carpeta propia por ahora.
- Restauración por índice, restauración de la última eliminación con `del undo` y restauración en otra carpeta con `--restore-to`.
- Historial con filtros por fecha, nombre, extensión y tamaño.
- Exportación e importación del historial en CSV o JSON.
- Patrones glob, `--exclude`, límite de papelera con purga LRU y estadísticas con `del stats`.
- Borrado permanente con pasada de ceros, pasadas aleatorias, `--verify` y bloqueo de puntos de montaje.
- Modo simulación (`--dry-run`), salida detallada o silenciosa (`--verbose` / `--quiet`) y confirmaciones `--yes` / `--no`.
- Interfaz en español por defecto; inglés básico con `DEL_LANG=en`.

## Instalación

Desde el código fuente:

```bash
git clone https://github.com/jyhro/Del.git
cd Del
./install.sh          # Unix/macOS
# o
./install.ps1         # Windows (PowerShell)
```

Este proyecto no está publicado en crates.io. El crate `del` pertenece a [SauersML/rm](https://github.com/SauersML/rm), el proyecto original en el que está basado este fork.

## Uso rápido

Eliminar a la papelera:

```bash
del archivo.txt
del archivo1.txt archivo2.txt mi_carpeta/
```

Simular antes de ejecutar:

```bash
del --dry-run archivo.txt
```

Restaurar:

```bash
del -r                 # última eliminación
del -r 3               # entrada 3 del historial
del undo               # atajo para la última
del undo --restore-to ./recuperados
```

Ver y filtrar el historial:

```bash
del --history
del --history --name reporte --ext pdf
del --history --date 2026-01-31 --min-size 10KB --max-size 2MB
```

Exportar, importar y ver estadísticas:

```bash
del --history --export csv
del --history --export json
del --import historial.json
del stats
```

Patrones, exclusiones y límite de papelera:

```bash
del "*.log" --exclude importante.log
del archivo.txt --max-trash-size 100MB
del archivo.txt --max-trash-size 100MB --dry-run
```

Borrado permanente:

```bash
del -p sensible.log
del -p --verify sensible.log
```

También acepta `--` para nombres que empiezan con `-`:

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

Al eliminar, el archivo se renombra con un sufijo de timestamp y se mueve a la papelera. El historial guarda ruta original, nombre, ruta en papelera, timestamp y tamaño.

El formato actual del historial empieza con `v2|` y escapa `%`, `|`, saltos de línea y retorno de carro. Las entradas anteriores sin prefijo se siguen leyendo.

Ubicaciones por plataforma:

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

## Licencia

MIT. Ver [LICENSE](LICENSE).

## Créditos

- Basado en [`del` / SauersML/rm](https://github.com/SauersML/rm), publicado bajo licencia MIT.
- Formateo de terminal con [`rich_rust`](https://crates.io/crates/rich_rust).
