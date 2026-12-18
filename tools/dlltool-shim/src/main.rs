//! Minimal `dlltool` replacement for Rust's windows-gnu toolchain.
//!
//! rustc calls `dlltool` to build import libraries for crates that link with
//! `raw-dylib` (all recent `windows` / `windows-sys` crates). GNU dlltool
//! needs an assembler (`as.exe`) that rustup's minimal GNU toolchain does not
//! ship. This shim writes the import library directly with `ar_archive_writer`
//! (the same writer rustc uses for its non-LLVM backends), so no assembler is
//! needed.
//!
//! Supports the arguments rustc passes:
//!   -d <file.def> -D <dll name> -l <output lib> -m <machine> [-f <asflags>]
//!   [--no-leading-underscore] [--temp-prefix <prefix>] [-k]
//!
//! Install: `cargo install --path tools/dlltool-shim` (puts dlltool.exe in
//! ~/.cargo/bin). Remove: `cargo uninstall dlltool-shim`.

use std::fs::File;
use std::io::BufWriter;
use std::process::ExitCode;

use ar_archive_writer::{COFFShortExport, MachineTypes, write_import_library};

#[derive(Debug, Default, PartialEq)]
struct Args {
    def: Option<String>,
    dll_name: Option<String>,
    output: Option<String>,
    machine: Option<String>,
}

fn parse_args(argv: &[String]) -> Result<Args, String> {
    let mut a = Args::default();
    let mut it = argv.iter();
    while let Some(arg) = it.next() {
        let mut value = |name: &str| it.next().cloned().ok_or(format!("{name} needs a value"));
        match arg.as_str() {
            "-d" | "--input-def" => a.def = Some(value(arg)?),
            "-D" | "--dllname" => a.dll_name = Some(value(arg)?),
            "-l" | "--output-lib" => a.output = Some(value(arg)?),
            "-m" | "--machine" => a.machine = Some(value(arg)?),
            // Assembler-related options: no assembler is used, so ignore them.
            "-f" | "--as-flags" | "-S" | "--as" | "--temp-prefix" => {
                value(arg)?;
            }
            "--no-leading-underscore" | "-k" | "--kill-at" | "--64" => {}
            s if s.starts_with("--input-def=") => a.def = Some(s[12..].into()),
            s if s.starts_with("--dllname=") => a.dll_name = Some(s[10..].into()),
            s if s.starts_with("--output-lib=") => a.output = Some(s[13..].into()),
            s if s.starts_with("--machine=") => a.machine = Some(s[10..].into()),
            s if s.starts_with("--temp-prefix=") || s.starts_with("--as-flags=") => {}
            "--version" | "-V" => {
                println!("dlltool-shim {} (ar_archive_writer)", env!("CARGO_PKG_VERSION"));
                std::process::exit(0);
            }
            other => eprintln!("dlltool-shim: ignoring unsupported option '{other}'"),
        }
    }
    Ok(a)
}

fn machine(m: Option<&str>) -> Result<MachineTypes, String> {
    match m.unwrap_or("i386:x86-64") {
        "i386:x86-64" | "x86-64" | "x86_64" | "amd64" => Ok(MachineTypes::AMD64),
        "i386" | "i686" => Ok(MachineTypes::I386),
        "arm64" | "aarch64" => Ok(MachineTypes::ARM64),
        "arm" | "armnt" => Ok(MachineTypes::ARMNT),
        other => Err(format!("unsupported machine '{other}'")),
    }
}

/// Parse a module-definition (.def) file: optional `LIBRARY name`, then
/// `EXPORTS` followed by one export per line:
/// `name[=internal] [@ordinal [NONAME]] [DATA] [PRIVATE] [CONSTANT] [== import_name]`.
fn parse_def(text: &str) -> Result<(Option<String>, Vec<COFFShortExport>), String> {
    let mut library = None;
    let mut exports = Vec::new();
    let mut in_exports = false;
    for raw in text.lines() {
        let line = raw.split(';').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let mut words = line.split_whitespace().peekable();
        let first = words.next().unwrap();
        // Directives are upper-case and case-sensitive, so exports such as
        // kernel32's `HeapSize` are not mistaken for `HEAPSIZE`.
        match first {
            "LIBRARY" | "NAME" => {
                library = words.next().map(|w| w.trim_matches('"').to_string());
                in_exports = false;
                continue;
            }
            "EXPORTS" => {
                in_exports = true;
                continue;
            }
            "HEAPSIZE" | "STACKSIZE" | "VERSION" | "SECTIONS" | "DESCRIPTION" => {
                in_exports = false;
                continue;
            }
            _ => {}
        }
        if !in_exports {
            return Err(format!("unexpected line outside EXPORTS: '{line}'"));
        }

        let mut e = COFFShortExport {
            name: String::new(),
            ext_name: None,
            symbol_name: None,
            import_name: None,
            export_as: None,
            ordinal: 0,
            noname: false,
            data: false,
            private: false,
            constant: false,
        };
        let first = first.trim_matches('"');
        match first.split_once('=') {
            Some((ext, internal)) if !internal.is_empty() => {
                e.ext_name = Some(ext.to_string());
                e.name = internal.to_string();
            }
            _ => e.name = first.to_string(),
        }
        while let Some(w) = words.next() {
            match w.to_ascii_uppercase().as_str() {
                "NONAME" => e.noname = true,
                "DATA" => e.data = true,
                "PRIVATE" => e.private = true,
                "CONSTANT" => e.constant = true,
                "==" => e.import_name = words.next().map(|s| s.trim_matches('"').to_string()),
                "EXPORTAS" => e.export_as = words.next().map(|s| s.trim_matches('"').to_string()),
                _ if w.starts_with('@') => {
                    let n = if w.len() > 1 { &w[1..] } else { words.next().unwrap_or("") };
                    e.ordinal = n.parse().map_err(|_| format!("bad ordinal in '{line}'"))?;
                }
                _ => return Err(format!("unsupported token '{w}' in '{line}'")),
            }
        }
        exports.push(e);
    }
    Ok((library, exports))
}

