//! Only invoked from an explicit check in a private temporary workspace.
use std::{fs::OpenOptions, io::Write, path::Path};
fn main() {
    assert!(Path::new("workspace-kit.json").is_file());
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args == ["hello ; $world"] {
        std::fs::write("called", b"yes").unwrap();
        return;
    }
    if args == ["fixture-failure"] {
        eprintln!("fixture diagnostic");
        std::process::exit(23);
    }
    println!("{}", args.len());
    for arg in args {
        println!("{arg}")
    }
    eprintln!("diagnostic");
    writeln!(
        OpenOptions::new()
            .create(true)
            .append(true)
            .open("calls")
            .unwrap(),
        "called"
    )
    .unwrap();
    std::process::exit(23)
}
