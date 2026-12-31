# del

Un CLI pequeño y multiplataforma para eliminar archivos de forma más segura en Unix/macOS y Windows.

Objetivos principales: mover archivos a una papelera local, llevar un historial para restauraciones sencillas y ofrecer una opción de borrado permanente y seguro.

## Puntos destacados

- Papelera local en vez de borrado inmediato e irreversible
- Restaurar por índice de historial o restaurar la eliminación más reciente
- Registrar timestamps y tamaños en un archivo de historial compacto
- Opción de sobrescritura segura (`-p`) para borrados irreversibles
- Modo simulación (`--dry-run`) para previsualizar acciones sin tocar archivos
- Salida de terminal amigable mediante `rich_rust`

## Ejemplos rápidos

Eliminar un solo archivo a la papelera:

```bash
del archivo.txt
```

Eliminar varios archivos o directorios:

```bash
del archivo1.txt archivo2.txt mi_carpeta/
```

Simular una eliminación sin mover ni borrar archivos:

```bash
del --dry-run archivo.txt
```

Restaurar la última entrada eliminada:

```bash
del -r
```

Restaurar una entrada específica del historial (índice 1-based):

```bash
del -r 3
```

Atajo para restaurar la última eliminación, o restaurarla en otra carpeta:

```bash
del undo
del undo --restore-to ./recuperados
```

Omitir o forzar la cancelación de confirmaciones, y ajustar el detalle de salida:

```bash
del -p --yes archivo.txt
del --clear-history --no
del --verbose archivo.txt
del --quiet archivo.txt
```

Listar el historial y metadatos:

```bash
del --history
```

Buscar en el historial con filtros combinables:

```bash
del --history --name reporte --ext pdf
del --history --date 2026-01-31 --min-size 10KB --max-size 2MB
```

Borrar de forma permanente y segura un archivo (requiere confirmación):

```bash
del -p sensible.log
del -p --verify sensible.log
```

> El borrado permanente sobrescribe el contenido con ceros y pasadas aleatorias, pero no garantiza eliminación forense en SSD, sistemas copy-on-write (APFS/Btrfs), snapshots o hard links. Tampoco atraviesa puntos de montaje durante el borrado recursivo.

Patrones, exclusiones y límite de papelera:

```bash
del "*.log" --exclude importante.log
del './archivo' --max-trash-size 100MB --dry-run
```

Estadísticas, exportar/importar historial y traducción:

```bash
del stats
del --history --export csv
del --history --export json
del --import historial.json
DEL_LANG=en del --help
```

Mostrar ayuda:

```bash
del --help
```

## Instalación

Desde el código fuente:

```bash
git clone https://github.com/jyhro/Del.git
cd Del
./install.sh          # Unix/macOS
# o
./install.ps1         # Windows (PowerShell)
```

Este proyecto no está publicado en crates.io: el crate `del` pertenece a SauersML, el proyecto original en el que está basado este fork.

## Créditos

Basado en [`del` / SauersML/rm](https://github.com/SauersML/rm), publicado bajo licencia MIT.

## Ficha técnica y roadmap

Ver [`docs/FICHA_TECNICA.md`](docs/FICHA_TECNICA.md) para arquitectura, almacenamiento, riesgos conocidos y próximos cambios.

## Cómo funciona (resumen)

- Directorio de la papelera (dependiente de la plataforma): los archivos se mueven aquí en lugar de eliminarse.
- Los archivos se renombran con un sufijo de timestamp para evitar colisiones.
- Un archivo de historial compacto y delimitado por tuberías registra: `original_path|file_name|trash_path|timestamp|size`.

Valores por plataforma:

- Unix/macOS: Papelera `~/.local/share/Trash` — Historial `~/.local/share/del_history`
- Windows: Papelera `%USERPROFILE%\AppData\Local\Temp\Trash` — Historial `%USERPROFILE%\AppData\Local\del_history`

### Borrado permanente (`-p`)

El borrado permanente realiza los siguientes pasos (comportamiento seguro por defecto):

1. Pase XOR en memoria usando randomness de `OsRng` (ofuscación en RAM)
2. Dos pasadas de sobrescritura con datos criptográficamente aleatorios sobre el contenido del fichero
3. Eliminación del fichero del disco

Los archivos de longitud cero se eliminan directamente sin sobrescritura. Los directorios se procesan recursivamente y cada archivo se borra individualmente.

## Estructura del proyecto

```txt
src/
├── main.rs        # Punto de entrada y wiring (Console + Summary lifecycle)
├── domain.rs      # Tipos de dominio, errores, contadores Summary
├── output.rs      # Salida en terminal y prompts (UI en español)
├── cli.rs         # Parseo de argumentos → `Command` enum
├── history.rs     # Lectura y escritura del historial
├── trash.rs       # Mover/restaurar desde la papelera
└── permanent.rs   # Lógica de sobrescritura segura y eliminación
```

Nota de diseño: la lógica de negocio nunca lee stdin ni imprime directamente — `output.rs` gestiona toda la E/S y el formateo.

## Desarrollo

Compilar y ejecutar localmente:

```bash
cargo build           # compilación en modo debug
cargo build --release # compilación en modo release
cargo run -- <args>   # ejecutar la CLI
```

Ejecutar tests:

```bash
cargo test            # ejecutar pruebas unitarias (inline)
cargo test <nombre>   # ejecutar una sola prueba por nombre
```

## Contribuir

Las contribuciones son bienvenidas. Consulta las guías de contribución para flujo de trabajo y estilo:

- [Guía de contribución (EN)](docs/en/CONTRIBUTING.md)
- [Guía de contribución (ES)](docs/es/CONTRIBUTING.md)

Cuando agregues funciones que cambien textos visibles por el usuario, ten en cuenta que este proyecto usa actualmente cadenas de UI en español en `output.rs`.

## Hoja de ruta e incidencias

Consulta la documentación en [docs/README.md](docs/README.md) para guías, hoja de ruta e instrucciones para reportar issues.

**Documentación:** [docs/README.md](docs/README.md)

## Licencia

Este proyecto está bajo la licencia MIT — ver [LICENSE](LICENSE).

## Agradecimientos

- `rich_rust` para el formateo en terminal
- Inspiración: flujos de trabajo tradicionales de papelera y restauración
