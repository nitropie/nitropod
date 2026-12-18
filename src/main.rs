//! Nitropie launch option configurator executable.

use nitropod::run_cli;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut stdout = std::io::stdout().lock();
    let mut stderr = std::io::stderr().lock();
    if let Err(error) = run_cli(&args, &mut stdout, &mut stderr) {
        std::process::exit(error.exit_code());
    }
}
