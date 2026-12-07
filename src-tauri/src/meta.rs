//! Capture helper: deteksi sumber, ambil metadata link (Open Graph / oEmbed),
//! dan simpan thumbnail kecil. Semua rule-based, tanpa AI.

use image::{imageops::FilterType, GenericImageView};
use scraper::{Html, Selector};
use serde::Deserialize;
use std::path::Path;
use std::time::Duration;
use url::Url;

use crate::error::{Error, Result};

const UA: &str = "Mozilla/5.0 (compatible; SiPindel/0.1; +https://github.com/ahmadhdrtech/si-pindel)";
const MAX_HTML: usize = 1_500_000;
const MAX_IMAGE: usize = 6_000_000;
pub const THUMB_WIDTH: u32 = 320;

/// Hasil pemisahan teks yang dibagikan user: link pertama + sisa teks sebagai catatan.
#[derive(Debug, PartialEq)]
pub struct Parsed {
    pub url: Option<String>,
    pub rest: String,
}

/// Teks dari share sheet sering berbentuk "Judul video https://youtu.be/xyz" atau
/// "Lihat postingan ini di Instagram https://...". Ambil URL pertama, sisanya jadi catatan.
pub fn parse_shared_text(text: &str) -> Parsed {
    let text = text.trim();
    let mut url = None;
    let mut rest_parts = Vec::new();
    for token in text.split_whitespace() {
        let cleaned = token.trim_matches(|c: char| matches!(c, '<' | '>' | '(' | ')' | '"' | '\'' | ',' ));
        if url.is_none() && (cleaned.starts_with("http://") || cleaned.starts_with("https://")) {
            if let Ok(u) = Url::parse(cleaned) {
                url = Some(u.to_string());
                continue;
            }
        }
        rest_parts.push(token);
    }
    // Pertahankan baris baru di catatan kalau tidak ada URL.
    let rest = if url.is_none() { text.to_string() } else { rest_parts.join(" ") };
    Parsed { url, rest }
}

/// Bersihkan parameter pelacak supaya link yang sama tidak tersimpan dua kali.
pub fn normalize_url(raw: &str) -> String {
    let Ok(mut u) = Url::parse(raw) else { return raw.to_string() };
    let keep: Vec<(String, String)> = u
        .query_pairs()
        .filter(|(k, _)| {
            let k = k.to_lowercase();
            !(k.starts_with("utm_")
                || matches!(k.as_str(), "fbclid" | "gclid" | "igshid" | "igsh" | "si" | "feature" | "_r" | "_t" | "is_from_webapp" | "sender_device" | "share_app_id"))
        })
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();
    if keep.is_empty() {
        u.set_query(None);
    } else {
        u.query_pairs_mut().clear().extend_pairs(keep);
    }
    u.set_fragment(None);
    u.to_string()
}

pub fn host_of(url: &str) -> String {
    Url::parse(url)
        .ok()
        .and_then(|u| u.host_str().map(|h| h.trim_start_matches("www.").trim_start_matches("m.").to_string()))
        .unwrap_or_default()
}

pub fn detect_source(url: &str) -> &'static str {
    let h = host_of(url);
    let is = |d: &str| h == d || h.ends_with(&format!(".{d}"));
    if is("youtube.com") || is("youtu.be") {
        "youtube"
    } else if is("instagram.com") {
        "instagram"
    } else if is("tiktok.com") {
        "tiktok"
    } else if is("t.me") || is("telegram.me") || is("telegram.org") {
        "telegram"
    } else if is("wa.me") || is("whatsapp.com") {
        "whatsapp"
    } else {
        "web"
    }
}

#[derive(Debug, Default, Clone)]
pub struct Meta {
    pub title: Option<String>,
    pub description: Option<String>,
    pub site: Option<String>,
    pub author: Option<String>,
    pub image: Option<String>,
}

#[derive(Deserialize)]
struct OEmbed {
    title: Option<String>,
    author_name: Option<String>,
    provider_name: Option<String>,
    thumbnail_url: Option<String>,
}

pub fn client() -> Result<reqwest::Client> {
    Ok(reqwest::Client::builder()
        .user_agent(UA)
        .timeout(Duration::from_secs(12))
        .connect_timeout(Duration::from_secs(6))
        .redirect(reqwest::redirect::Policy::limited(6))
        .build()?)
}

async fn read_limited(resp: reqwest::Response, max: usize) -> Result<Vec<u8>> {
    let mut resp = resp;
    let mut buf = Vec::new();
    while let Some(chunk) = resp.chunk().await? {
        buf.extend_from_slice(&chunk);
        if buf.len() > max {
            break;
        }
    }
    Ok(buf)
}

