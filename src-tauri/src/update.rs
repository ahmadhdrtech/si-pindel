//! Cek pembaruan dari GitHub Releases. Tanpa server sendiri: app hanya membaca
//! daftar rilis publik repo, lalu membandingkan nomor build.
//!
//! Tag rilis dari CI:
//! - `vX.Y.Z`                 rilis resmi
//! - `vX.Y.Z-build.N`         build otomatis dari `main`
//! - `vX.Y.Z-<branch>.N`      build otomatis dari branch lain (pre-release)

use serde::{Deserialize, Serialize};

pub const REPO: &str = "ahmadhdrtech/si-pindel";

/// Nomor build CI (github.run_number). `None` = build lokal, tidak dicek.
pub fn current_build() -> Option<u64> {
    option_env!("SIPINDEL_BUILD").and_then(|s| s.parse().ok())
}

/// Branch asal build (mis. `main`).
pub fn current_channel() -> &'static str {
    option_env!("SIPINDEL_CHANNEL").unwrap_or("main")
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    name: Option<String>,
    html_url: String,
    body: Option<String>,
    draft: bool,
    published_at: Option<String>,
    assets: Vec<Asset>,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct UpdateInfo {
    pub available: bool,
    pub current: String,
    pub tag: String,
    pub name: String,
    pub url: String,
    /// Link unduh langsung untuk platform ini (APK / installer), kalau ada.
    pub download_url: Option<String>,
    pub notes: String,
    pub published_at: String,
    /// Rilis terbaru di channel ini (walau tidak lebih baru dari yang terpasang).
    pub latest_tag: String,
    pub latest_published_at: String,
}

fn parse_ver(s: &str) -> Option<(u64, u64, u64)> {
    let mut it = s.trim_start_matches('v').split('.');
    Some((it.next()?.parse().ok()?, it.next()?.parse().ok()?, it.next()?.parse().ok()?))
}

/// (versi, nomor build, channel). Rilis resmi tidak punya nomor build.
fn parse_tag(tag: &str) -> Option<((u64, u64, u64), Option<u64>, Option<String>)> {
    let (ver, rest) = match tag.split_once('-') {
        Some((v, r)) => (v, Some(r)),
        None => (tag, None),
    };
    let ver = parse_ver(ver)?;
    match rest {
        None => Some((ver, None, None)),
        Some(r) => {
            let (chan, n) = r.rsplit_once('.')?;
            let n: u64 = n.parse().ok()?;
            let chan = if chan == "build" { "main".to_string() } else { chan.to_string() };
            Some((ver, Some(n), Some(chan)))
        }
    }
}

fn sanitize(branch: &str) -> String {
    branch
        .replace('/', "-")
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
        .collect()
}

fn pick_asset(assets: &[Asset], platform: &str) -> Option<String> {
    let want: &[&str] = match platform {
        "android" => &[".apk"],
        "windows" => &["-setup.exe", ".msi"],
        "macos" => &[".dmg"],
        "linux" => &[".AppImage", ".deb"],
        _ => &[],
    };
    want.iter()
        .find_map(|ext| assets.iter().find(|a| a.name.ends_with(ext)))
        .map(|a| a.browser_download_url.clone())
}

/// Pilih rilis yang lebih baru dari build ini, untuk channel yang sama.
/// Rilis resmi (vX.Y.Z) dianggap baru kalau versinya lebih tinggi.
fn choose(
    releases: Vec<Release>,
    version: &str,
    build: u64,
    channel: &str,
    platform: &str,
) -> UpdateInfo {
    let cur_ver = parse_ver(version).unwrap_or((0, 0, 0));
    let chan = sanitize(channel);
    let mut best: Option<(u64, (u64, u64, u64), Release)> = None;
    let mut latest: Option<((u64, u64, u64), u64, String, String)> = None;
    for r in releases.into_iter().filter(|r| !r.draft) {
        let Some((ver, n, rchan)) = parse_tag(&r.tag_name) else { continue };
        let ours = match (n, rchan.as_deref()) {
            (Some(_), Some(c)) => c == chan,
            (None, _) => true,
            _ => false,
        };
        if ours {
            let key = (ver, n.unwrap_or(u64::MAX));
            if latest.as_ref().map_or(true, |(v, k, _, _)| key > (*v, *k)) {
                latest = Some((ver, key.1, r.tag_name.clone(), r.published_at.clone().unwrap_or_default()));
            }
        }
        let newer = match (n, rchan.as_deref()) {
            (Some(n), Some(c)) if c == chan => n > build,
            (None, _) => ver > cur_ver,
            _ => false,
        };
        if !newer {
            continue;
        }
        let rank = n.unwrap_or(u64::MAX);
        if best.as_ref().map_or(true, |(bn, bv, _)| (ver, rank) > (*bv, *bn)) {
            best = Some((rank, ver, r));
        }
    }
    let current = format!("{version} (build {build})");
    let (latest_tag, latest_published_at) = latest.map(|(_, _, t, p)| (t, p)).unwrap_or_default();
    match best {
        None => UpdateInfo {
            available: false,
            current,
            tag: String::new(),
            name: String::new(),
            url: String::new(),
            download_url: None,
            notes: String::new(),
            published_at: String::new(),
            latest_tag,
            latest_published_at,
        },
        Some((_, _, r)) => UpdateInfo {
            available: true,
            current,
            download_url: pick_asset(&r.assets, platform),
            name: r.name.clone().unwrap_or_else(|| r.tag_name.clone()),
            tag: r.tag_name,
            url: r.html_url,
            notes: r.body.unwrap_or_default().chars().take(600).collect(),
            published_at: r.published_at.unwrap_or_default(),
            latest_tag,
            latest_published_at,
        },
    }
}

