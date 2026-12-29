# OTAG

OTAG es un mini-lenguaje / intérprete en Rust para automatizar tareas con tags tipo XML.

Escribes un bloque <ota>...</ota> y el intérprete ejecuta var, print, file, exec y return.

## Cómo funciona

```otag
<ota>
<var nombre>Mundo</var>
<print>Hola <$nombre></print>
<return>Hola <$nombre></return>
</ota>
```

Las variables se crean con <var nombre>valor</var> y se usan con <$nombre>.

## Tags

### <var nombre>...</var>
Guarda una variable. Puede capturar texto literal, o el resultado de un <print>, <file>, o <exec> interno.

```otag
<var contenido><file="r" path="nota.txt"></file></var>
<var salida><exec>dir</exec></var>
```

### <print>...</print>
Imprime en consola. Soporta <$variable>.

### <file="modo" path="..." part="...">...</file>
Lee / escribe archivos.

Modos:
- r = leer, si no existe da ARCHIVO_NO_EXISTE
- w = escribir / sobreescribir
- a = agregar al final
- x = crear solo si no existe, si existe da ARCHIVO_YA_EXISTE
- b = binario, combinado con los anteriores, ej: rb, wb. El contenido binario va en hex separado por espacios, ej: FF 00 A1
- t = texto, ej: rt, wt
- rw, ra, r+, w+, a+, x+ = leer + escribir combinados

part="inicio:fin" recorta por líneas, soporta negativos. Ej: part="0:10", part="-5:".

```otag
<file="w" path="prueba.txt">hola</file>
<file="r" path="prueba.txt"></file>
<file="r" path="prueba.txt" part="0:1"></file>
```

### <exec>...</exec>
Ejecuta un comando en PowerShell y devuelve su salida.

```otag
<exec>Remove-Item "prueba.txt" -Force</exec>
```

### <return>...</return>
Termina y devuelve el valor. Soporta <$variable>.

```otag
<return>Listo <$nombre></return>
```

### <!-- ... -->
Comentario, se ignora.

## Errores

El intérprete no se cae en silencio, imprime errores con código:

- SIN_CIERRE - abriste un tag y no lo cerraste
- CIERRE_SIN_APERTURA - encontraste </tag> sin abrirlo
- TAG_DESCONOCIDO - usaste un tag que no existe. Solo existen var, print, file, exec, return
- FALTA_ATTR - falta path, modo, o nombre en var
- ARCHIVO_NO_EXISTE / ARCHIVO_YA_EXISTE
- NO_SE_PUDO_ESCRIBIR
- HEX_INVALIDO - contenido binario no es hex válido
- PART_INVALIDO - part no es inicio:fin válido
- MODO_NO_SOPORTADO

## Compilar

```bash
cargo build --release
```

El binario queda en target/release/.

Uso:

```bash
# por argumento
./otag -e "<ota><return>hola</return></ota>"

# por stdin
echo "<ota><return>hola</return></ota>" | ./otag
```

## Estado

- Host / intérprete en Rust: completo
- Extensión de navegador: en progreso
