use clap::Parser;
use many_ai_time::cli::{run, Args};

fn main() -> anyhow::Result<()> {
    run(Args::parse())
}
