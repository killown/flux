//! Talks to a model server with `curl`.

use crate::domain::model::ai::{
    answer_text, error_text, model_names, name_from_answer, name_request, Sample,
};
use crate::domain::model::{AiConfig, AiService};
use crate::i18n::tr;
use crate::infra::excerpt;
use gtk::gdk;
use gtk::glib;
use gtk::prelude::*;
use serde_json::Value;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use tokio::io::AsyncWriteExt;

/// Longest side of the copy that is sent.
const PICTURE_SIZE: u32 = 768;
const JPEG_QUALITY: u8 = 82;
/// A scanned page needs more detail to be readable.
const PAGE_SIZE: u32 = 1280;
/// A PDF with less text than this is taken for a scan.
const MIN_TEXT: usize = 40;
/// A local model can take a while, above all for the first file.
const ANSWER_SECONDS: &str = "300";

pub async fn list_models(service: &AiService, key: Option<&str>) -> Result<Vec<String>, String> {
    crate::hit!("list_models");
    let response = call(service, "models", key, None).await?;
    Ok(model_names(&response))
}

/// Asks for a name for the picture or document at `path`.
pub async fn suggest_name(
    config: &AiConfig,
    service: &AiService,
    key: Option<&str>,
    path: PathBuf,
) -> Result<String, String> {
    crate::hit!("suggest_name");
    let sample = tokio::task::spawn_blocking(move || sample(&path))
        .await
        .ok()
        .flatten()
        .ok_or_else(|| tr("The file could not be read"))?;
    let request = name_request(config, service.model.trim(), &sample);
    let response = call(service, "chat/completions", key, Some(&request)).await?;
    answer_text(&response)
        .and_then(|answer| name_from_answer(answer, config.style))
        .ok_or_else(|| tr("The model gave no name"))
}

/// Dropping the future stops the transfer.
async fn call(
    service: &AiService,
    path: &str,
    key: Option<&str>,
    body: Option<&Value>,
) -> Result<Value, String> {
    let mut command = tokio::process::Command::new("curl");
    // `-q` has to come first. Redirects are not followed, so the key stays with this host.
    command
        .args(["-q", "--silent", "--show-error", "--config", "-"])
        .args(["--proto", "=http,https", "--connect-timeout", "10"])
        .args([
            "--max-time",
            ANSWER_SECONDS,
            "--write-out",
            "\n%{http_code}",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);

    // Other users can read the arguments of a process, so the key goes through stdin.
    let mut options = format!("url = {}\n", quoted(&service.endpoint(path)));
    if let Some(key) = key {
        options += &format!(
            "header = {}\n",
            quoted(&format!("Authorization: Bearer {key}"))
        );
    }
    let body_file = body
        .map(write_body)
        .transpose()
        .map_err(|e| e.to_string())?;
    if let Some(file) = &body_file {
        options += "header = \"Content-Type: application/json\"\n";
        options += &format!(
            "data-binary = {}\n",
            quoted(&format!("@{}", file.path().display()))
        );
    }

    let mut child = command.spawn().map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => tr("curl is not installed"),
        _ => e.to_string(),
    })?;
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(options.as_bytes()).await;
    }
    let output = child.wait_with_output().await.map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err(curl_error(service, output.status.code(), &output.stderr));
    }

    let text = String::from_utf8_lossy(&output.stdout);
    let (text, status) = text.rsplit_once('\n').unwrap_or((&text, ""));
    let response: Value = serde_json::from_str(text).unwrap_or(Value::Null);
    if status.starts_with('2') && !response.is_null() {
        return Ok(response);
    }
    Err(match error_text(&response) {
        Some(message) => message.to_string(),
        None => format!(
            "{} (HTTP {status})",
            tr("Unexpected answer from the server")
        ),
    })
}

fn curl_error(service: &AiService, code: Option<i32>, stderr: &[u8]) -> String {
    match code {
        Some(5..=7) => tr("No server answers at {}").replace("{}", service.host()),
        Some(28) => tr("The server took too long"),
        _ => {
            let text = String::from_utf8_lossy(stderr);
            text.trim().trim_start_matches("curl: ").to_string()
        }
    }
}

/// A value for a curl config file. Line breaks would start a new option.
fn quoted(value: &str) -> String {
    let value: String = value.chars().filter(|c| !c.is_control()).collect();
    format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\""))
}

