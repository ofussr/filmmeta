use filmmeta_core::{catalog, read_photo, VERSION};
use std::{env, path::PathBuf, process::ExitCode};

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() || args[0] == "--help" {
        println!("FilmMeta {VERSION}\nfilmmeta-cli read <photo> [...]\nfilmmeta-cli fields\nfilmmeta-cli --version");
        return ExitCode::SUCCESS;
    }
    if args.as_slice() == ["--version"] {
        println!("{VERSION}");
        return ExitCode::SUCCESS;
    }
    if args.as_slice() == ["fields"] {
        println!("{}", serde_json::to_string_pretty(catalog()).unwrap());
        return ExitCode::SUCCESS;
    }
    if args[0] != "read" || args.len() < 2 {
        eprintln!("Use: filmmeta-cli read <photo> [...]");
        return ExitCode::from(2);
    }
    let mut files = Vec::new();
    let mut errors = Vec::new();
    for input in args.iter().skip(1) {
        let path = PathBuf::from(input);
        match read_photo(&path) {
            Ok(file) => files.push(file),
            Err(error) => errors.push(serde_json::json!({"path": input, "error": error})),
        }
    }
    let failed = !errors.is_empty();
    println!("{}", serde_json::to_string_pretty(&serde_json::json!({
        "schemaVersion": 1, "version": VERSION, "files": files, "errors": errors
    })).unwrap());
    ExitCode::from(u8::from(failed))
}
