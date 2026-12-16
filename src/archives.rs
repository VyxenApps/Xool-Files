//! ZIP and RAR previews backed by Windows' archive support.
mod system;
use crate::{app::{ToastTone, XoolFiles}, i18n::tr};
use gpui::Context;
use std::{
    collections::{BTreeSet, HashMap, HashSet},
    io::{self, BufRead, BufReader, Read},
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::Arc,
};

const MAX_ENTRIES: usize = 20_000;
const CREATE_NO_WINDOW: u32 = 0x08000000;

#[derive(Clone, Debug)]
pub(crate) struct Member {
    pub path: String,
    pub name: String,
    pub size: u64,
}

pub(crate) struct Listing {
    pub members: Arc<[Member]>,
    pub truncated: bool,
    tree: HashMap<String, Vec<Node>>,
}

pub(crate) enum Node {
    Folder(String),
    File(usize),
}

impl Listing {
    pub fn visible(&self, expanded: &HashSet<String>) -> Vec<(&Node, usize)> {
        let mut stack = Vec::new();
        if let Some(roots) = self.tree.get("") { stack.extend(roots.iter().rev().map(|node| (node, 0))); }
        let mut rows = Vec::new();
        while let Some((node, depth)) = stack.pop() {
            rows.push((node, depth));
            if let Node::Folder(path) = node
                && expanded.contains(path)
                && let Some(children) = self.tree.get(path)
            {
                stack.extend(children.iter().rev().map(|child| (child, depth + 1)));
            }
        }
        rows
    }
}

#[derive(Clone)]
pub(crate) struct ArchiveDrag {
    pub archive: PathBuf,
    pub members: Arc<[Member]>,
    pub indices: Arc<[usize]>,
}

#[derive(Default)]
pub(crate) struct Selection {
    pub indices: BTreeSet<usize>,
    anchor: Option<usize>,
    pub expanded: HashSet<String>,
}

impl Selection {
    pub fn click(&mut self, index: usize, modifiers: gpui::Modifiers, listing: &Listing) {
        let anchor = self.anchor.unwrap_or(index);
        if !modifiers.control { self.indices.clear(); }
        if modifiers.shift {
            let files: Vec<_> = listing.visible(&self.expanded).into_iter()
                .filter_map(|(node, _)| if let Node::File(index) = node { Some(*index) } else { None })
                .collect();
            let start = files.iter().position(|&i| i == anchor);
            let end = files.iter().position(|&i| i == index);
            if let (Some(start), Some(end)) = (start, end) {
                self.indices.extend(&files[start.min(end)..=start.max(end)]);
            } else {
                self.indices.insert(index);
            }
        } else {
            self.anchor = Some(index);
            if !self.indices.remove(&index) { self.indices.insert(index); }
        }
    }
}

pub(crate) fn supports(path: &Path) -> bool {
    path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("zip") || ext.eq_ignore_ascii_case("rar"))
}

fn tar() -> Command {
    let root = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
    let mut command = Command::new(PathBuf::from(root).join("System32").join("tar.exe"));
    command.creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null()).stderr(Stdio::null()).stdout(Stdio::piped());
    command
}

fn table_entry(mut line: &str) -> Option<(&str, u64)> {
    // The verbose table has eight fields before the path.

    let mut size = 0;
    for field in 0..8 {
        line = line.trim_start_matches(' ');
        let end = line.find(' ')?;
        if field == 4 { size = line[..end].parse().ok()?; }
        line = &line[end..];
    }
    Some((line.strip_prefix(' ')?, size))
}

fn valid_member_path(path: &str) -> bool {
    // bsdtar escapes unusual characters in the table. Accept paths that
    // can be passed back literally, and use only the basename on disk.
    !path.starts_with('/') && !path.contains(['\\', ':'])
        && !path.chars().any(char::is_control) && path.len() <= 4096
        && path.split('/').count() <= 64 && !path.split('/').any(|part| part == "..")
}

