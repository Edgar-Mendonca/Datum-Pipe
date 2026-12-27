//! Updates from GitHub Releases: compare versions, download the installer, check its
//! SHA-256 against SHA256SUMS.txt, then run it silently and restart.
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use tauri::{AppHandle, Emitter};

const REPO: &str = "Edgar-Mendonca/Datum-Pipe";

#[derive(Serialize)]
pub struct Info {
    current: &'static str,
    latest: Option<String>,
    beta: bool,
    available: bool,
    notes: String,
    published: String,
    url: Option<String>,
    sums: Option<String>,
    size: u64,
    page: String,
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(std::time::Duration::from_secs(10))
        .timeout_read(std::time::Duration::from_secs(30))
        .try_proxy_from_env(true)
        .user_agent(concat!("DatumPipe/", env!("CARGO_PKG_VERSION")))
        .build()
}

/// 0.3.0-beta.2 → [0, 3, 0, 0, 2]; 0.3.0 → [0, 3, 0, 1, 0], so a release beats its betas.
fn parts(v: &str) -> Vec<u64> {
    let v = v.trim_start_matches('v');
    let (main, pre) = v.split_once('-').unwrap_or((v, ""));
    let mut out: Vec<u64> = main.split('.').map(|p| p.parse().unwrap_or(0)).collect();
    out.resize(3, 0);
    out.push(pre.is_empty() as u64);
    out.push(pre.rsplit('.').next().and_then(|n| n.parse().ok()).unwrap_or(0));
    out
}

/// The newest release; with `beta`, pre-releases count too.
pub fn check(beta: bool) -> Result<Info, String> {
    let current = env!("CARGO_PKG_VERSION");
    let page = format!("https://github.com/{REPO}/releases");
    let none = |page| Info { current, latest: None, beta: false, available: false, notes: String::new(), published: String::new(), url: None, sums: None, size: 0, page };
    let url = if beta { format!("https://api.github.com/repos/{REPO}/releases?per_page=10") } else { format!("https://api.github.com/repos/{REPO}/releases/latest") };
    let rel: serde_json::Value = match agent().get(&url).call() {
        Ok(r) => {
            let v: serde_json::Value = r.into_json().map_err(|e| e.to_string())?;
            match v.as_array() {
                Some(list) => match list.iter().filter(|r| !r["draft"].as_bool().unwrap_or(false)).max_by(|a, b| parts(a["tag_name"].as_str().unwrap_or("")).cmp(&parts(b["tag_name"].as_str().unwrap_or("")))) {
                    Some(r) => r.clone(),
                    None => return Ok(none(page)),
                },
                None => v,
            }
        }
        Err(ureq::Error::Status(404, _)) => return Ok(none(page)),
        Err(ureq::Error::Status(c, _)) => return Err(format!("GitHub answered {c}. Try again later.")),
        Err(_) => return Err("Could not reach GitHub. Check your internet connection.".into()),
    };
    let latest = rel["tag_name"].as_str().unwrap_or("").trim_start_matches('v').to_string();
    let assets = rel["assets"].as_array().cloned().unwrap_or_default();
    let find = |suffix: &str| assets.iter().find(|a| a["name"].as_str().is_some_and(|n| n.to_lowercase().ends_with(suffix)));
    let exe = find("-setup.exe");
    Ok(Info {
        current,
        available: !latest.is_empty() && parts(&latest) > parts(current),
        latest: Some(latest),
        beta: rel["prerelease"].as_bool().unwrap_or(false),
        notes: rel["body"].as_str().unwrap_or("").into(),
        published: rel["published_at"].as_str().unwrap_or("").get(..10).unwrap_or("").into(),
        url: exe.and_then(|a| a["browser_download_url"].as_str()).map(Into::into),
        sums: find("sha256sums.txt").and_then(|a| a["browser_download_url"].as_str()).map(Into::into),
        size: exe.and_then(|a| a["size"].as_u64()).unwrap_or(0),
        page: rel["html_url"].as_str().map(Into::into).unwrap_or(page),
    })
}

/// The installer's name, if `url` and `sums` are an installer and the checksum list of the same
/// Datum Pipe release (0.7.26: a missing checksum list meant no check, and the two could come from
/// different places).
fn release_files(url: &str, sums: Option<&str>) -> Result<String, String> {
    let base = format!("https://github.com/{REPO}/releases/download/");
    let page = "Download the new version from the releases page instead.";
    let rest = url.strip_prefix(&base).ok_or("Updates are only installed from the Datum Pipe releases page.")?;
    let (tag, name) = rest.split_once('/').ok_or("That is not a Datum Pipe installer.")?;
    let good_name = name.starts_with("DatumPipe-") && name.ends_with("-setup.exe") && name.chars().all(|c| c.is_ascii_alphanumeric() || ".-_".contains(c));
    if !good_name || tag.is_empty() || tag.contains('/') {
        return Err("That is not a Datum Pipe installer.".into());
    }
    let Some(sums) = sums else { return Err(format!("This release has no checksum list, so it is not installed automatically. {page}")) };
    if sums != format!("{base}{tag}/SHA256SUMS.txt") {
        return Err(format!("The checksum list is not the release's own. {page}"));
    }
    Ok(name.to_string())
}