fn write_body(body: &Value) -> std::io::Result<tempfile::NamedTempFile> {
    let mut file = tempfile::NamedTempFile::new()?;
    file.write_all(body.to_string().as_bytes())?;
    Ok(file)
}

fn sample(path: &Path) -> Option<Sample> {
    crate::hit!("sample");
    if !excerpt::is_document(path) || crate::utils::media::is_visual_media(path).0 {
        return picture_as_base64(path).map(Sample::Picture);
    }
    let text = excerpt::excerpt(path)?;
    if text.chars().count() < MIN_TEXT {
        if let Some(page) = crate::utils::media::render_first_page(path, PAGE_SIZE as i32) {
            let page = gdk::Texture::for_pixbuf(&page);
            return texture_as_base64(&page, PAGE_SIZE).map(Sample::Picture);
        }
    }
    (!text.is_empty()).then_some(Sample::Text(text))
}

/// A reduced copy of the picture, without its metadata.
fn picture_as_base64(path: &Path) -> Option<String> {
    crate::hit!("picture_as_base64");
    // Camera raw files and the like only have a thumbnail.
    let texture = crate::utils::media::decode_preview(path, PICTURE_SIZE)
        .or_else(|| crate::utils::media::generate_thumbnail_sync(path))?;
    texture_as_base64(&texture, PICTURE_SIZE)
}

fn texture_as_base64(texture: &gdk::Texture, size: u32) -> Option<String> {
    let mut downloader = gdk::TextureDownloader::new(texture);
    downloader.set_format(gdk::MemoryFormat::R8g8b8a8Premultiplied);
    let (pixels, stride) = downloader.download_bytes();
    let (width, height) = (texture.width() as u32, texture.height() as u32);
    let picture = image::RgbImage::from_fn(width, height, |x, y| {
        let at = y as usize * stride + x as usize * 4;
        // White shows through where the picture is transparent.
        let rest = 255 - pixels[at + 3];
        image::Rgb([0, 1, 2].map(|i| pixels[at + i].saturating_add(rest)))
    });
    let picture = image::DynamicImage::from(picture).thumbnail(size, size);
    let mut jpeg = Vec::new();
    let encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, JPEG_QUALITY);
    picture.write_with_encoder(encoder).ok()?;
    Some(glib::base64_encode(&jpeg).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_escapes_the_curl_config() {
        assert_eq!(quoted("a\"b\\c\nurl = x"), r#""a\"b\\curl = x""#);
    }

    #[test]
    fn transparent_parts_turn_white() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.png");
        image::RgbaImage::new(1600, 800).save(&path).unwrap();
        let jpeg = glib::base64_decode(&picture_as_base64(&path).unwrap());
        let picture = image::load_from_memory(&jpeg).unwrap().to_rgb8();
        assert_eq!(picture.dimensions(), (768, 384));
        assert!(picture.get_pixel(5, 5).0.iter().all(|&c| c > 250));
    }

    /// Answers one request and returns what was sent.
    fn answer_once(status: &str, body: &str) -> (String, std::thread::JoinHandle<String>) {
        use std::io::Read;
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/v1", listener.local_addr().unwrap());
        let length = body.len();
        let response = format!("HTTP/1.1 {status}\r\nContent-Length: {length}\r\n\r\n{body}");
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = vec![0; 64 * 1024];
            let read = stream.read(&mut request).unwrap();
            stream.write_all(response.as_bytes()).unwrap();
            String::from_utf8_lossy(&request[..read]).into_owned()
        });
        (url, server)
    }

    #[test]
    fn requests_carry_the_key_and_errors_are_readable() {
        if std::process::Command::new("curl")
            .arg("-V")
            .output()
            .is_err()
        {
            return;
        }
        let service = |url: String| AiService {
            url,
            ..Default::default()
        };
        let (url, server) = answer_once("200 OK", r#"{"data": [{"id": "m"}]}"#);
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let models = runtime.block_on(list_models(&service(url), Some("k\"1")));
        assert_eq!(models, Ok(vec!["m".to_string()]));
        let request = server.join().unwrap();
        assert!(request.starts_with("GET /v1/models "));
        assert!(request.contains("Authorization: Bearer k\"1\r\n"));

        let (url, _server) = answer_once("401 No", r#"{"error": {"message": "bad key"}}"#);
        let error = runtime.block_on(list_models(&service(url), None));
        assert_eq!(error, Err("bad key".to_string()));
    }
}