fn parse_member(line: &str) -> Option<Member> {
    if !line.starts_with('-') { return None; }
    let (path, size) = table_entry(line)?;
    new_member(path, size)
}

fn new_member(path: &str, size: u64) -> Option<Member> {
    if !valid_member_path(path) { return None; }
    let name = path.rsplit('/').next()?;
    let device = name.split('.').next()?.trim_end().to_ascii_uppercase();
    if name.is_empty() || name.ends_with(['.', ' ']) || name.contains(['<', '>', '"', '|', '?', '*'])
        || matches!(device.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$")
        || ["COM", "LPT"].iter().any(|prefix| device.strip_prefix(prefix)
            .is_some_and(|suffix| suffix.len() == 1 && suffix.as_bytes()[0].is_ascii_digit()
                || matches!(suffix, "¹" | "²" | "³")))
    {
        return None;
    }
    Some(Member { path: path.into(), name: name.into(), size })
}

pub(crate) fn list(archive: &Path) -> io::Result<Listing> {
    if let Some(reader) = system::Reader::open(archive) {
        let mut reader = reader?;
        let mut members = Vec::new();
        let mut folders = HashSet::new();
        let mut paths = HashSet::new();
        let mut count = 0;
        while let Some((path, kind, size)) = reader.next()? {
            if count == MAX_ENTRIES { return Ok(build_listing(members, folders, true)); }
            count += 1;
            if kind == b'd' && valid_member_path(&path) {
                folders.insert(path.trim_end_matches('/').trim_start_matches("./").to_owned());
            } else if kind == b'-' && let Some(member) = new_member(&path, size)
                && paths.insert(member.path.clone())
            {
                members.push(member);
            }
        }
        return Ok(build_listing(members, folders, false));
    }
    list_with_tar(archive)
}

fn decode_tar_line(bytes: &[u8]) -> Option<String> {
    // Older Windows tar builds write their listing using the system code page.
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn MultiByteToWideChar(page: u32, flags: u32, input: *const u8, len: i32,
            output: *mut u16, capacity: i32) -> i32;
    }
    let len = i32::try_from(bytes.len()).ok()?;
    let mut buffer = vec![0u16; bytes.len()];
    let written = unsafe { MultiByteToWideChar(0, 8, bytes.as_ptr(), len, buffer.as_mut_ptr(), len) };
    (written > 0).then(|| String::from_utf16_lossy(&buffer[..written as usize]))
}

fn list_with_tar(archive: &Path) -> io::Result<Listing> {
    let mut process = tar().arg("-tvf").arg(archive).spawn()?;
    let reader = BufReader::new(process.stdout.take().unwrap());
    let mut paths = HashSet::new();
    let mut members = Vec::new();
    let mut folders = HashSet::new();
    let scan = (|| {
        for (index, line) in reader.split(b'\n').enumerate() {
            if index >= MAX_ENTRIES { return Ok(true); }
            let line = line?;
            let Some(line) = decode_tar_line(&line) else { continue };
            let line = line.trim_end_matches('\r');
            if line.starts_with('d') {
                if let Some((path, _)) = table_entry(line) && valid_member_path(path) {
                    folders.insert(path.trim_end_matches('/').trim_start_matches("./").to_owned());
                }
            } else if let Some(member) = parse_member(line) && paths.insert(member.path.clone()) {
                members.push(member);
            }
        }
        Ok::<_, io::Error>(false)
    })();
    if !matches!(scan, Ok(false)) { let _ = process.kill(); }
    let status = process.wait()?;
    let truncated = scan?;
    if !status.success() && !truncated && members.is_empty() && folders.is_empty() {
        return Err(io::Error::other("archive listing failed"));
    }
    Ok(build_listing(members, folders, truncated || !status.success()))
}