/// The SHA-256 the list gives for exactly this file name ("hash  name" or "hash *name").
fn expected(list: &str, name: &str) -> Option<String> {
    list.lines().find_map(|l| {
        let mut it = l.split_whitespace();
        let (h, n) = (it.next()?, it.next()?);
        (n.trim_start_matches('*') == name && h.len() == 64 && h.chars().all(|c| c.is_ascii_hexdigit())).then(|| h.to_ascii_lowercase())
    })
}

fn sha256_file(p: &std::path::Path) -> Result<String, String> {
    let mut f = std::fs::File::open(p).map_err(|e| e.to_string())?;
    let (mut hash, mut buf) = (Sha256::new(), vec![0u8; 1 << 16]);
    loop {
        let n = f.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        hash.update(&buf[..n]);
    }
    Ok(hash.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

pub fn install(app: &AppHandle, url: &str, sums: Option<&str>) -> Result<(), String> {
    let name = release_files(url, sums)?;
    if !cfg!(windows) {
        return Err("Automatic install is for Windows. Download the new version from the releases page.".into());
    }
    // The checksum list first: nothing is downloaded for a release that cannot be checked.
    let fail = |e: String| format!("Could not fetch the checksums: {e}");
    let list = agent().get(sums.unwrap_or_default()).call().map_err(|e| fail(e.to_string()))?.into_string().map_err(|e| fail(e.to_string()))?;
    let want = expected(&list, &name).ok_or("The release's checksum list does not list this installer, so it is not installed. Download it from the releases page instead.")?;
    // A new folder of its own in the temporary folder (0.7.26: a fixed path there could be prepared
    // by another program).
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let dir = std::env::temp_dir().join(format!("DatumPipe-update-{}-{stamp}", std::process::id()));
    std::fs::create_dir(&dir).map_err(|e| format!("Could not make a folder for the download: {e}"))?;
    let dest = dir.join(&name);
    let resp = agent().get(url).call().map_err(|e| format!("Download failed: {e}"))?;
    let total: u64 = resp.header("Content-Length").and_then(|v| v.parse().ok()).unwrap_or(0);
    let (mut src, mut file) = (resp.into_reader(), std::fs::OpenOptions::new().write(true).create_new(true).open(&dest).map_err(|e| e.to_string())?);
    let (mut hash, mut buf, mut done, mut last) = (Sha256::new(), vec![0u8; 1 << 16], 0u64, 0u64);
    loop {
        let n = src.read(&mut buf).map_err(|e| format!("Download failed: {e}"))?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        hash.update(&buf[..n]);
        done += n as u64;
        if total > 0 && done * 100 / total > last {
            last = done * 100 / total;
            let _ = app.emit("update-progress", last);
        }
    }
    drop(file);
    let got: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
    // Checked as downloaded, and again from the disk just before it runs.
    if got != want || sha256_file(&dest)? != want {
        let _ = std::fs::remove_dir_all(&dir);
        return Err("The download did not match its checksum and was deleted. Try again.".into());
    }
    let _ = app.emit("update-progress", 100u64);
    launch(&dest)?;
    app.exit(0);
    Ok(())
}

/// Waits for this process to exit, installs silently, then starts the new version.
#[cfg(windows)]
fn launch(installer: &std::path::Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let line = format!(
        "/C ping -n 3 127.0.0.1 >nul & start \"\" /wait \"{}\" /S & start \"\" \"{}\"",
        installer.display(),
        exe.display()
    );
    std::process::Command::new("cmd")
        .raw_arg(line)
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .spawn()
        .map_err(|e| format!("Could not start the installer: {e}"))?;
    Ok(())
}

#[cfg(not(windows))]
fn launch(_: &std::path::Path) -> Result<(), String> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_release_s_own_installer_and_checksums_are_taken() {
        let b = "https://github.com/Edgar-Mendonca/Datum-Pipe/releases/download/v0.7.26";
        let exe = format!("{b}/DatumPipe-0.7.26-setup.exe");
        let sums = format!("{b}/SHA256SUMS.txt");
        assert_eq!(release_files(&exe, Some(&sums)).unwrap(), "DatumPipe-0.7.26-setup.exe");
        // No checksum list: not installed (it was, unchecked).
        assert!(release_files(&exe, None).unwrap_err().contains("no checksum list"));
        // A checksum list from another release, or another place.
        assert!(release_files(&exe, Some("https://github.com/Edgar-Mendonca/Datum-Pipe/releases/download/v0.7.25/SHA256SUMS.txt")).is_err());
        assert!(release_files(&exe, Some("https://example.com/SHA256SUMS.txt")).is_err());
        // Something other than the installer.
        assert!(release_files(&format!("{b}/other.exe"), Some(&sums)).is_err());
        assert!(release_files("https://example.com/DatumPipe-0.7.26-setup.exe", Some(&sums)).is_err());
        // The hash for exactly this name: not one whose name only ends with it.
        let h1 = "a".repeat(64);
        let h2 = "b".repeat(64);
        let list = format!("{h1}  evil-DatumPipe-0.7.26-setup.exe\n{h2} *DatumPipe-0.7.26-setup.exe\n");
        assert_eq!(expected(&list, "DatumPipe-0.7.26-setup.exe").as_deref(), Some(h2.as_str()));
        assert_eq!(expected("nothing here", "DatumPipe-0.7.26-setup.exe"), None);
    }
}
