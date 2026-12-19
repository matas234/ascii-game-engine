use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

use super::AssetError;

const EXPORT_SCRIPT: &str = include_str!("export_blend.py");

/// Exports a `.blend` to a `.glb` in the cache, unless an export of the same
/// file with the same script is already there.
pub fn export_glb(blend: &Path) -> Result<PathBuf, AssetError> {
    let contents =
        std::fs::read(blend).map_err(|error| AssetError::io(blend, error))?;
    let hash = fnv1a(&[EXPORT_SCRIPT.as_bytes(), &contents]);
    let folder = cache_folder(blend);
    std::fs::create_dir_all(&folder).map_err(|error| AssetError::io(&folder, error))?;
    let stem = blend.file_stem().unwrap_or_default().to_string_lossy();
    let finished = folder.join(format!("{stem}-{hash:016x}.glb"));
    if finished.is_file() {
        return Ok(finished);
    }
    run_export(blend, &finished)?;
    Ok(finished)
}

/// Writes to a temporary name first, so a crash never leaves a broken file
/// under the final name.
fn run_export(blend: &Path, finished: &Path) -> Result<(), AssetError> {
    let blender = find_blender()?;
    let unique = unique_suffix();
    let script = finished.with_extension(format!("{unique}.py"));
    std::fs::write(&script, EXPORT_SCRIPT)
        .map_err(|error| AssetError::io(&script, error))?;
    let temporary = finished.with_extension(format!("{unique}.tmp.glb"));
    let output = run_blender(&blender, blend, &script, &temporary);
    let _ = std::fs::remove_file(&script);
    let output = output.map_err(|error| AssetError::io(blend, error))?;
    if !output.status.success() || !temporary.is_file() {
        return Err(failure(blend, &output));
    }
    move_into_place(&temporary, finished)
}

fn run_blender(
    blender: &Path,
    blend: &Path,
    script: &Path,
    output: &Path,
) -> std::io::Result<std::process::Output> {
    Command::new(blender)
        .args(["--background", "--factory-startup", "--disable-autoexec"])
        .args(["--python-exit-code", "1"])
        .arg(blend)
        .arg("--python")
        .arg(script)
        .arg("--")
        .arg(output)
        .output()
}

fn move_into_place(temporary: &Path, finished: &Path) -> Result<(), AssetError> {
    // Another process may have finished the same export first.
    match std::fs::rename(temporary, finished) {
        Err(_) if finished.is_file() => std::fs::remove_file(temporary)
            .map_err(|error| AssetError::io(temporary, error)),
        result => result.map_err(|error| AssetError::io(finished, error)),
    }
}

/// Differs between processes and between threads of one process.
fn unique_suffix() -> String {
    static COUNTER: AtomicU32 = AtomicU32::new(0);
    let count = COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("{}-{count}", std::process::id())
}

fn failure(blend: &Path, output: &std::process::Output) -> AssetError {
    let text = [&output.stdout[..], &output.stderr[..]]
        .map(String::from_utf8_lossy)
        .join("\n");
    let lines: Vec<&str> = text
        .lines()
        .filter(|line| !line.trim().is_empty())
        .collect();
    let last = &lines[lines.len().saturating_sub(15)..];
    AssetError::BlenderFailed {
        path: blend.to_path_buf(),
        output: last.join("\n"),
    }
}

/// `target/asset_cache` beside the nearest `Cargo.lock` above the file, else
/// the system temp folder.
fn cache_folder(blend: &Path) -> PathBuf {
    let absolute = std::path::absolute(blend).unwrap_or_else(|_| blend.to_path_buf());
    let mut ancestors = absolute.ancestors().skip(1);
    match ancestors.find(|folder| folder.join("Cargo.lock").is_file()) {
        Some(root) => root.join("target").join("asset_cache"),
        None => std::env::temp_dir().join("asset_cache"),
    }
}

/// The `BLENDER` variable, then PATH, then the newest install.
pub fn find_blender() -> Result<PathBuf, AssetError> {
    from_environment()
        .or_else(from_path)
        .or_else(newest_install)
        .ok_or(AssetError::BlenderNotFound)
}

fn from_environment() -> Option<PathBuf> {
    let path = PathBuf::from(std::env::var_os("BLENDER")?);
    path.is_file().then_some(path)
}

fn from_path() -> Option<PathBuf> {
    let name = format!("blender{}", std::env::consts::EXE_SUFFIX);
    let folders = std::env::split_paths(&std::env::var_os("PATH")?).collect::<Vec<_>>();
    folders
        .iter()
        .map(|folder| folder.join(&name))
        .find(|path| path.is_file())
}

fn newest_install() -> Option<PathBuf> {
    let root = Path::new("C:/Program Files/Blender Foundation");
    let entries = std::fs::read_dir(root).ok()?;
    let installs = entries.filter_map(Result::ok).map(|entry| entry.path());
    let newest = installs.max_by_key(|path| version_of(path))?;
    let executable = newest.join("blender.exe");
    executable.is_file().then_some(executable)
}

/// Reads `Blender 4.10` as [4, 10], so 4.10 is newer than 4.9.
fn version_of(folder: &Path) -> Vec<u32> {
    let name = folder.file_name().unwrap_or_default().to_string_lossy();
    let numbers = name.split(|c: char| !c.is_ascii_digit());
    numbers.filter_map(|part| part.parse().ok()).collect()
}

/// A hash that stays the same between Rust versions, unlike `DefaultHasher`.
fn fnv1a(chunks: &[&[u8]]) -> u64 {
    let bytes = chunks.iter().flat_map(|chunk| chunk.iter());
    bytes.fold(0xcbf29ce484222325, |hash, &byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newer_install_wins_numerically() {
        assert!(
            version_of(Path::new("Blender 4.10"))
                > version_of(Path::new("Blender 4.9"))
        );
    }

    #[test]
    fn hash_depends_on_every_chunk() {
        assert_ne!(fnv1a(&[b"a", b"b"]), fnv1a(&[b"a", b"c"]));
        assert_eq!(fnv1a(&[b"ab"]), fnv1a(&[b"a", b"b"]));
    }
}
