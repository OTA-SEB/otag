# OTAG

Intérprete minimalista en Rust para ejecutar tareas locales mediante etiquetas OTAG, pensado para que agentes de IA o scripts operen sobre archivos y terminal de forma sencilla.

## Sintaxis básica

Todo bloque corre dentro de `<ota>...</ota>`:

```text
<ota>
  <var lista><exec>Get-ChildItem -Name</exec></var>
  <return><$lista></return>
</ota>
```

## Etiquetas

- **`<var nombre>...</var>`**: Guarda texto o captura únicamente la salida generada por la etiqueta interna en ese instante. Se lee con `<$nombre>`.
- **`<print>...</print>`**: Muestra texto en consola.
- **`<file="modo" path="..." part="...">...</file>`**: Lee o modifica archivos.
  - Modos: `r` (leer), `w` (escribir), `a` (agregar), `x` (crear si no existe), `b` (binario en hex), `t` (texto) y combinaciones (`r+`, `w+`, `rb`, `wb`, etc.).
  - `part="inicio:fin"`: recorta líneas (acepta índices negativos).
- **`<exec>...</exec>`**: Corre comandos en la terminal del sistema (PowerShell en Windows, `sh` en Linux/macOS) y devuelve su salida.
- **`<return>...</return>`**: Filtra y entrega exclusivamente el resultado final que debe recibir el agente o script.
- **`<!-- ... -->`**: Comentario ignorado por el intérprete.

## Errores

Ante un fallo estructural, detiene la ejecución y devuelve un código corto (`SIN_CIERRE`, `CIERRE_SIN_APERTURA`, `TAG_DESCONOCIDO`, `FALTA_ATTR`, `ARCHIVO_NO_EXISTE`, `ARCHIVO_YA_EXISTE`, `NO_SE_PUDO_ESCRIBIR`, `HEX_INVALIDO`, `PART_INVALIDO`, `MODO_NO_SOPORTADO`).

## Compilación y uso

Compilar sin dependencias con `rustc`:

```powershell
rustc -O otag.rs
```

Ejecución por argumento o entrada estándar:

```powershell
.\otag.exe -e "<ota><return>ok</return></ota>"
"<ota><return>ok</return></ota>" | .\otag.exe
```
