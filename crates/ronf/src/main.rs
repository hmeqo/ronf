use clap::Parser;

fn main() -> std::process::ExitCode {
    match ronf::cli::Cli::parse().execute() {
        Ok(code) => std::process::ExitCode::from(code),
        Err(e) => {
            eprintln!("Error: {e:#}");
            std::process::ExitCode::from(1)
        }
    }
}
