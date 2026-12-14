fn main() {
    if let Err(error) = unsafe {
        sf_extension_worker::serve(std::io::BufReader::new(std::io::stdin()), std::io::stdout())
    } {
        eprintln!("extension host: {error}");
        std::process::exit(1);
    }
}
