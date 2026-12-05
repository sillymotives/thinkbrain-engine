#![forbid(unsafe_code)]

fn main() -> Result<(), String> {
    println!("{}", thinkbrain_platform_probe::exp1::run_exp1_report()?);
    Ok(())
}
