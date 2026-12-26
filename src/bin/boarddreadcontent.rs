use std::process::ExitCode;

fn main() -> ExitCode {
    pttbbs_backend::app::boarddreadcontent(std::env::args().skip(1))
}
