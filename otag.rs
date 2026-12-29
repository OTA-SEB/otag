use std::collections::HashMap;
use std::env;
use std::fs;
use std::process::Command;
use std::io::{self, Read};

fn error(code: &str, msg: &str) {
    println!("\x1b[31merror\x1b[0m \x1b[2;31m{{code={} mensaje={}}}\x1b[0m", code, msg);
}

fn get_attr(tag: &str, name: &str) -> String {
    let needle = format!("{}=\"", name);
    if let Some(start) = tag.find(&needle) {
        let rest = &tag[start + needle.len()..];
        if let Some(end) = rest.find('"') {
            return rest[..end].to_string();
        }
    }
    String::new()
}

fn expand_vars(text: &str, vars: &HashMap<String, String>) -> String {
    let mut out = text.to_string();
    let mut keys: Vec<&String> = vars.keys().collect();
    keys.sort_by(|a, b| b.len().cmp(&a.len()));
    for k in keys {
        let v = &vars[k];
        out = out.replace(&format!("<${}>", k), v);
    }
    out
}

fn run_exec(cmd: &str) -> String {
    let output = if cfg!(target_os = "windows") {
        Command::new("powershell").arg("-Command").arg(cmd).output()
    } else {
        Command::new("sh").arg("-c").arg(cmd).output()
    };

    if let Ok(o) = output {
        let mut s = String::from_utf8_lossy(&o.stdout).to_string();
        s.push_str(&String::from_utf8_lossy(&o.stderr));
        return s.trim_end().to_string();
    }
    String::new()
}

fn read_file(path: &str) -> String { fs::read_to_string(path).unwrap_or_default() }

fn parse_hex(s: &str) -> Option<Vec<u8>> {
    let t = s.trim();
    if t.is_empty() { return Some(Vec::new()); }
    let mut out = Vec::new();
    for part in t.split_whitespace() {
        let b = u8::from_str_radix(part, 16).ok()?;
        out.push(b);
    }
    Some(out)
}

fn bytes_to_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{:02X}", b)).collect::<Vec<_>>().join(" ")
}

fn read_file_bytes(path: &str) -> Vec<u8> { fs::read(path).unwrap_or_default() }

fn parse_part_int(s: &str) -> Option<Option<i64>> {
    if s.is_empty() { return Some(None); }
    if let Ok(v) = s.parse::<i64>() { return Some(Some(v)); }
    None
}

fn apply_part(content: &str, part: &str) -> Result<String, String> {
    let parts: Vec<&str> = part.split(':').collect();
    if parts.len() != 2 { return Err(format!("part debe ser inicio:fin como 0:100, recibi {}", part)); }
    let a = parts[0].trim();
    let b = parts[1].trim();
    if !a.is_empty() && a.parse::<i64>().is_err() { return Err(format!("part invalido {}, inicio debe ser entero o vacio", part)); }
    if !b.is_empty() && b.parse::<i64>().is_err() { return Err(format!("part invalido {}, fin debe ser entero o vacio", part)); }
    let lines: Vec<&str> = content.lines().collect();
    let len = lines.len() as i64;
    let resolve = |v: Option<i64>, def: i64| -> i64 {
        match v { None => def, Some(x) => if x < 0 { (len + x).max(0) } else { x.min(len) } }
    };
    let start = resolve(parse_part_int(a).unwrap(), 0);
    let end = resolve(parse_part_int(b).unwrap(), len);
    if start >= end { return Ok(String::new()); }
    Ok(lines[start as usize..end as usize].join("\n"))
}