fn run() -> Result<(), String> {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let args = parse_args(&argv)?;
    let def_path = args.def.ok_or("missing -d <file.def>")?;
    let output = args.output.ok_or("missing -l <output library>")?;
    let text = std::fs::read_to_string(&def_path).map_err(|e| format!("reading {def_path}: {e}"))?;
    let (library, exports) = parse_def(&text)?;
    let dll_name = args.dll_name.or(library).ok_or("missing -D <dll name> (and no LIBRARY line)")?;
    let machine = machine(args.machine.as_deref())?;

    let file = File::create(&output).map_err(|e| format!("creating {output}: {e}"))?;
    let mut w = BufWriter::new(file);
    write_import_library(&mut w, &dll_name, &exports, machine, true, false, &[])
        .map_err(|e| format!("writing {output}: {e}"))?;
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("dlltool-shim: {e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn parses_rustc_arguments() {
        let a = parse_args(&s(&[
            "-d", "k.def", "-D", "kernel32.dll", "-l", "k.lib", "-m", "i386:x86-64", "-f", "--64",
            "--no-leading-underscore", "--temp-prefix", "kernel32.dll",
        ]))
        .unwrap();
        assert_eq!(a.def.as_deref(), Some("k.def"));
        assert_eq!(a.dll_name.as_deref(), Some("kernel32.dll"));
        assert_eq!(a.output.as_deref(), Some("k.lib"));
        assert_eq!(machine(a.machine.as_deref()).unwrap(), MachineTypes::AMD64);
    }

    #[test]
    fn parses_rustc_def_files() {
        let (lib, ex) =
            parse_def("EXPORTS\nGetTickCount\nOrdinalOnly @12 NONAME\n  DataSym DATA\n").unwrap();
        assert_eq!(lib, None);
        assert_eq!(ex.len(), 3);
        assert_eq!(ex[0].name, "GetTickCount");
        assert_eq!((ex[1].ordinal, ex[1].noname), (12, true));
        assert!(ex[2].data);
    }

    #[test]
    fn parses_library_and_renames() {
        let (lib, ex) =
            parse_def("LIBRARY \"user32.dll\"\nEXPORTS\n  ext=internal\n  foo == bar ; comment\n")
                .unwrap();
        assert_eq!(lib.as_deref(), Some("user32.dll"));
        assert_eq!(ex[0].name, "internal");
        assert_eq!(ex[0].ext_name.as_deref(), Some("ext"));
        assert_eq!(ex[1].import_name.as_deref(), Some("bar"));
    }

    #[test]
    fn exports_named_like_directives_are_exports() {
        let (_, ex) = parse_def("EXPORTS\nHeapSize\nHeapSummary\nVersion\nName\n").unwrap();
        let names: Vec<_> = ex.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["HeapSize", "HeapSummary", "Version", "Name"]);
    }

    #[test]
    fn writes_an_ar_archive() {
        let (_, ex) = parse_def("EXPORTS\nGetTickCount\nSleep\n").unwrap();
        let mut buf = std::io::Cursor::new(Vec::new());
        write_import_library(&mut buf, "kernel32.dll", &ex, MachineTypes::AMD64, true, false, &[]).unwrap();
        let bytes = buf.into_inner();
        assert!(bytes.starts_with(b"!<arch>\n"));
        let has = |needle: &[u8]| bytes.windows(needle.len()).any(|w| w == needle);
        assert!(has(b"__imp_GetTickCount"));
        assert!(has(b"Sleep"));
    }
}
