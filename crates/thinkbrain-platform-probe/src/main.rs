#![forbid(unsafe_code)]

fn main() -> Result<(), String> {
    println!("{}", thinkbrain_platform_probe::run_report()?);
    Ok(())
}