fn build_listing(members: Vec<Member>, mut folders: HashSet<String>, truncated: bool) -> Listing {
    let mut tree: HashMap<String, Vec<Node>> = HashMap::new();
    for (index, member) in members.iter().enumerate() {
        let parent = member.path.trim_start_matches("./").rsplit_once('/').map_or("", |(parent, _)| parent);
        tree.entry(parent.to_owned()).or_default().push(Node::File(index));
        if !parent.is_empty() { folders.insert(parent.to_owned()); }
    }
    let mut pending = folders.iter().cloned().collect::<Vec<_>>();
    while let Some(folder) = pending.pop() {
        if folder.is_empty() || folder == "." { continue; }
        let parent = folder.rsplit_once('/').map_or("", |(parent, _)| parent);
        if !parent.is_empty() && folders.insert(parent.to_owned()) { pending.push(parent.to_owned()); }
        tree.entry(parent.to_owned()).or_default().push(Node::Folder(folder));
    }
    for children in tree.values_mut() {
        children.sort_by_cached_key(|node| match node {
            Node::Folder(path) => (false, path.rsplit('/').next().unwrap_or(path).to_lowercase()),
            Node::File(index) => (true, members[*index].name.to_lowercase()),
        });
    }
    Listing { members: members.into(), truncated, tree }
}

fn extract_member(archive: &Path, member: &Member, destination: &Path) -> io::Result<()> {
    // Send the selected member to stdout. No archive-supplied path, link or
    // permission ever reaches the destination filesystem.
    let pattern = member.path.replace('[', "[[]").replace('?', "[?]").replace('*', "[*]");
    let mut output = tempfile::NamedTempFile::new_in(destination)?;
    let mut process = tar().arg("-xqOf").arg(archive).arg("--").arg(pattern).spawn()?;
    let mut stream = process.stdout.take().unwrap().take(member.size.saturating_add(1));
    let copied = io::copy(&mut stream, output.as_file_mut());
    if !matches!(copied, Ok(size) if size == member.size) { let _ = process.kill(); }
    drop(stream);
    if !process.wait()?.success() || copied? != member.size {
        return Err(io::Error::other("archive extraction failed"));
    }
    save_member(output, member, destination)
}

fn save_member(mut output: tempfile::NamedTempFile, member: &Member, destination: &Path) -> io::Result<()> {
    let file = Path::new(&member.name);
    for attempt in 0..=999 {
        let name = if attempt == 0 {
            member.name.clone()
        } else {
            let stem = file.file_stem().unwrap_or(file.as_os_str()).to_string_lossy();
            match file.extension() {
                Some(ext) => format!("{stem} ({attempt}).{}", ext.to_string_lossy()),
                None => format!("{stem} ({attempt})"),
            }
        };
        match output.persist_noclobber(destination.join(name)) {
            Ok(_) => return Ok(()),
            Err(error) if error.error.kind() == io::ErrorKind::AlreadyExists => output = error.file,
            Err(error) => return Err(error.error),
        }
    }
    Err(io::Error::new(io::ErrorKind::AlreadyExists, "too many files with this name"))
}

fn extract_selected(drag: &ArchiveDrag, destination: &Path) -> (usize, usize) {
    let members: Vec<_> = drag.indices.iter().filter_map(|&index| drag.members.get(index)).collect();
    let total = members.len();
    let mut done = 0;
    if let Some(reader) = system::Reader::open(&drag.archive) {
        if let Ok(mut reader) = reader {
            let mut remaining: HashMap<_, _> = members.iter().map(|&member| (member.path.as_str(), member)).collect();
            while !remaining.is_empty() {
                let Ok(Some((path, kind, size))) = reader.next() else { break };
                if kind != b'-' { continue; }
                let Some(member) = remaining.remove(path.as_str()) else { continue; };
                if size != member.size { continue; }
                let result = (|| {
                    let mut output = tempfile::NamedTempFile::new_in(destination)?;
                    let mut stream = (&mut reader).take(size.saturating_add(1));
                    if io::copy(&mut stream, output.as_file_mut())? != size {
                        return Err(io::Error::other("unexpected archive member size"));
                    }
                    save_member(output, member, destination)
                })();
                if result.is_ok() { done += 1; }
            }
        }
    } else {
        for member in members {
            if extract_member(&drag.archive, member, destination).is_ok() { done += 1; }
        }
    }
    (done, total - done)
}

