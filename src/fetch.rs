use std::path::Path;
use std::time::Duration;

use anyhow::{bail, Context, Result};
use futures_util::StreamExt;
use tokio::io::AsyncWriteExt;
use tracing::info;

use crate::config::Config;
use crate::gofile;

/// Downloads the boot image named by `url` into `dest`, picking the gofile.io
/// path when the link points at gofile.io content.
pub async fn download(
    url: &str,
    dest: &Path,
    password: Option<&str>,
    config: &Config,
) -> Result<()> {
    if url.contains("gofile.io") && gofile::extract_content_id(url).is_ok() {
        return gofile::download_bootimg(
            url,
            dest,
            password,
            config.gf_token.as_deref(),
            config.gf_timeout,
        )
        .await;
    }

    download_direct(url, dest).await
}

async fn download_direct(url: &str, dest: &Path) -> Result<()> {
    let http = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(30))
        .build()
        .context("failed to build the HTTP client")?;

    let response = http
        .get(url)
        .header(
            reqwest::header::USER_AGENT,
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 \
             (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36",
        )
        .timeout(Duration::from_secs(120))
        .send()
        .await
        .map_err(|err| {
            if err.is_timeout() {
                anyhow::anyhow!("the download server did not respond in time (timeout)")
            } else if err.is_connect() {
                anyhow::anyhow!("could not connect to the download server")
            } else {
                anyhow::anyhow!("the download request failed: {err}")
            }
        })?;

    let status = response.status();
    if !status.is_success() {
        bail!("the server answered with HTTP {status}");
    }

    // A preview page (Google Drive, Dropbox, ...) returns HTML with HTTP 200.
    if let Some(content_type) = response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
    {
        let content_type = content_type.to_ascii_lowercase();
        if content_type.starts_with("text/html") || content_type.starts_with("application/json") {
            bail!(
                "the link returned {content_type} instead of a file, so it is probably a \
                 preview page rather than a direct download link"
            );
        }
    }

    let mut file = tokio::fs::File::create(dest)
        .await
        .with_context(|| format!("failed to create {}", dest.display()))?;
    let mut stream = response.bytes_stream();
    let mut downloaded: u64 = 0;
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.context("failed while reading the download")?;
        file.write_all(&chunk)
            .await
            .context("failed while writing the downloaded file")?;
        downloaded += chunk.len() as u64;
    }
    file.flush().await.context("failed to flush the file")?;
    info!("Downloaded {downloaded} bytes from {url}");
    Ok(())
}