pub fn platform() -> &'static str {
    if cfg!(target_os = "android") {
        "android"
    } else if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "macos") {
        "macos"
    } else if cfg!(target_os = "ios") {
        "ios"
    } else {
        "linux"
    }
}

pub async fn check(c: &reqwest::Client) -> crate::Result<UpdateInfo> {
    let version = env!("CARGO_PKG_VERSION");
    let Some(build) = current_build() else {
        return Err(crate::Error::Msg("Build lokal: cek pembaruan hanya untuk build dari GitHub".into()));
    };
    let resp = c
        .get(format!("https://api.github.com/repos/{REPO}/releases?per_page=50"))
        .header(reqwest::header::ACCEPT, "application/vnd.github+json")
        .header(reqwest::header::USER_AGENT, "Si-Pindel-app")
        .send()
        .await?
        .error_for_status()?;
    let releases: Vec<Release> = resp.json().await?;
    Ok(choose(releases, version, build, current_channel(), platform()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rel(tag: &str, assets: &[&str]) -> Release {
        Release {
            tag_name: tag.into(),
            name: None,
            html_url: format!("https://x/{tag}"),
            body: None,
            draft: false,
            published_at: None,
            assets: assets
                .iter()
                .map(|a| Asset { name: (*a).into(), browser_download_url: format!("https://dl/{a}") })
                .collect(),
        }
    }

    #[test]
    fn parses_tags() {
        assert_eq!(parse_tag("v0.2.0-build.14"), Some(((0, 2, 0), Some(14), Some("main".into()))));
        assert_eq!(
            parse_tag("v0.2.0-feat-v0.2-lengkapi-mvp.11"),
            Some(((0, 2, 0), Some(11), Some("feat-v0.2-lengkapi-mvp".into())))
        );
        assert_eq!(parse_tag("v1.0.0"), Some(((1, 0, 0), None, None)));
        assert_eq!(parse_tag("dev-main"), None);
    }

    #[test]
    fn picks_newer_build_on_same_channel() {
        let rs = vec![
            rel("v0.2.0-build.15", &["si-pindel-arm64.apk", "Si.Pindel_0.2.0_x64-setup.exe"]),
            rel("v0.2.0-build.12", &["si-pindel-arm64.apk"]),
            rel("v0.2.0-feat-x.30", &["si-pindel-arm64.apk"]),
        ];
        let u = choose(rs, "0.2.0", 12, "main", "android");
        assert!(u.available);
        assert_eq!(u.tag, "v0.2.0-build.15");
        assert_eq!(u.download_url.as_deref(), Some("https://dl/si-pindel-arm64.apk"));

        let none = choose(vec![rel("v0.2.0-build.12", &[])], "0.2.0", 12, "main", "android");
        assert!(!none.available);
        assert_eq!(none.latest_tag, "v0.2.0-build.12");

        let branch = choose(vec![rel("v0.2.0-feat-x.30", &[])], "0.2.0", 20, "feat/x", "android");
        assert_eq!(branch.tag, "v0.2.0-feat-x.30");
    }

    #[test]
    fn official_release_wins_when_version_higher() {
        let rs = vec![rel("v0.2.0-build.15", &[]), rel("v0.3.0", &["Si.Pindel_0.3.0_x64-setup.exe"])];
        let u = choose(rs, "0.2.0", 12, "main", "windows");
        assert_eq!(u.tag, "v0.3.0");
        assert_eq!(u.download_url.as_deref(), Some("https://dl/Si.Pindel_0.3.0_x64-setup.exe"));
        assert!(!choose(vec![rel("v0.2.0", &[])], "0.2.0", 12, "main", "windows").available);
    }
}

/// Desktop: unduh installer rilis ke folder sementara. `progress(done, total)`.
#[cfg(desktop)]
pub async fn download_installer(
    url: &str,
    mut progress: impl FnMut(u64, Option<u64>),
) -> crate::Result<std::path::PathBuf> {
    let c = reqwest::Client::builder()
        .user_agent("Si-Pindel-app")
        .connect_timeout(std::time::Duration::from_secs(15))
        .build()?;
    let mut resp = c.get(url).send().await?.error_for_status()?;
    let total = resp.content_length();
    let name = url.rsplit('/').next().filter(|n| !n.is_empty()).unwrap_or("si-pindel-update");
    let dir = std::env::temp_dir().join("si-pindel-update");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir)?;
    let path = dir.join(name);
    let mut file = std::fs::File::create(&path)?;
    let mut done = 0u64;
    let mut last = 0u64;
    while let Some(chunk) = resp.chunk().await? {
        std::io::Write::write_all(&mut file, &chunk)?;
        done += chunk.len() as u64;
        if done - last > 256 * 1024 {
            last = done;
            progress(done, total);
        }
    }
    progress(done, total);
    Ok(path)
}
