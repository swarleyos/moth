//! The command line tool for addon authors. See `docs/publishing.md`.

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    match moth_lib::addon_tool(&arguments) {
        Ok(text) => println!("{text}"),
        Err(text) => {
            eprintln!("Error: {text}");
            std::process::exit(1);
        }
    }
}
