mod config;
mod fetch;
mod gofile;
mod magiskboot;
mod repack;

use std::path::PathBuf;

use anyhow::{bail, Context, Result};
use tracing_subscriber::EnvFilter;

use crate::config::Config;

const USAGE: &str = "\
b2ak - turn an Android boot.img into an AnyKernel flashable zip

USAGE:
    b2ak <boot.img | url> [-o OUTPUT.zip] [-p PASSWORD]

ARGS:
    <input>              Local boot.img path, a direct http(s) link, or a
                         gofile.io link (https://gofile.io/d/<id>)
    -o, --output <PATH>  Where to write the zip (default: AnyKernel_Flashable.zip)
    -p, --password <PW>  Password for password-protected gofile.io content
    -h, --help           Print this help
    -V, --version        Print the version

ENVIRONMENT:
    ANYKERNEL_REPO       AnyKernel3 repository (default: osm0sis/AnyKernel3)
    ANYKERNEL_BRANCH     Branch to clone (default: master)
    GF_TOKEN             gofile.io account token (optional)
    GF_TIMEOUT           gofile.io timeout in seconds (default: 15)
    GOFILE_WT_SALT       Override the gofile website-token salt (optional)
    WORKSPACE_DIR        Cache dir for magiskboot and temp files (default: .)
    MAGISKBOOT_PATH      Cached magiskboot binary (default: $WORKSPACE_DIR/magiskboot)
    RUST_LOG             trace, debug, info, warn, error (default: info)

Requires git on PATH. magiskboot is downloaded from the latest Magisk APK on
first use; the APK ships Android binaries only, so on Windows pass a working
binary via MAGISKBOOT_PATH.
";

struct Args {
    input: Option<String>,
    output: Option<PathBuf>,
    password: Option<String>,
    help: bool,
    version: bool,
}

impl Args {
    fn parse() -> Result<Self> {
        let mut args = Self {
            input: None,
            output: None,
            password: None,
            help: false,
            version: false,
        };
        let mut items = std::env::args().skip(1);
        while let Some(item) = items.next() {
            match item.as_str() {
                "-h" | "--help" => args.help = true,
                "-V" | "--version" => args.version = true,
                "-o" | "--output" => args.output = value(&mut items, &item)?.into(),
                "-p" | "--password" => args.password = Some(value(&mut items, &item)?),
                other if other.starts_with('-') => bail!("unknown option: {other}"),
                other => {
                    if args.input.replace(other.to_string()).is_some() {
                        bail!("only one input is accepted");
                    }
                }
            }
        }
        Ok(args)
    }
}

fn value(items: &mut impl Iterator<Item = String>, flag: &str) -> Result<String> {
    items
        .next()
        .ok_or_else(|| anyhow::anyhow!("{flag} needs a value"))
}

#[tokio::main]
async fn main() {
    dotenvy::dotenv().ok();
    init_tracing();
    if let Err(err) = run().await {
        eprintln!("error: {err:#}");
        std::process::exit(1);
    }
}

async fn run() -> Result<()> {
    let args = Args::parse()?;
    if args.help {
        print!("{USAGE}");
        return Ok(());
    }
    if args.version {
        println!("b2ak {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    let input = match args.input {
        Some(input) => input,
        None => {
            eprint!("{USAGE}");
            bail!("no input given");
        }
    };

    let config = Config::from_env()?;
    let output = args
        .output
        .unwrap_or_else(|| PathBuf::from("AnyKernel_Flashable.zip"));

    let temp_dir = tempfile::Builder::new()
        .prefix("b2ak-")
        .tempdir_in(&config.workspace_dir)
        .context("failed to create a temporary workspace")?;
    let boot_path = temp_dir.path().join("boot.img");

    if input.starts_with("http://") || input.starts_with("https://") {
        fetch::download(
            &input,
            &boot_path,
            args.password.as_deref(),
            &config,
        )
        .await
        .with_context(|| format!("could not download {input}"))?;
    } else {
        std::fs::copy(&input, &boot_path)
            .with_context(|| format!("failed to read {input}"))?;
    }

    let written = repack::process(&config, temp_dir.path(), &output).await?;
    println!("{}", written.display());
    Ok(())
}

fn init_tracing() {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(false)
        .init();
}
