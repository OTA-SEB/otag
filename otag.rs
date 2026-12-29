use std::collections::HashMap;
use std::env;
use std::fs::{self, OpenOptions};
use std::io::{self, Read, Write};
use std::process::{self, Command};

type Fail = (&'static str, String);
type Vars = HashMap<String, String>;

fn fail<T>(code: &'static str, msg: impl Into<String>) -> Result<T, Fail> {
    Err((code, msg.into()))
}

/// Una sola pasada: el valor insertado no se vuelve a expandir.
fn expand_vars(text: &str, vars: &Vars) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(i) = rest.find("<$") {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        match rest.find('>').and_then(|e| vars.get(&rest[2..e]).map(|v| (e, v))) {
            Some((e, v)) => { out.push_str(v); rest = &rest[e + 1..]; }
            None => { out.push_str("<$"); rest = &rest[2..]; }
        }
    }
    out.push_str(rest);
    out
}

/// Posición del '>' que cierra el tag, ignorando los que van entre comillas.
fn tag_end(s: &str) -> Option<usize> {
    let mut quoted = false;
    for (i, c) in s.char_indices() {
        match c {
            '"' => quoted = !quoted,
            '>' if !quoted => return Some(i),
            _ => {}
        }
    }
    None
}

fn get_attr(tag: &str, name: &str) -> Option<String> {
    let needle = format!("{}=\"", name);
    let (i, _) = tag.match_indices(&needle).find(|(i, _)| tag[..*i].ends_with(char::is_whitespace))?;
    let rest = &tag[i + needle.len()..];
    rest.find('"').map(|e| rest[..e].to_string())
}

fn block<'a>(s: &'a str, start: usize, close: &str) -> Result<(&'a str, usize), Fail> {
    match s[start..].find(close) {
        Some(e) => Ok((&s[start..start + e], start + e + close.len())),
        None => fail("SIN_CIERRE", format!("falta {}", close)),
    }
}

fn run_exec(cmd: &str) -> Result<String, Fail> {
    let (shell, flag) = if cfg!(target_os = "windows") { ("powershell", "-Command") } else { ("sh", "-c") };
    let o = Command::new(shell).arg(flag).arg(cmd).output()
        .map_err(|e| ("COMANDO_FALLO", e.to_string()))?;
    let mut s = String::from_utf8_lossy(&o.stdout).to_string();
    s.push_str(&String::from_utf8_lossy(&o.stderr));
    let s = s.trim_end().to_string();
    if !o.status.success() {
        return fail("COMANDO_FALLO", format!("{}: {}", o.status, s));
    }
    Ok(s)
}

fn parse_hex(s: &str) -> Result<Vec<u8>, Fail> {
    s.split_whitespace()
        .map(|p| u8::from_str_radix(p, 16)
            .map_err(|_| ("HEX_INVALIDO", format!("byte invalido: {}", p))))
        .collect()
}

fn read_as(path: &str, binary: bool) -> Result<String, Fail> {
    let bytes = fs::read(path).map_err(|e| {
        let code = if e.kind() == io::ErrorKind::NotFound { "ARCHIVO_NO_EXISTE" } else { "NO_SE_PUDO_LEER" };
        (code, format!("{}: {}", path, e))
    })?;
    if binary {
        return Ok(bytes.iter().map(|b| format!("{:02X}", b)).collect::<Vec<_>>().join(" "));
    }
    String::from_utf8(bytes).map_err(|_| ("NO_ES_TEXTO", format!("{} no es UTF-8, usa modo b", path)))
}

#[derive(PartialEq)]
enum Op { Keep, Replace, Append, New }

fn base_mode(mode: &str) -> String {
    mode.to_lowercase().replacen('b', "", 1).replacen('t', "", 1)
}