async fn oembed(c: &reqwest::Client, endpoint: &str, url: &str) -> Result<Meta> {
    let resp = c.get(endpoint).query(&[("url", url), ("format", "json")]).send().await?.error_for_status()?;
    let o: OEmbed = resp.json().await?;
    Ok(Meta {
        title: o.title.filter(|s| !s.trim().is_empty()),
        description: None,
        site: o.provider_name,
        author: o.author_name,
        image: o.thumbnail_url,
    })
}

/// Ambil metadata sesuai sumber. Gagal di oEmbed? jatuh ke Open Graph biasa.
pub async fn fetch_meta(c: &reqwest::Client, url: &str) -> Result<Meta> {
    let source = detect_source(url);
    let via_oembed = match source {
        "youtube" => oembed(c, "https://www.youtube.com/oembed", url).await.ok(),
        "tiktok" => oembed(c, "https://www.tiktok.com/oembed", url).await.ok(),
        _ => None,
    };
    if let Some(m) = via_oembed {
        if m.title.is_some() {
            return Ok(m);
        }
    }
    let resp = c
        .get(url)
        .header(reqwest::header::ACCEPT, "text/html,application/xhtml+xml;q=0.9,*/*;q=0.5")
        .header(reqwest::header::ACCEPT_LANGUAGE, "id,en;q=0.8")
        .send()
        .await?
        .error_for_status()?;
    let final_url = resp.url().to_string();
    let ctype = resp
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_lowercase();
    if ctype.starts_with("image/") {
        return Ok(Meta { image: Some(final_url), ..Default::default() });
    }
    if !ctype.is_empty() && !ctype.contains("html") && !ctype.contains("xml") {
        return Ok(Meta::default());
    }
    let bytes = read_limited(resp, MAX_HTML).await?;
    let html = String::from_utf8_lossy(&bytes);
    Ok(parse_html_meta(&html, &final_url))
}

pub fn parse_html_meta(html: &str, base: &str) -> Meta {
    let doc = Html::parse_document(html);
    let meta_sel = Selector::parse("meta").expect("selector");
    let find = |keys: &[&str]| -> Option<String> {
        for key in keys {
            for el in doc.select(&meta_sel) {
                let v = el.value();
                let name = v.attr("property").or_else(|| v.attr("name")).or_else(|| v.attr("itemprop"));
                if name.map(|n| n.eq_ignore_ascii_case(key)).unwrap_or(false) {
                    if let Some(content) = v.attr("content").map(clean).filter(|s| !s.is_empty()) {
                        return Some(content);
                    }
                }
            }
        }
        None
    };
    let title = find(&["og:title", "twitter:title"]);
    let description = find(&["og:description", "twitter:description", "description"]);
    let site = find(&["og:site_name", "application-name"]);
    let author = find(&["author", "article:author", "twitter:creator"]);
    let image = find(&["og:image:secure_url", "og:image", "twitter:image", "twitter:image:src", "image"]);
    let title = title.or_else(|| {
        let sel = Selector::parse("title").expect("selector");
        doc.select(&sel).next().map(|t| clean(&t.text().collect::<String>())).filter(|s| !s.is_empty())
    });
    let image = image.and_then(|i| Url::parse(base).ok().and_then(|b| b.join(&i).ok()).map(|u| u.to_string()));
    Meta { title, description: description.map(|d| truncate(&d, 600)), site, author, image }
}

fn clean(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let mut t: String = s.chars().take(max).collect();
        t.push('…');
        t
    }
}

/// Unduh gambar, kecilkan ke lebar 320px, simpan sebagai JPEG (kualitas 72).
/// Ukuran biasanya 10–25 KB per item supaya hemat penyimpanan HP.
pub async fn save_thumbnail(c: &reqwest::Client, image_url: &str, out: &Path) -> Result<()> {
    let resp = c.get(image_url).send().await?.error_for_status()?;
    let bytes = read_limited(resp, MAX_IMAGE).await?;
    if bytes.len() > MAX_IMAGE {
        return Err(Error::Msg("gambar terlalu besar".into()));
    }
    let out = out.to_path_buf();
    tauri::async_runtime::spawn_blocking(move || encode_thumbnail(&bytes, &out))
        .await
        .map_err(|e| Error::Msg(e.to_string()))?
}

pub fn encode_thumbnail(bytes: &[u8], out: &Path) -> Result<()> {
    let mut img = image::load_from_memory(bytes)?;
    let (w, h) = img.dimensions();
    // Screenshot HP sangat tinggi: ambil bagian atas (maks rasio 1:2), jangan dipencet.
    let h = if h > w * 2 {
        img = img.crop_imm(0, 0, w, w * 2);
        w * 2
    } else {
        h
    };
    let img = if w > THUMB_WIDTH {
        let nh = ((h as f64) * (THUMB_WIDTH as f64) / (w as f64)).round().max(1.0) as u32;
        img.resize_exact(THUMB_WIDTH, nh, FilterType::Triangle)
    } else {
        img
    };
    let rgb = img.to_rgb8();
    let mut file = std::io::BufWriter::new(std::fs::File::create(out)?);
    let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut file, 72);
    enc.encode_image(&rgb)?;
    Ok(())
}

