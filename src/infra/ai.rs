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
/// Where in a video the frames come from. The very start and end are often black.
const VIDEO_MOMENTS: [f64; 4] = [0.1, 0.35, 0.6, 0.85];
const FRAME_SIZE: u32 = 640;
/// A PDF with less text than this is taken for a scan.
const MIN_TEXT: usize = 40;
/// A local model can take a while, above all for the first file.
const ANSWER_SECONDS: &str = "300";

pub async fn list_models(service: &AiService, key: Option<&str>) -> Result<Vec<String>, String> {
    crate::hit!("list_models");
    let response = call(service, "models", key, None).await?;
    Ok(model_names(&response))
}

/// Asks for a name for the picture, video or document at `path`.
pub async fn suggest_name(
    config: &AiConfig,
    service: &AiService,
    key: Option<&str>,
    path: PathBuf,
) -> Result<String, String> {
    crate::hit!("suggest_name");
    let sample = if crate::utils::media::is_visual_media(&path).1 {
        video_sample(&path).await?
    } else {
        tokio::task::spawn_blocking(move || sample(&path))
            .await
            .ok()
            .flatten()
    };
    let sample = sample.ok_or_else(|| tr("The file could not be read"))?;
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

async fn video_sample(path: &Path) -> Result<Option<Sample>, String> {
    crate::hit!("video_sample");
    let length = crate::utils::media::probe_media_duration(path).await;
    let length = length.unwrap_or_default().as_secs_f64();
    let mut frames = Vec::new();
    if length > 0.0 {
        for moment in VIDEO_MOMENTS {
            frames.extend(frame_at(path, length * moment).await?);
        }
    }
    // Clips of a single frame, and files that do not tell their length.
    if frames.is_empty() {
        frames.extend(frame_at(path, 0.0).await?);
    }
    Ok(contact_sheet(&frames)
        .and_then(jpeg_as_base64)
        .map(Sample::Video))
}

async fn frame_at(path: &Path, seconds: f64) -> Result<Option<image::DynamicImage>, String> {
    let frame = crate::utils::media::video_frame(path, seconds, FRAME_SIZE).await;
    frame.map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => tr("ffmpeg is not installed"),
        _ => e.to_string(),
    })
}

/// Puts the frames side by side, two in a row. Many models take one picture only.
fn contact_sheet(frames: &[image::DynamicImage]) -> Option<image::DynamicImage> {
    let first = frames.first()?;
    let (width, height) = (first.width(), first.height());
    let columns = frames.len().min(2) as u32;
    let rows = frames.len().div_ceil(2) as u32;
    let mut sheet = image::RgbImage::new(width * columns, height * rows);
    for (i, frame) in frames.iter().enumerate() {
        let (x, y) = (i as u32 % 2 * width, i as u32 / 2 * height);
        image::imageops::replace(&mut sheet, &frame.to_rgb8(), x.into(), y.into());
    }
    Some(sheet.into())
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
    jpeg_as_base64(image::DynamicImage::from(picture).thumbnail(size, size))
}

fn jpeg_as_base64(picture: image::DynamicImage) -> Option<String> {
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

    #[test]
    fn frames_share_one_picture() {
        let frame = |color| {
            image::DynamicImage::from(image::RgbImage::from_pixel(4, 3, image::Rgb([color; 3])))
        };
        assert!(contact_sheet(&[]).is_none());
        let one = contact_sheet(&[frame(9)]).unwrap();
        assert_eq!((one.width(), one.height()), (4, 3));
        let sheet = contact_sheet(&[frame(1), frame(2), frame(3)]).unwrap();
        let sheet = sheet.to_rgb8();
        assert_eq!(sheet.dimensions(), (8, 6));
        let at = |x, y| sheet.get_pixel(x, y).0[0];
        assert_eq!([at(0, 0), at(4, 0), at(0, 3), at(4, 3)], [1, 2, 3, 0]);
    }

    #[test]
    fn very_short_and_broken_videos() {
        let dir = tempfile::tempdir().unwrap();
        let clip = dir.path().join("a.mp4");
        let made = std::process::Command::new("ffmpeg")
            .args([
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "color=red:s=64x48:d=0.1:r=10",
            ])
            .arg(&clip)
            .status();
        if !made.is_ok_and(|status| status.success()) {
            return;
        }
        let broken = dir.path().join("b.mp4");
        std::fs::write(&broken, "x").unwrap();
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let sample = |path| runtime.block_on(video_sample(path)).unwrap();
        assert!(matches!(sample(&clip), Some(Sample::Video(_))));
        assert!(sample(&broken).is_none());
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
