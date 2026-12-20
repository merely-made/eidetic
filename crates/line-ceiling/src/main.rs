use std::process::ExitCode;

fn main() -> ExitCode {
    line_ceiling::run(std::env::args().skip(1).collect())
}