/// Simpan gambar lampiran: perkecil ke lebar maksimal `max_w`, JPEG kualitas `q`.
pub fn encode_image_max(bytes: &[u8], out: &Path, max_w: u32, q: u8) -> Result<()> {
    let img = image::load_from_memory(bytes)?;
    let (w, h) = img.dimensions();
    let img = if w > max_w {
        let nh = ((h as f64) * (max_w as f64) / (w as f64)).round().max(1.0) as u32;
        img.resize_exact(max_w, nh, FilterType::Triangle)
    } else {
        img
    };
    let rgb = img.to_rgb8();
    let mut file = std::io::BufWriter::new(std::fs::File::create(out)?);
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut file, q).encode_image(&rgb)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_shared_text() {
        let p = parse_shared_text("Tonton ini keren https://youtu.be/abc123?si=xyz");
        assert_eq!(p.url.as_deref(), Some("https://youtu.be/abc123?si=xyz"));
        assert_eq!(p.rest, "Tonton ini keren");
        let p = parse_shared_text("ide: bikin rak buku\nbaris dua");
        assert_eq!(p.url, None);
        assert_eq!(p.rest, "ide: bikin rak buku\nbaris dua");
    }

    #[test]
    fn normalizes_tracking() {
        assert_eq!(normalize_url("https://youtu.be/abc?si=xyz"), "https://youtu.be/abc");
        assert_eq!(
            normalize_url("https://www.youtube.com/watch?v=abc&utm_source=x#t"),
            "https://www.youtube.com/watch?v=abc"
        );
        assert_eq!(
            normalize_url("https://www.instagram.com/reel/C1/?igsh=MTZ"),
            "https://www.instagram.com/reel/C1/"
        );
    }

    #[test]
    fn detects_sources() {
        assert_eq!(detect_source("https://m.youtube.com/watch?v=1"), "youtube");
        assert_eq!(detect_source("https://youtu.be/1"), "youtube");
        assert_eq!(detect_source("https://www.instagram.com/p/x"), "instagram");
        assert_eq!(detect_source("https://vt.tiktok.com/x"), "tiktok");
        assert_eq!(detect_source("https://t.me/channel/12"), "telegram");
        assert_eq!(detect_source("https://whatsapp.com/channel/x"), "whatsapp");
        assert_eq!(detect_source("https://kompas.com/a"), "web");
    }

    #[test]
    fn parses_og() {
        let html = r#"<html><head><title> Fallback </title>
            <meta property="og:title" content="Judul OG">
            <meta name="description" content="Deskripsi   panjang">
            <meta property="og:image" content="/img/a.png">
            <meta property="og:site_name" content="Situs"></head></html>"#;
        let m = parse_html_meta(html, "https://contoh.id/artikel/1");
        assert_eq!(m.title.as_deref(), Some("Judul OG"));
        assert_eq!(m.description.as_deref(), Some("Deskripsi panjang"));
        assert_eq!(m.image.as_deref(), Some("https://contoh.id/img/a.png"));
        assert_eq!(m.site.as_deref(), Some("Situs"));
        let m = parse_html_meta("<title>Hanya title</title>", "https://a.b");
        assert_eq!(m.title.as_deref(), Some("Hanya title"));
    }

    #[test]
    fn thumbnail_is_small() {
        let img = image::RgbImage::from_fn(1280, 720, |x, y| image::Rgb([(x % 255) as u8, (y % 255) as u8, 90]));
        let mut png = Vec::new();
        image::DynamicImage::ImageRgb8(img)
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        let out = std::env::temp_dir().join("sipindel-thumb-test.jpg");
        encode_thumbnail(&png, &out).unwrap();
        let t = image::open(&out).unwrap();
        assert_eq!(t.width(), 320);
        assert_eq!(t.height(), 180);
        assert!(std::fs::metadata(&out).unwrap().len() < 40_000);

        // Screenshot tinggi dipotong bagian atasnya, bukan dipencet.
        let tall = image::RgbImage::from_fn(1080, 2400, |_, y| image::Rgb([(y % 255) as u8, 10, 10]));
        let mut png = Vec::new();
        image::DynamicImage::ImageRgb8(tall)
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        encode_thumbnail(&png, &out).unwrap();
        let t = image::open(&out).unwrap();
        assert_eq!((t.width(), t.height()), (320, 640));
    }
}
