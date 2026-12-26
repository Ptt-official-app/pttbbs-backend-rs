use std::process::ExitCode;

fn main() -> ExitCode {
    pttbbs_backend::app::mandloadmanarticles(std::env::args().skip(1))
}
