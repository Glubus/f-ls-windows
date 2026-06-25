//! Binary entry point.

fn main() {
    if let Err(error) = f_ls_windows::run() {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
