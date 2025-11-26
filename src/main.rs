use clap::Parser;
use envman::cli::{App, Cli};

fn main() {
    let cli = Cli::parse();

    let app = match App::new() {
        Ok(app) => app,
        Err(e) => {
            eprintln!("Error: {}", e);
            std::process::exit(1);
        }
    };

    if let Err(e) = app.run(cli.command) {
        eprintln!("Error: {}", e);
        std::process::exit(1);
    }
}