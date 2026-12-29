# OTAG

Intérprete minimalista en Rust para ejecutar tareas locales mediante etiquetas, pensado para que agentes de IA o scripts operen sobre archivos y terminal de forma sencilla.

> **Advertencia:** OTAG ejecuta comandos y modifica archivos con tus permisos. No filtra, no aísla ni pide confirmación: la seguridad queda a cargo de quien lo use.

## Compilación y uso

```powershell
rustc -O otag.rs
```

El código se puede pasar como argumento o por entrada estándar:

```powershell
.\otag.exe -e "<ota><return>ok</return></ota>"
"<ota><return>ok</return></ota>" | .\otag.exe
```

Para bloques con comillas o tildes en PowerShell, guárdalos en un archivo UTF-8 y envíalos así:

```powershell
$OutputEncoding = New-Object System.Text.UTF8Encoding $false
Get-Content .\tarea.otag -Raw -Encoding UTF8 | .\otag.exe
```

En Linux o macOS: `./otag < tarea.otag`

## Ejemplo

```text
<ota>
  <!-- crea un archivo y lee su última línea -->
  <file="w" path="notas.txt">uno
dos
tres</file>
  <var ultima><file="r" path="notas.txt" part="-1:"></file></var>
  <return>Última línea: <$ultima></return>
</ota>
```

Salida: `return {Última línea: tres}`

## Cómo se ejecuta

- Las etiquetas se ejecutan en orden, de arriba abajo.
- `<ota>...</ota>` envuelve el bloque, aunque es opcional.
- El texto suelto entre etiquetas se ignora.
- Las rutas relativas parten de la carpeta desde la que ejecutas OTAG.

## Variables

`<var nombre>...</var>` guarda un valor y `<$nombre>` lo lee.

- Puede combinar texto con `print`, `exec` y `file`: `<var saludo>Hola <exec>whoami</exec></var>`
- El nombre no admite espacios, `=` ni comillas.
- Se quitan los espacios y saltos de línea de los extremos del valor.
- Una variable que no existe se deja tal cual.
- El valor nunca se interpreta como etiqueta de OTAG.
- Se pueden usar en `print`, `exec`, `return`, `var` y en el contenido, `path` y `part` de `file`.
- Dentro de `var` no se ejecutan `var`, `return` ni comentarios.

## Etiquetas

| Etiqueta | Qué hace |
|---|---|
| `<print>texto</print>` | Muestra el texto. Dentro de `var`, solo lo guarda. |
| `<exec>comando</exec>` | Ejecuta en PowerShell (Windows) o `sh` (Linux/macOS) y muestra o guarda la salida. |
| `<file="modo" path="ruta">contenido</file>` | Lee o modifica un archivo. El modo va primero. |
| `<return>texto</return>` | Muestra el resultado y termina. No borra la salida anterior. |
| `<!-- texto -->` | Comentario. |

## Archivos

| Modo | Qué hace | Devuelve | ¿Debe existir? |
|---|---|---|---|
| `r` | Lee | Contenido | Sí |
| `w` | Crea o sobrescribe | Nada | No |
| `a` | Crea o agrega al final | Nada | No |
| `x` | Crea | Nada | No debe existir |
| `r+`, `rw` | Sobrescribe; sin contenido, solo lee | Contenido anterior | Sí |
| `ra` | Agrega al final | Contenido anterior | Sí |
| `w+` | Crea o sobrescribe | Contenido nuevo | No |
| `a+` | Crea o agrega al final | Contenido nuevo | No |
| `x+` | Crea | Contenido nuevo | No debe existir |

- En modo `r`, `</file>` es opcional. En los demás es obligatorio.
- `b` activa el modo binario en hex: `<file="wb" path="d.bin">FF 00 A1</file>`
- `t` indica texto, que es el comportamiento por defecto. La lectura requiere UTF-8.
- Al crear o sobrescribir texto se quitan los espacios y saltos de línea de los extremos. Al agregar, no.
- Las carpetas de la ruta deben existir.

### Recorte por líneas

`part="inicio:fin"` recorta lo que devuelve `file`. La primera línea es la 0 y `fin` no se incluye.

| Valor | Resultado |
|---|---|
| `0:10` | Primeras 10 líneas |
| `5:` | Desde la sexta línea |
| `-5:` | Últimas 5 líneas |

## Errores

Un error detiene la ejecución, se escribe en `stderr` y devuelve código de salida 1. Lo ya ejecutado no se deshace.

| Código | Causa |
|---|---|
| `SIN_CIERRE` | Falta cerrar una etiqueta o un comentario |
| `CIERRE_SIN_APERTURA` | Cierre suelto |
| `TAG_DESCONOCIDO` | Etiqueta que no existe |
| `FALTA_ATTR` | Falta un nombre, modo, ruta o argumento |
| `MODO_NO_SOPORTADO` | Modo de archivo no válido |
| `PART_INVALIDO` | `part` mal escrito |
| `HEX_INVALIDO` | Contenido binario mal escrito |
| `ARCHIVO_NO_EXISTE` | No se encontró el archivo |
| `ARCHIVO_YA_EXISTE` | `x` sobre un archivo existente |
| `NO_SE_PUDO_LEER` | Fallo de lectura |
| `NO_SE_PUDO_ESCRIBIR` | Fallo de escritura |
| `NO_ES_TEXTO` | El archivo no es UTF-8; usa `b` |
| `COMANDO_FALLO` | El comando de `exec` falló |

## Límites

- Una etiqueta no puede contener otra igual ni su propio cierre como texto.
- Las variables usadas en `exec` pasan tal cual al comando.
