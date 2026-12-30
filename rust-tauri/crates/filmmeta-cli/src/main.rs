use filmmeta_core::{catalog, read_photo, write_photo, WriteOptions, WritePatch, VERSION};
use std::{env, path::PathBuf, process::ExitCode};

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() || args[0] == "--help" {
        println!("FilmMeta {VERSION}\nfilmmeta-cli read <photo> [...]\nfilmmeta-cli write --patch patch.json [--standard-exif] [--analog-exif] <photo> [...]\nfilmmeta-cli fields\nfilmmeta-cli --version");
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
    if args[0] == "write" { return write(&args[1..]); }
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

fn write(args:&[String])->ExitCode {
    let mut opt=WriteOptions::default();let mut patch=None;let mut paths=Vec::new();let mut i=0;let mut options=true;
    while i<args.len() {
        match args[i].as_str() {
            "--" if options=>options=false,
            "--standard-exif" if options=>opt.standard_exif=true,
            "--analog-exif" if options=>opt.analog_exif=true,
            "--patch" if options=>{
                i+=1;if patch.is_some()||i>=args.len(){eprintln!("Specify exactly one --patch JSON file");return ExitCode::from(2);}
                let parsed=std::fs::read(&args[i]).map_err(|e|e.to_string()).and_then(|b|serde_json::from_slice::<WritePatch>(&b).map_err(|e|e.to_string()));
                match parsed{Ok(p)=>patch=Some(p),Err(e)=>{eprintln!("Invalid patch: {e}");return ExitCode::from(2);}}
            },
            a if options&&a.starts_with('-')=>{eprintln!("Unknown option: {a}");return ExitCode::from(2);},
            path=>paths.push(path),
        }
        i+=1;
    }
    let Some(patch)=patch else{eprintln!("Missing --patch patch.json");return ExitCode::from(2);};
    if paths.is_empty(){eprintln!("No files specified");return ExitCode::from(2);}
    let mut files=Vec::new();let mut errors=Vec::new();
    for path in paths {
        match write_photo(&PathBuf::from(path),&patch,opt){
            Ok(r)=>files.push(r),Err(error)=>errors.push(serde_json::json!({"path":path,"error":error})),
        }
    }
    let failed=!errors.is_empty();
    println!("{}",serde_json::to_string_pretty(&serde_json::json!({"schemaVersion":1,"version":VERSION,"files":files,"errors":errors})).unwrap());
    ExitCode::from(u8::from(failed))
}
