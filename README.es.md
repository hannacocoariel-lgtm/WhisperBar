# WhisperBar

Aplicación de dictado sin conexión para Windows 11, escrita en Rust. Este repositorio es una primera etapa de desarrollo, no una aplicación de dictado terminada. Por ahora incluye la base del workspace, el framing IPC y una ventana mínima de prueba gráfica con `rust-glass`.

## Requisitos

- Rust 1.90 o posterior, edición 2024.
- Destino Windows GNU `x86_64-pc-windows-gnu` con MSYS2 UCRT64/MinGW-w64. MSVC no es el destino del proyecto.
- GPU compatible con Vulkan o DirectX 12 para `rust-glass`.

## Ejecutar esta versión de desarrollo

Desde una terminal MSYS2 UCRT64 en el directorio del proyecto, después de tener las dependencias de Cargo en `vendor/`:

```powershell
rustup target add x86_64-pc-windows-gnu
./scripts/test.ps1
./scripts/build.ps1
./start.bat
```

Para compilar sin conexión de forma reproducible, copiar una vez las dependencias a `vendor/` desde un entorno con red:

```bash
cargo vendor vendor
```

Los scripts pasan la configuración de fuentes vendorizadas directamente por la CLI de Cargo y usan `--offline`; no crean otro directorio raíz.

La compilación usa GNU, no MSVC. El entorno actual fue Linux ARM64. Aquí no se han verificado la compilación ni la ejecución en Windows.

## Estructura

El workspace contiene crates funcionales para la app, el núcleo y el IPC. Los crates previstos para audio, entrada Win32, SQLite, ASR y LLM se añadirán cuando tengan funcionalidad real, no como binarios de relleno.

## Privacidad

El objetivo es funcionar sin red durante la ejecución. Esta versión todavía no implementa dictado ni ha superado una auditoría completa de red y dependencias. Aún no incluye modelos ni motores de ejecución.

## Idiomas

- [Deutsch](README.md)
- [English](README.en.md)
- [Español](README.es.md)

Consulta `docs/PROGRESS.md`, `docs/FEATURES.md` y `docs/ARCHITEKTUR.md` para conocer el estado y las limitaciones.
