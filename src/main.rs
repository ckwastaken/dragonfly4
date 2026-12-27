use std::env;
use std::process::ExitCode;
use compositor;
use compositor::config::Config;
use compositor::run;

fn main() -> ExitCode {
    let cfg = match Config::parse_args(env::args()) {
        Ok(Some(cfg)) => cfg,
        Ok(None) => return ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("error: {err}");
            return ExitCode::FAILURE;
        }
    };

    match run(cfg) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::FAILURE
        }
    }
}