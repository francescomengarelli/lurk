mod browser;
mod cli;
mod commands;
mod config;
mod context;
#[cfg(test)]
mod fake;
mod format;
mod model;
mod pace;
mod reddit;
mod target;

use anyhow::Result;
use clap::Parser;
use cli::{Cli, Commands};
use context::Context;
use jiff::Timestamp;

fn main() {
    if let Err(e) = real_main(Cli::parse()) {
        if e.chain().any(|e| e.is::<reddit::Challenge>()) {
            eprintln!("lurk: {}", reddit::Challenge);
            std::process::exit(3);
        }
        eprintln!("lurk: {e:#}");
        std::process::exit(1);
    }
}

fn print(out: &str) {
    println!("{}", out.trim_end_matches('\n'));
}

fn real_main(cli: Cli) -> Result<()> {
    // needs no config: it must work even when the config is broken
    if let Commands::SelfUpgrade = cli.command {
        return commands::self_upgrade::run();
    }
    let ctx = Context::load(cli.config)?;
    let now = Timestamp::now();
    // inputs are checked before the browser opens: bad input never launches one
    match cli.command {
        Commands::Search {
            query,
            sub,
            sort,
            time,
            limit,
            json,
        } => {
            let sub = sub.as_deref().map(target::subreddit).transpose()?;
            let mut b = browser::Browser::open(&ctx, ctx.config.window)?;
            print(&commands::search::run(
                &mut b,
                &query,
                sub.as_deref(),
                sort,
                time,
                limit,
                json,
                now,
            )?);
        }
        Commands::Read {
            target,
            top,
            depth,
            max_chars,
            json,
        } => {
            target::post_id(&target)?;
            let mut b = browser::Browser::open(&ctx, ctx.config.window)?;
            print(&commands::read::run(
                &mut b, &target, top, depth, max_chars, json, now,
            )?);
        }
        Commands::Sub {
            name,
            sort,
            time,
            limit,
            json,
        } => {
            let name = target::subreddit(&name)?;
            let mut b = browser::Browser::open(&ctx, ctx.config.window)?;
            print(&commands::sub::run(
                &mut b, &name, sort, time, limit, json, now,
            )?);
        }
        Commands::Login => commands::login::run(&ctx)?,
        // handled above
        Commands::SelfUpgrade => {}
    }
    Ok(())
}
