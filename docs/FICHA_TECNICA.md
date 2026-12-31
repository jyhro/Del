# Ficha técnica — del

## Identidad

- Nombre del binario y del crate: `del`
- Versión de referencia (última con cambios de código): `0.5.7`
- Lenguaje: Rust, edition 2024
- Licencia: MIT
- Repositorio: https://github.com/jyhro/Del
- Proyecto original: [`del` / SauersML/rm](https://github.com/SauersML/rm)

## Qué hace

`del` mueve archivos y carpetas a la papelera, guarda un historial para restaurarlos y ofrece un borrado permanente con sobrescritura. La interfaz está en español por defecto y se puede cambiar a inglés con `DEL_LANG=en`.

## Arquitectura

| Módulo | Responsabilidad |
| --- | --- |
| `main.rs` | Punto de entrada, rutas por plataforma y orquestación de comandos |
| `cli.rs` | Parseo de argumentos, globs, exclusión y validaciones |
| `domain.rs` | Entidades, errores, traits, resumen y estadísticas |
| `history.rs` | Persistencia del historial con lock y escritura atómica |
| `trash.rs` | Papelera, restauración, purga LRU e integración freedesktop |
| `permanent.rs` | Sobrescritura con ceros y pasadas aleatorias |
| `output.rs` | Salida con `rich_rust`, prompts, verbosidad e idioma |
| `backup.rs` | Exportación e importación CSV/JSON del historial |
| `i18n.rs` | Traducción por frases ES/EN |

La lógica de negocio no imprime ni lee stdin. Los módulos devuelven tipos de dominio y `output.rs` se encarga de la presentación.

## Almacenamiento

- Historial Unix/macOS: `~/.local/share/del_history`
- Historial Linux: `$XDG_DATA_HOME/del_history` o `~/.local/share/del_history`
- Historial Windows: `%USERPROFILE%\AppData\Local\del_history`
- Papelera macOS: `~/.Trash`
- Papelera Linux: `$XDG_DATA_HOME/Trash/files` con metadatos en `Trash/info/*.trashinfo`
- Papelera Windows: `%USERPROFILE%\AppData\Local\Temp\Trash` (pendiente de migrar a Recycle Bin, issue #44)
- Última confirmación manual: archivo `del_last_choice` junto al historial

El historial nuevo empieza con `v2|` y escapa `%`, `|`, saltos de línea y retorno de carro. Las líneas legacy sin prefijo se siguen leyendo.

## Capacidades actuales

- Borrado a papelera, restauración por índice o `undo`, y restauración en otra carpeta con `--restore-to`.
- Historial con filtros por fecha, nombre, extensión y tamaño, exportación/importación CSV y JSON.
- Borrado permanente con pasada de ceros, dos pasadas aleatorias, `--verify` opcional y bloqueo de puntos de montaje.
- Purga LRU con `--max-trash-size`, estadísticas con `del stats`, y simulación con `--dry-run`.
- Patrones glob, `--exclude`, confirmaciones `--yes`/`--no` y recordatorio de la última respuesta.
- Salida con `--verbose`/`--quiet` sin estado global y textos en español o inglés básico.
- CI en Ubuntu, macOS y Windows con `fmt`, `clippy -D warnings`, tests unitarios y smoke tests de integración.

## Idiomas y cobertura

La cobertura es el porcentaje de textos visibles cubiertos por el catálogo de traducciones. El español es la referencia y el inglés usa por ahora reemplazo de frases.

| Idioma | Código | Estado | Cobertura actual | Objetivo | Issue |
| --- | --- | --- | --- | --- | --- |
| Español | `es` | Soportado, idioma por defecto | 100% | 100% | — |
| Inglés | `en` | Soportado, parcial | ≈70% (estimado; faltan ayuda, errores de dominio y panel) | 100% | #47 |
| Portugués | `pt` | Planificado | 0% | 100% | #47 |

No hay otros idiomas planificados por ahora. La issue #47 concentra el catálogo completo ES/EN, la suma de portugués y la detección de locale del sistema.

## Calidad y versionado

- `cargo test`: 102 tests unitarios y 4 de integración.
- `cargo clippy --all-targets -- -D warnings` y `cargo fmt --check` en CI.
- Solo los cambios estructurales, features y mejoras de código suben versión en `Cargo.toml`, crean tag `vX.Y.Z` y publican release en GitHub.
- Los cambios solo de documentación (README, banner, ficha, issues, comentarios) no cambian la versión ni crean tag/release.
- En 0.x, un cambio incompatible o una funcionalidad nueva sube el minor; un fix sube el patch.

## Riesgos y límites conocidos

- El borrado permanente no garantiza eliminación forense en SSD, sistemas copy-on-write (APFS/Btrfs), snapshots ni hard links.
- La papelera de Windows todavía no es la nativa.
- La traducción al inglés funciona por reemplazo de frases y puede dejar textos sin traducir.
- El formato de historial v2 no lo leen versiones anteriores del binario.
- Los archivos movidos a la papelera heredan los permisos originales del archivo; los directorios de papelera e historial se crean con permisos privados en Unix.

## Próximos cambios

| Prioridad | Cambio | Issue |
| --- | --- | --- |
| Alta | Archivo de configuración persistente para defaults | #43 |
| Alta | Papelera nativa de Windows (Recycle Bin) | #44 |
| Alta | Paquete completo de papelera exportable/importable | #45 |
| Media | Retención y purga programada por antigüedad | #46 |
| Media | Localización ES/EN completa y portugués | #47 |
| Media | Completions de shell y página man | #48 |
| Media | Publicación en crates.io bajo nombre disponible y binarios en gestores | #49 |
| Media | Separar librería de CLI y ampliar pruebas de contrato | #50 |
| Baja | Fuzzing y property tests para parsers | #51 |
| Baja | Restauración múltiple y ordenamiento del historial | #52 |

Cada issue tiene criterios de aceptación y validación en GitHub. El orden propuesto es: #44 y #43 primero, porque afectan plataforma y ergonomía diaria; después #47, #50 y #45; el resto según prioridad del mantenedor.

## Cómo verificar un cambio

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

Los smoke tests de integración viven en `tests/cli_smoke.rs` y usan un `HOME`/`USERPROFILE` temporal, por lo que no tocan la papelera ni el historial reales.