impl XoolFiles {
    pub(crate) fn extract_archive_drop(&mut self, drag: ArchiveDrag, destination: PathBuf, cx: &mut Context<Self>) {
        if !destination.is_dir() || drag.indices.is_empty() { return; }
        self.toast(tr("Extrayendo archivos…", "Extracting files…"), ToastTone::Info, cx);
        cx.spawn(async move |this, cx| {
            let (done, failed) = cx.background_executor().spawn({
                let destination = destination.clone();
                async move { extract_selected(&drag, &destination) }
            }).await;
            let _ = this.update(cx, |this, cx| {
                if done > 0 { this.refresh_directories(&[destination], cx); }
                if failed > 0 {
                    this.toast(crate::localized!(format, "Extraídos: {done}. Fallidos: {failed}.",
                        "Extracted: {done}. Failed: {failed}."), ToastTone::Error, cx);
                } else {
                    this.toast(crate::localized!(format, "Archivos extraídos: {done}.",
                        "Files extracted: {done}."), ToastTone::Success, cx);
                }
            });
        }).detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zip_tree_and_selected_extraction_preserve_existing_files() {
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("source");
        let dest = temp.path().join("destination");
        std::fs::create_dir_all(source.join("Projects/Assets")).unwrap();
        std::fs::create_dir_all(source.join("Projects/Empty")).unwrap();
        std::fs::create_dir(&dest).unwrap();
        std::fs::write(source.join("Projects/Assets/note [1].txt"), b"selected contents").unwrap();
        std::fs::write(source.join("Projects/Assets/another.txt"), b"unselected contents").unwrap();
        std::fs::write(source.join("Projects/Assets/report.txt"), b"second selected file").unwrap();
        std::fs::write(dest.join("note [1].txt"), b"existing").unwrap();
        let zip = temp.path().join("example.zip");
        assert!(tar().arg("-acf").arg(&zip).arg("-C").arg(&source).arg("Projects")
            .status().unwrap().success());
        let listing = list(&zip).unwrap();
        assert_eq!(listing.visible(&HashSet::new()).len(), 1);
        let expanded = HashSet::from(["Projects".into(), "Projects/Assets".into()]);
        assert_eq!(listing.visible(&expanded).len(), 6);
        let chosen = listing.members.iter().position(|m| m.name == "note [1].txt").unwrap();
        let other = listing.members.iter().position(|m| m.name == "report.txt").unwrap();
        let mut selection = Selection { expanded, ..Selection::default() };
        selection.click(chosen, gpui::Modifiers::default(), &listing);
        selection.click(other, gpui::Modifiers { control: true, ..Default::default() }, &listing);
        let drag = ArchiveDrag { archive: zip, members: listing.members, indices: selection.indices.into_iter().collect() };
        assert_eq!(extract_selected(&drag, &dest), (2, 0));
        assert_eq!(std::fs::read(dest.join("note [1].txt")).unwrap(), b"existing");
        assert_eq!(std::fs::read(dest.join("note [1] (1).txt")).unwrap(), b"selected contents");
        assert_eq!(std::fs::read(dest.join("report.txt")).unwrap(), b"second selected file");
        assert!(!dest.join("another.txt").exists());
    }

    #[test]
    fn archive_listing_accepts_regular_files_and_rejects_unsafe_paths() {
        let header = "-rw-r--r--  0 0      0        1099 Oct. 15 19:28";
        let member = parse_member(&format!("{header} folder/hello world.txt")).unwrap();
        assert_eq!((member.name.as_str(), member.size), ("hello world.txt", 1099));
        for path in ["../escape.txt", "folder/NUL.txt", "C:/escape.txt", "test.txt:stream", "/absolute"] {
            assert!(parse_member(&format!("{header} {path}")).is_none());
        }
        assert!(parse_member("lrw-r--r--  0 0 0 0 Nov 20 11:23 link -> target").is_none());
    }
}

