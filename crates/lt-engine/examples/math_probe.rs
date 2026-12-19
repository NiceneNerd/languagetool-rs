//! Compare fdlibm_exp/fdlibm_log against Java's StrictMath.
use std::io::BufRead;
fn main() {
    let stdin = std::io::stdin();
    let stdout = std::io::stdout();
    let mut out = stdout.lock();
    let mut line = String::new();
    loop {
        line.clear();
        if stdin.lock().read_line(&mut line).unwrap_or(0) == 0 { break; }
        let x: f64 = line.trim().parse().unwrap();
        let exp = lt_engine::engine::opennlp::fdlibm_exp(x);
        let log = lt_engine::engine::opennlp::fdlibm_log(x);
        use std::io::Write;
        writeln!(out, "{:.17e} {:.17e}", exp, log).unwrap();
    }
}
