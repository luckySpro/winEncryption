//! `seal://` 协议：前端渲染器按需读取已解锁交付包中的文件，内存解密，支持 HTTP Range，不写临时文件。
//! URL 形如 `seal://localhost/<序号>`（Windows 上为 `http://seal.localhost/<序号>`）。

use tauri::http::{header, Request, Response, StatusCode};
use tauri::{Manager, UriSchemeContext, UriSchemeResponder};

use crate::AppState;
use seal_format::FormatError;

/// 单次响应上限：视频等大文件按块返回，浏览器会继续请求后续范围。
const MAX_SLICE: u64 = 8 * 1024 * 1024;
/// 不带 Range 的整文件请求上限（PDF、图片、文本）。
const MAX_WHOLE: u64 = 256 * 1024 * 1024;

pub fn handle<R: tauri::Runtime>(
    ctx: UriSchemeContext<'_, R>,
    req: Request<Vec<u8>>,
    responder: UriSchemeResponder,
) {
    let app = ctx.app_handle().clone();
    std::thread::spawn(move || {
        let state = app.state::<AppState>();
        let mut r = serve(&state, &req);
        // Windows 上页面（http://tauri.localhost）访问 http://seal.localhost 属于跨源：
        // 所有响应（含 403/404/416/500）都要带 CORS 头，前端才能读到状态码和错误内容。
        let h = r.headers_mut();
        h.entry(header::ACCESS_CONTROL_ALLOW_ORIGIN)
            .or_insert(header::HeaderValue::from_static("*"));
        h.entry(header::ACCESS_CONTROL_EXPOSE_HEADERS)
            .or_insert(header::HeaderValue::from_static(
                "Content-Range, Content-Length, Accept-Ranges",
            ));
        responder.respond(r);
    });
}

fn plain(status: StatusCode, msg: &str) -> Response<Vec<u8>> {
    Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, "text/plain; charset=utf-8")
        .header(header::CACHE_CONTROL, "no-store")
        .body(msg.as_bytes().to_vec())
        .unwrap()
}

/// 解析单段 `bytes=a-b` / `bytes=a-` / `bytes=-n`。
fn parse_range(v: &str, size: u64) -> Option<(u64, u64)> {
    let r = v.strip_prefix("bytes=")?.split(',').next()?.trim();
    let (a, b) = r.split_once('-')?;
    let (start, end) = if a.is_empty() {
        let n: u64 = b.parse().ok()?;
        (size.saturating_sub(n), size.checked_sub(1)?)
    } else {
        let s: u64 = a.parse().ok()?;
        let e = if b.is_empty() {
            size.checked_sub(1)?
        } else {
            b.parse::<u64>().ok()?.min(size.checked_sub(1)?)
        };
        (s, e)
    };
    (start <= end && end < size).then_some((start, end))
}

pub fn mime_of(path: &str) -> &'static str {
    let ext = path.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    match ext.as_str() {
        "pdf" => "application/pdf",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "bmp" => "image/bmp",
        "ico" => "image/x-icon",
        "avif" => "image/avif",
        "tif" | "tiff" => "image/tiff",
        // svg 当作文本返回，由前端清洗后再显示，避免脚本执行。
        "svg" => "text/plain; charset=utf-8",
        "mp4" | "m4v" => "video/mp4",
        "mov" => "video/quicktime",
        "webm" => "video/webm",
        "mp3" => "audio/mpeg",
        "m4a" | "aac" => "audio/mp4",
        "wav" => "audio/wav",
        "ogg" | "oga" => "audio/ogg",
        "flac" => "audio/flac",
        "docx" | "xlsx" | "xlsm" | "pptx" => "application/octet-stream",
        // 其余可预览类型（代码、文本、html）一律按纯文本返回，绝不作为网页渲染。
        _ => "text/plain; charset=utf-8",
    }
}

fn serve(state: &AppState, req: &Request<Vec<u8>>) -> Response<Vec<u8>> {
    let Some(pkg) = state.package() else {
        return plain(StatusCode::FORBIDDEN, "locked");
    };
    let idx: usize = match req.uri().path().trim_start_matches('/').parse() {
        Ok(i) => i,
        Err(_) => return plain(StatusCode::NOT_FOUND, "not found"),
    };
    let Some(entry) = pkg.manifest().entries.get(idx) else {
        return plain(StatusCode::NOT_FOUND, "not found");
    };
    let size = entry.size;
    let mime = mime_of(&entry.path);
    let range = req
        .headers()
        .get(header::RANGE)
        .and_then(|v| v.to_str().ok());

    let (status, start, end) = match range {
        Some(r) => match parse_range(r, size) {
            Some((s, e)) => (StatusCode::PARTIAL_CONTENT, s, e.min(s + MAX_SLICE - 1)),
            None if size == 0 => (StatusCode::OK, 0, 0),
            None => {
                return Response::builder()
                    .status(StatusCode::RANGE_NOT_SATISFIABLE)
                    .header(header::CONTENT_RANGE, format!("bytes */{size}"))
                    .body(Vec::new())
                    .unwrap()
            }
        },
        None if size > MAX_WHOLE => (StatusCode::PARTIAL_CONTENT, 0, MAX_SLICE.min(size) - 1),
        None => (StatusCode::OK, 0, size.saturating_sub(1)),
    };
    let body = if size == 0 {
        Vec::new()
    } else {
        match pkg.read_range(idx, start, (end - start + 1) as usize) {
            Ok(b) => b,
            Err(FormatError::NeedExportKey) => return plain(StatusCode::FORBIDDEN, "export only"),
            Err(e) => return plain(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
        }
    };
    let mut b = Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, mime)
        .header(header::ACCEPT_RANGES, "bytes")
        .header(header::CACHE_CONTROL, "no-store")
        .header("X-Content-Type-Options", "nosniff")
        .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
        .header(
            header::ACCESS_CONTROL_EXPOSE_HEADERS,
            "Content-Range, Content-Length, Accept-Ranges",
        );
    if status == StatusCode::PARTIAL_CONTENT {
        b = b.header(
            header::CONTENT_RANGE,
            format!("bytes {start}-{}/{size}", start + body.len() as u64 - 1),
        );
    }
    b.body(body).unwrap()
}

#[cfg(test)]
mod tests {
    use super::parse_range as p;
    #[test]
    fn ranges() {
        assert_eq!(p("bytes=0-", 100), Some((0, 99)));
        assert_eq!(p("bytes=10-19", 100), Some((10, 19)));
        assert_eq!(p("bytes=90-200", 100), Some((90, 99)));
        assert_eq!(p("bytes=-10", 100), Some((90, 99)));
        assert_eq!(p("bytes=100-", 100), None);
        assert_eq!(p("bytes=5-2", 100), None);
        assert_eq!(p("items=0-1", 100), None);
        assert_eq!(p("bytes=0-", 0), None);
    }
}
