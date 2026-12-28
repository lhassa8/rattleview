//! `rattle-erase IN.rt OUT.rs`: erases a crate's root and its modules.

use std::path::Path;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [from, to] = args.as_slice() else {
        eprintln!("usage: rattle-erase IN.rt OUT.rs");
        return ExitCode::from(2);
    };
    match rattle_erase::build::erase_tree(Path::new(from), Path::new(to)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}