fn do_file(mode: &str, path: &str, content: &str) -> Result<String, Fail> {
    let binary = mode.to_lowercase().contains('b');
    // (leer antes, escritura, leer despues)
    let (before, mut op, after) = match base_mode(mode).as_str() {
        "r" => (true, Op::Keep, false),
        "w" => (false, Op::Replace, false),
        "a" => (false, Op::Append, false),
        "x" => (false, Op::New, false),
        "r+" | "rw" => (true, Op::Replace, false),
        "ra" => (true, Op::Append, false),
        "w+" => (false, Op::Replace, true),
        "a+" => (false, Op::Append, true),
        "x+" => (false, Op::New, true),
        _ => return fail("MODO_NO_SOPORTADO", format!("modo {} no soportado", mode)),
    };
    // r+ y rw sin contenido solo leen: nunca vacian el archivo
    if before && op == Op::Replace && content.trim().is_empty() {
        op = Op::Keep;
    }
    // se valida el contenido antes de tocar el disco
    let data = if op == Op::Keep {
        Vec::new()
    } else if binary {
        parse_hex(content)?
    } else if op == Op::Append {
        content.as_bytes().to_vec()
    } else {
        content.trim_matches(|c| c == '\r' || c == '\n' || c == ' ').as_bytes().to_vec()
    };
    let old = if before { read_as(path, binary)? } else { String::new() };
    let written = match op {
        Op::Keep => Ok(()),
        Op::Replace => fs::write(path, &data),
        Op::Append => OpenOptions::new().append(true).create(true).open(path)
            .and_then(|mut f| f.write_all(&data)),
        Op::New => OpenOptions::new().write(true).create_new(true).open(path)
            .and_then(|mut f| f.write_all(&data)),
    };
    written.map_err(|e| {
        let code = if e.kind() == io::ErrorKind::AlreadyExists { "ARCHIVO_YA_EXISTE" } else { "NO_SE_PUDO_ESCRIBIR" };
        (code, format!("{}: {}", path, e))
    })?;
    if after { read_as(path, binary) } else { Ok(old) }
}

fn apply_part(content: &str, part: &str) -> Result<String, Fail> {
    let lines: Vec<&str> = content.lines().collect();
    let len = lines.len() as i64;
    let index = |s: &str, default: i64| -> Result<usize, Fail> {
        let s = s.trim();
        if s.is_empty() { return Ok(default as usize); }
        let x: i64 = s.parse().map_err(|_| ("PART_INVALIDO", format!("no es entero: {}", s)))?;
        Ok(if x < 0 { len.saturating_add(x).max(0) } else { x.min(len) } as usize)
    };
    let (a, b) = match part.split_once(':') {
        Some(p) => p,
        None => return fail("PART_INVALIDO", "part debe ser inicio:fin"),
    };
    let (start, end) = (index(a, 0)?, index(b, len)?);
    Ok(if start < end { lines[start..end].join("\n") } else { String::new() })
}

/// Ejecuta print, exec o file si `s` empieza con uno: (bytes usados, tipo, salida).
fn run_tag(s: &str, vars: &Vars) -> Result<Option<(usize, &'static str, String)>, Fail> {
    if s.starts_with("<print>") {
        let (inner, used) = block(s, 7, "</print>")?;
        return Ok(Some((used, "print", expand_vars(inner, vars))));
    }
    if s.starts_with("<exec>") {
        let (inner, used) = block(s, 6, "</exec>")?;
        return Ok(Some((used, "exec", run_exec(&expand_vars(inner, vars))?)));
    }
    if !s.starts_with("<file=") {
        return Ok(None);
    }
    let e = match tag_end(s) { Some(e) => e, None => return fail("SIN_CIERRE", "falta > en file") };
    let tag = &s[..e];
    let mode = match tag.strip_prefix("<file=\"").and_then(|r| r.split_once('"')) {
        Some((m, _)) => m,
        None => return fail("FALTA_ATTR", "file necesita modo, ej: <file=\"r\" ...>"),
    };
    let path = expand_vars(&get_attr(tag, "path").unwrap_or_default(), vars);
    if path.is_empty() { return fail("FALTA_ATTR", "file necesita path"); }
    let (content, used) = if base_mode(mode) == "r" {
        let mut used = e + 1;
        let rest = &s[used..];
        let trimmed = rest.trim_start();
        if trimmed.starts_with("</file>") { used += rest.len() - trimmed.len() + 7; }
        (String::new(), used)
    } else {
        let (inner, used) = block(s, e + 1, "</file>")?;
        (expand_vars(inner, vars), used)
    };
    let mut out = do_file(mode, &path, &content)?;
    if let Some(part) = get_attr(tag, "part") {
        out = apply_part(&out, &expand_vars(&part, vars))?;
    }
    Ok(Some((used, "file", out)))
}

