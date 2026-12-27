mod files;
mod mcp;
mod terminal;
mod ui;
use std::{env, io, path::PathBuf};

fn main() {
    if let Err(e) = run() {
        eprintln!("Helium Mint: {e}");
        std::process::exit(1);
    }
}

fn run() -> io::Result<()> {
    let mut args = env::args_os().skip(1).peekable();
    let first = args
        .peek()
        .and_then(|a| a.to_str())
        .unwrap_or_default()
        .to_owned();
    match first.as_str() {
        "--help" | "-h" => {
            println!("Helium Mint {}\n  heliummint [project] [files…]\n  heliummint --mcp [project]    MCP stdio\n  heliummint --context [project]    active editor JSON",env!("CARGO_PKG_VERSION"));
            return Ok(());
        }
        "--version" | "-V" => {
            println!("Helium Mint {}", env!("CARGO_PKG_VERSION"));
            return Ok(());
        }
        "--mcp" | "--context" => {
            args.next();
            let root = PathBuf::from(args.next().unwrap_or_else(|| ".".into())).canonicalize()?;
            return mcp::stdio(&root, first == "--context");
        }
        "--" => {
            args.next();
        }
        _ => {}
    }
    let mut paths: Vec<PathBuf> = args.map(PathBuf::from).collect();
    let root = match paths.first() {
        Some(p) if p.is_dir() => paths.remove(0).canonicalize()?,
        Some(p) => p.canonicalize()?.parent().unwrap().to_path_buf(),
        None => env::current_dir()?.canonicalize()?,
    };
    gtk::glib::set_prgname(Some("heliummint"));
    gtk::glib::set_application_name("Helium Mint");
    gtk::init()
        .map_err(|e| io::Error::other(format!("{e}. Запустите в графическом сеансе Linux.")))?;
    ui::launch(root, paths);
    Ok(())
}
