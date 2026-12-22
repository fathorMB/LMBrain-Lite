//! The pictures, sounds and videos of `look/` that the pages show (#114).

use std::{
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
};

/// The largest part of one answer to a range request. The player asks for the
/// next part, thus the app never has a full video in the memory.
const MAX_PART: u64 = 4 * 1024 * 1024;

/// One answer of the protocol: the bytes, and their place when the request
/// had a range.
#[derive(Debug, PartialEq, Eq)]
pub struct LookMedia {
    pub mime: &'static str,
    pub content: Vec<u8>,
    /// The first byte, the last byte and the size of the file.
    pub range: Option<(u64, u64, u64)>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum LookMediaError {
    Refused(String),
    /// The range is not in the file. The value is the size of the file.
    Range(u64),
}

fn refused(error: impl ToString) -> LookMediaError {
    LookMediaError::Refused(error.to_string())
}

fn mime_type(path: &Path) -> Option<&'static str> {
    let extension = path.extension()?.to_str()?.to_ascii_lowercase();
    Some(match extension.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "wav" => "audio/wav",
        "mp3" => "audio/mpeg",
        "ogg" | "oga" | "opus" => "audio/ogg",
        "flac" => "audio/flac",
        "m4a" => "audio/mp4",
        "mp4" | "m4v" => "video/mp4",
        "webm" => "video/webm",
        _ => return None,
    })
}

/// The file of a request path. Only `.lmbrain-lite/look/` is served.
fn resolve(root: &Path, uri_path: &str) -> Result<PathBuf, LookMediaError> {
    let decoded = percent_encoding::percent_decode_str(uri_path)
        .decode_utf8()
        .map_err(refused)?;
    let path = decoded.trim_start_matches('/');
    if !path.starts_with(".lmbrain-lite/look/") || path.split('/').any(|part| part == "..") {
        return Err(refused("The file must be under .lmbrain-lite/look/"));
    }
    let resolved = root.join(path).canonicalize().map_err(refused)?;
    if !resolved.starts_with(root.join(".lmbrain-lite/look")) || !resolved.is_file() {
        return Err(refused("The file is outside the look directory"));
    }
    Ok(resolved)
}

/// The first and the last byte of a `Range` header with one range. `None`
/// for a header that this protocol does not read: the answer is then the
/// full file, as HTTP permits.
fn parse_range(header: &str, size: u64) -> Option<Result<(u64, u64), LookMediaError>> {
    let (first, last) = header.trim().strip_prefix("bytes=")?.split_once('-')?;
    let last_byte = size.saturating_sub(1);
    let (start, end) = if first.is_empty() {
        // `bytes=-500`: the last 500 bytes.
        let length: u64 = last.parse().ok()?;
        if length == 0 {
            return Some(Err(LookMediaError::Range(size)));
        }
        (size.saturating_sub(length), last_byte)
    } else {
        let start: u64 = first.parse().ok()?;
        let end = if last.is_empty() {
            last_byte
        } else {
            last.parse::<u64>().ok()?.min(last_byte)
        };
        (start, end)
    };
    if size == 0 || start > end {
        return Some(Err(LookMediaError::Range(size)));
    }
    Some(Ok((start, end.min(start.saturating_add(MAX_PART - 1)))))
}

pub fn read_look_media(
    root: &Path,
    uri_path: &str,
    range: Option<&str>,
) -> Result<LookMedia, LookMediaError> {
    let path = resolve(root, uri_path)?;
    let mime = mime_type(&path)
        .ok_or_else(|| refused("The look file is not a supported picture, sound or video"))?;
    let mut file = File::open(&path).map_err(refused)?;
    let size = file.metadata().map_err(refused)?.len();
    let mut content = Vec::new();
    let range = match range.and_then(|header| parse_range(header, size)) {
        Some(part) => {
            let (start, end) = part?;
            file.seek(SeekFrom::Start(start)).map_err(refused)?;
            file.take(end - start + 1)
                .read_to_end(&mut content)
                .map_err(refused)?;
            Some((start, end, size))
        }
        None => {
            file.read_to_end(&mut content).map_err(refused)?;
            None
        }
    };
    Ok(LookMedia {
        mime,
        content,
        range,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn root() -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        fs::create_dir_all(root.join(".lmbrain-lite/look/captures")).unwrap();
        fs::write(root.join(".lmbrain-lite/LOG.md"), "# Log").unwrap();
        fs::write(
            root.join(".lmbrain-lite/look/captures/wave one.WAV"),
            "0123456789",
        )
        .unwrap();
        fs::write(root.join(".lmbrain-lite/look/captures/notes.txt"), "x").unwrap();
        (dir, root)
    }

    const WAVE: &str = "/.lmbrain-lite/look/captures/wave%20one.WAV";

    #[test]
    fn a_sound_is_served_full_or_in_parts() {
        let (_dir, root) = root();
        let full = read_look_media(&root, WAVE, None).unwrap();
        assert_eq!((full.mime, full.range), ("audio/wav", None));
        assert_eq!(full.content, b"0123456789");
        for (header, content, range) in [
            ("bytes=0-", &b"0123456789"[..], (0, 9, 10)),
            ("bytes=2-4", b"234", (2, 4, 10)),
            ("bytes=8-99", b"89", (8, 9, 10)),
            ("bytes=-3", b"789", (7, 9, 10)),
        ] {
            let part = read_look_media(&root, WAVE, Some(header)).unwrap();
            assert_eq!(part.content, content, "{header}");
            assert_eq!(part.range, Some(range), "{header}");
        }
        for header in ["bytes=10-", "bytes=5-4", "bytes=-0"] {
            assert_eq!(
                read_look_media(&root, WAVE, Some(header)),
                Err(LookMediaError::Range(10)),
                "{header}"
            );
        }
        // A header that is not one byte range gives the full file.
        for header in ["bytes=0-1,4-5", "lines=1-2", "bytes=a-b"] {
            let full = read_look_media(&root, WAVE, Some(header)).unwrap();
            assert_eq!((full.content.len(), full.range), (10, None), "{header}");
        }
    }

    /// `lite_look_review` accepts these formats, so the app must serve them.
    #[test]
    fn each_accepted_format_has_a_type() {
        for extension in lmbrain_core::look_board::LOOK_MEDIA_EXTENSIONS {
            let path = format!("file.{extension}");
            assert!(mime_type(Path::new(&path)).is_some(), "{extension}");
        }
    }

    #[test]
    fn a_long_part_has_a_limit() {
        assert_eq!(
            parse_range("bytes=100-", 100 * MAX_PART),
            Some(Ok((100, 100 + MAX_PART - 1)))
        );
    }

    #[test]
    fn only_media_files_of_the_look_folder_are_served() {
        let (_dir, root) = root();
        for path in [
            "/.lmbrain-lite/LOG.md",
            "/.lmbrain-lite/look/../LOG.md",
            "/.lmbrain-lite/look/%2e%2e/LOG.md",
            "/.lmbrain-lite/look/captures/notes.txt",
            "/.lmbrain-lite/look/captures/missing.wav",
            "/.lmbrain-lite/look/captures",
        ] {
            assert!(
                matches!(
                    read_look_media(&root, path, None),
                    Err(LookMediaError::Refused(_))
                ),
                "{path}"
            );
        }
    }
}