/// Los tags se buscan en el texto original: el valor de una variable nunca se ejecuta como tag.
fn capture(mut rest: &str, vars: &Vars) -> Result<String, Fail> {
    let mut out = String::new();
    loop {
        let next = ["<print>", "<exec>", "<file="].iter().filter_map(|t| rest.find(*t)).min();
        let i = match next { Some(i) => i, None => break };
        out.push_str(&expand_vars(&rest[..i], vars));
        rest = &rest[i..];
        if let Some((used, _, result)) = run_tag(rest, vars)? {
            out.push_str(&result);
            rest = &rest[used..];
        }
    }
    out.push_str(&expand_vars(rest, vars));
    Ok(out.trim().to_string())
}

fn run(mut rest: &str) -> Result<(), Fail> {
    let mut vars = Vars::new();
    while !rest.is_empty() {
        if rest.starts_with("<!--") {
            let (_, used) = block(rest, 4, "-->")?;
            rest = &rest[used..];
            continue;
        }
        if rest.starts_with("</") {
            return fail("CIERRE_SIN_APERTURA", "hay un cierre sin apertura");
        }
        if let Some((used, kind, out)) = run_tag(rest, &vars)? {
            if kind == "print" {
                println!("{}", out.trim());
            } else if !out.is_empty() {
                println!("\x1b[33m{}\x1b[0m \x1b[37m{}\x1b[0m", kind, out);
            }
            rest = &rest[used..];
            continue;
        }
        if rest.starts_with("<var>") || rest.strip_prefix("<var").map_or(false, |r| r.starts_with(char::is_whitespace)) {
            let e = match rest.find('>') { Some(e) => e, None => return fail("SIN_CIERRE", "falta > en var") };
            let name = rest[4..e].trim();
            if name.is_empty() || name.contains(|c: char| c.is_whitespace() || c == '=' || c == '"') {
                return fail("FALTA_ATTR", "var necesita un solo nombre");
            }
            let (inner, used) = block(rest, e + 1, "</var>")?;
            let value = capture(inner, &vars)?;
            vars.insert(name.to_string(), value);
            rest = &rest[used..];
            continue;
        }
        if rest.starts_with("<return>") {
            let (inner, _) = block(rest, 8, "</return>")?;
            println!("\x1b[32mreturn\x1b[0m \x1b[34m{{{}}}\x1b[0m", expand_vars(inner, &vars).trim());
            return Ok(());
        }
        if rest.starts_with('<') {
            return fail("TAG_DESCONOCIDO", "solo existen var, print, file, exec, return");
        }
        let n = rest.chars().next().map_or(1, char::len_utf8);
        rest = &rest[n..];
    }
    Ok(())
}

fn report((code, msg): Fail) -> ! {
    eprintln!("\x1b[31merror\x1b[0m \x1b[2;31m{{code={} mensaje={}}}\x1b[0m", code, msg);
    process::exit(1);
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let mut input = match args.iter().position(|a| a == "-e") {
        Some(i) => match args.get(i + 1) {
            Some(code) => code.clone(),
            None => report(("FALTA_ATTR", "-e necesita codigo".to_string())),
        },
        None => String::new(),
    };
    if input.is_empty() {
        if let Err(e) = io::stdin().read_to_string(&mut input) {
            report(("NO_SE_PUDO_LEER", e.to_string()));
        }
    }
    let mut code = input.trim_start_matches('\u{feff}').trim();
    code = code.strip_prefix("<ota>").unwrap_or(code);
    code = code.strip_suffix("</ota>").unwrap_or(code).trim();
    if let Err(e) = run(code) {
        report(e);
    }
}