fn do_file(mode: &str, path: &str, content: Option<&str>) -> String {
    let content = content.unwrap_or("");
    let clean = content.trim_matches(|c| c == '\r' || c == '\n' || c == ' ');
    let mode_low = mode.to_lowercase();
    let is_binary = mode_low.contains('b');
    let base = mode_low.replace("b", "").replace("t", "");
    let write_text = |c: &str| fs::write(path, c);
    let write_bytes = |b: &[u8]| fs::write(path, b);
    if base == "r" {
        if !std::path::Path::new(path).exists() { error("ARCHIVO_NO_EXISTE", &format!("el archivo {} no existe", path)); return String::new(); }
        if is_binary { return bytes_to_hex(&read_file_bytes(path)); }
        return read_file(path);
    }
    if base == "w" {
        if is_binary {
            let bytes = match parse_hex(clean) { Some(b) => b, None => { error("HEX_INVALIDO", &format!("contenido binario invalido en {}: usa hex espacio hex, ej: FF 00 A1", path)); return String::new(); } };
            if let Err(e) = write_bytes(&bytes) { error("NO_SE_PUDO_ESCRIBIR", &format!("no se pudo escribir {}: {}", path, e)); }
            return String::new();
        }
        if let Err(e) = write_text(clean) { error("NO_SE_PUDO_ESCRIBIR", &format!("no se pudo escribir {}: {}", path, e)); return String::new(); }
        return String::new();
    }
    if base == "a" {
        if is_binary {
            let mut old = read_file_bytes(path);
            let add = match parse_hex(content) { Some(b) => b, None => { error("HEX_INVALIDO", &format!("contenido binario invalido en {}: usa hex espacio hex, ej: FF 00 A1", path)); return String::new(); } };
            old.extend(add);
            if let Err(e) = write_bytes(&old) { error("NO_SE_PUDO_ESCRIBIR", &format!("no se pudo escribir {}: {}", path, e)); }
            return String::new();
        }
        let mut old = read_file(path);
        old.push_str(content);
        if let Err(e) = write_text(&old) { error("NO_SE_PUDO_ESCRIBIR", &format!("no se pudo escribir {}: {}", path, e)); return String::new(); }
        return String::new();
    }
    if base == "x" {
        if std::path::Path::new(path).exists() { error("ARCHIVO_YA_EXISTE", &format!("el archivo {} ya existe, x no lo sobreescribe", path)); return String::new(); }
        if is_binary { let bytes = match parse_hex(clean) { Some(b) => b, None => { error("HEX_INVALIDO", &format!("contenido binario invalido en {}: usa hex espacio hex, ej: FF 00 A1", path)); return String::new(); } }; let _ = write_bytes(&bytes); } else { let _ = write_text(clean); }
        return String::new();
    }
    if base.starts_with('r') && base.len() == 2 {
        if !std::path::Path::new(path).exists() { error("ARCHIVO_NO_EXISTE", &format!("el archivo {} no existe", path)); return String::new(); }
        let old_str = if is_binary { bytes_to_hex(&read_file_bytes(path)) } else { read_file(path) };
        let old_bytes = if is_binary { read_file_bytes(path) } else { Vec::new() };
        let second = base.chars().nth(1).unwrap();
        match second {
            'w' => { if is_binary { if let Some(b) = parse_hex(clean) { let _ = write_bytes(&b); } else { error("HEX_INVALIDO", "usa hex espacio hex, ej: FF 00 A1"); } } else { let _ = write_text(clean); } }
            'a' => { if is_binary { let mut o = old_bytes; if let Some(b) = parse_hex(content) { o.extend(b); let _ = write_bytes(&o); } else { error("HEX_INVALIDO", "usa hex espacio hex, ej: FF 00 A1"); } } else { let mut o = old_str.clone(); o.push_str(content); let _ = write_text(&o); } }
            'x' => { error("ARCHIVO_YA_EXISTE", &format!("el archivo {} ya existe", path)); }
            '+' => { if is_binary { if let Some(b) = parse_hex(clean) { let _ = write_bytes(&b); } } else { let _ = write_text(clean); } }
            _ => { error("MODO_NO_SOPORTADO", &format!("modo {} no soportado", mode)); }
        }
        return old_str;
    }
    if base.ends_with('+') && base.len() == 2 {
        let first = base.chars().next().unwrap();
        match first {
            'w' => { if is_binary { if let Some(b) = parse_hex(clean) { let _ = write_bytes(&b); } else { error("HEX_INVALIDO", "usa hex espacio hex, ej: FF 00 A1"); } } else { let _ = write_text(clean); } }
            'a' => { if is_binary { let mut old = read_file_bytes(path); if let Some(b) = parse_hex(content) { old.extend(b); let _ = write_bytes(&old); } } else { let mut old = read_file(path); old.push_str(content); let _ = write_text(&old); } }
            'x' => { if std::path::Path::new(path).exists() { error("ARCHIVO_YA_EXISTE", &format!("el archivo {} ya existe", path)); } else { if is_binary { if let Some(b) = parse_hex(clean) { let _ = write_bytes(&b); } } else { let _ = write_text(clean); } } }
            'r' => { if is_binary { if let Some(b) = parse_hex(clean) { let _ = write_bytes(&b); } } else { let _ = write_text(clean); } }
            _ => { error("MODO_NO_SOPORTADO", &format!("modo {} no soportado", mode)); }
        }
        if is_binary { return bytes_to_hex(&read_file_bytes(path)); }
        return read_file(path);
    }
    error("MODO_NO_SOPORTADO", &format!("modo {} no soportado", mode));
    String::new()
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let mut input = String::new();
    for i in 0..args.len() { if args[i] == "-e" && i + 1 < args.len() { input = args[i + 1].clone(); } }
    if input.is_empty() { let _ = io::stdin().read_to_string(&mut input); }
    input = input.trim_start_matches('\u{feff}').to_string();
    if input.is_empty() { return; }
    input = input.trim().to_string();
    if input.starts_with("<ota>") { input = input[5..].to_string(); }
    if input.trim_end().ends_with("</ota>") { let trimmed = input.trim_end(); input = trimmed[..trimmed.len() - 6].to_string(); }
    input = input.trim().to_string();
    if input.is_empty() { return; }
    let mut vars: HashMap<String, String> = HashMap::new();
    let mut pos = 0;
    while pos < input.len() {
        if input[pos..].starts_with("<!--") {
            if let Some(end) = input[pos..].find("-->") { pos = pos + end + 3; continue; } else { error("SIN_CIERRE", "abriste <!-- pero no cerraste -->"); break; }
        }
        if input[pos..].starts_with("</") {
            let mut nombre = String::new();
            for c in input[pos+2..].chars() { if c == '>' { break; } nombre.push(c); }
            error("CIERRE_SIN_APERTURA", &format!("encontre </{}> sin haber abierto <{}>", nombre, nombre));
            break;
        }
        if input[pos..].starts_with("<") {
            let conocidos = ["<var ", "<var>", "<print>", "<file=", "<exec>", "<return>"];
            let es_conocido = conocidos.iter().any(|t| input[pos..].starts_with(t));
            if !es_conocido {
                let mut nombre = String::new();
                for c in input[pos+1..].chars() { if c == '>' || c == ' ' || c == '=' { break; } nombre.push(c); }
                error("TAG_DESCONOCIDO", &format!("tag <{}> no existe. Solo existen var, print, file, exec, return", nombre));
                break;
            }
        }
        if input[pos..].starts_with("<var ") || input[pos..].starts_with("<var>") {
            if let Some(tag_end) = input[pos..].find('>') {
                let tag = &input[pos..pos + tag_end];
                let name = tag.trim_start_matches("<var").trim().to_string();
                if name.is_empty() { error("FALTA_ATTR", "var necesita nombre. Ejemplo <var waos>..."); break; }
                if name.contains(' ') || name.contains('=') || name.contains('"') { error("FALTA_ATTR", "var necesita un solo nombre. Ejemplo <var waos>..."); break; }
                let content_start = pos + tag_end + 1;
                if let Some(e) = input[content_start..].find("</var>") {
                    let inner = &input[content_start..content_start + e];
                    let inner_expanded = expand_vars(inner, &vars);
                    let mut captured = String::new();
                    if inner_expanded.contains("<print>") {
                        if let Some(s) = inner_expanded.find("<print>") {
                            if let Some(e2) = inner_expanded[s..].find("</print>") {
                                captured = inner_expanded[s + 7..s + e2].trim().to_string();
                            } else { error("SIN_CIERRE", "abriste <print> dentro de var pero no cerraste </print>"); break; }
                        }
                    } else if inner_expanded.contains("<file=") {
                        if let Some(fpos) = inner_expanded.find("<file=") {
                            if let Some(ftag_end) = inner_expanded[fpos..].find('>') {
                                let ftag = &inner_expanded[fpos..fpos + ftag_end];
                                let fmode = if let Some(s) = ftag.find("=\"") { let r = &ftag[s + 2..]; r[..r.find('"').unwrap_or(0)].to_string() } else { String::new() };
                                if fmode.is_empty() { error("FALTA_ATTR", "file dentro de var necesita modo. Ejemplo <file=\"r\" path=\"...\">"); break; }
                                let fpath = expand_vars(&get_attr(ftag, "path"), &vars);
                                let fpart = expand_vars(&get_attr(ftag, "part"), &vars);
                                if fpath.is_empty() { error("FALTA_ATTR", "file necesita path=... Ejemplo <file=\"r\" path=\"webi.html\">"); break; }
                                let fmode_low = fmode.to_lowercase();
                                let is_read_only = fmode_low.replace("b","").replace("t","") == "r";
                                if is_read_only {
                                    captured = do_file(&fmode_low, &fpath, None);
                                    if !fpart.is_empty() {
                                        match apply_part(&captured, &fpart) {
                                            Ok(v) => captured = v,
                                            Err(m) => { error("PART_INVALIDO", &m); break; }
                                        }
                                    }
                                } else {
                                    if let Some(fe) = inner_expanded[fpos..].find("</file>") {
                                        let content_start_file = fpos + ftag_end + 1;
                                        let file_content = &inner_expanded[content_start_file..fpos + fe];
                                        captured = do_file(&fmode_low, &fpath, Some(file_content));
                                    } else { error("SIN_CIERRE", "abriste <file> dentro de var pero no cerraste </file>"); break; }
                                }
                            } else { error("SIN_CIERRE", "abriste <file> dentro de var pero no cerraste >"); break; }
                        }
                    } else if inner_expanded.contains("<exec>") {
                        if let Some(s) = inner_expanded.find("<exec>") {
                            if let Some(e2) = inner_expanded[s..].find("</exec>") {
                                let cmd = &inner_expanded[s + 6..s + e2];
                                captured = run_exec(cmd);
                            } else { error("SIN_CIERRE", "abriste <exec> dentro de var pero no cerraste </exec>"); break; }
                        }
                    } else {
                        captured = inner_expanded.trim().to_string();
                    }
                    vars.insert(name, captured);
                    pos = content_start + e + 6;
                    continue;
                } else { error("SIN_CIERRE", "abriste <var> pero no cerraste </var>"); break; }
            } else { error("SIN_CIERRE", "abriste <var> pero no cerraste >"); break; }
        }
        if input[pos..].starts_with("<print>") {
            if let Some(e) = input[pos..].find("</print>") {
                let inner = &input[pos + 7..pos + e];
                let out = expand_vars(inner, &vars);
                println!("{}", out.trim());
                pos = pos + e + 8;
                continue;
            } else { error("SIN_CIERRE", "abriste <print> pero no cerraste </print>"); break; }
        }
        if input[pos..].starts_with("<file=") {
            if let Some(tag_end) = input[pos..].find('>') {
                let ftag = &input[pos..pos + tag_end];
                let fmode = if let Some(s) = ftag.find("=\"") { let r = &ftag[s + 2..]; r[..r.find('"').unwrap_or(0)].to_string() } else { String::new() };
                let fpath = expand_vars(&get_attr(ftag, "path"), &vars);
                let fpart = expand_vars(&get_attr(ftag, "part"), &vars);
                let fmode_low = fmode.to_lowercase();
                let is_read_only = fmode_low.replace("b","").replace("t","") == "r";
                if is_read_only {
                    let mut out = do_file(&fmode_low, &fpath, None);
                    if !fpart.is_empty() {
                        match apply_part(&out, &fpart) { Ok(v) => out = v, Err(m) => { error("PART_INVALIDO", &m); break; } }
                    }
                    if !out.is_empty() { println!("\x1b[33mfile\x1b[0m \x1b[37m{}\x1b[0m", out); }
                    pos = pos + tag_end + 1;
                    if input[pos..].starts_with("</file>") { pos += 7; }
                    continue;
                } else {
                    if let Some(fe) = input[pos..].find("</file>") {
                        let content = &input[pos + tag_end + 1..pos + fe];
                        let expanded = expand_vars(content, &vars);
                        let _ = do_file(&fmode_low, &fpath, Some(&expanded));
                        pos = pos + fe + 7;
                        continue;
                    } else { error("SIN_CIERRE", "abriste <file> pero no cerraste </file>"); break; }
                }
            } else { error("SIN_CIERRE", "abriste <file> pero no cerraste >"); break; }
        }
        if input[pos..].starts_with("<exec>") {
            if let Some(e) = input[pos..].find("</exec>") {
                let cmd = &input[pos + 6..pos + e];
                let expanded = expand_vars(cmd, &vars);
                let out = run_exec(&expanded);
                if !out.is_empty() { println!("\x1b[33mexec\x1b[0m \x1b[37m{}\x1b[0m", out); }
                pos = pos + e + 7;
                continue;
            } else { error("SIN_CIERRE", "abriste <exec> pero no cerraste </exec>"); break; }
        }
        if input[pos..].starts_with("<return>") {
            if let Some(e) = input[pos..].find("</return>") {
                let inner = &input[pos + 8..pos + e];
                let out = expand_vars(inner, &vars);
                println!("\x1b[32mreturn\x1b[0m \x1b[34m{{{}}}\x1b[0m", out.trim());
                break;
            } else { error("SIN_CIERRE", "abriste <return> pero no cerraste </return>"); break; }
        }
        pos += 1;
    }
}
