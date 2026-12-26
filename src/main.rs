use std::process::ExitCode;

fn main() -> ExitCode {
    pttbbs_backend::app::pttbbs_backend(std::env::args().skip(1))
}
