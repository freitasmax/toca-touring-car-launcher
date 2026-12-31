//! Tiny made-up discs for the tests here and in the installers.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::{env, fs, process};

use crate::SECTOR;
use crate::image::{RAW, SYNC};

/// A folder of the test's own, removed when it ends.
pub struct Folder(pub PathBuf);

impl Folder {
    pub fn new(tag: &str) -> Folder {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir = env::temp_dir().join(format!("disc-image-{}-{n}-{tag}", process::id()));
        fs::create_dir_all(&dir).expect("a temp folder");
        Folder(dir)
    }

    pub fn write(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.0.join(name);
        fs::write(&path, bytes).expect("a test file");
        path
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    Iso,
    Mode1,
    Mode2,
    NoHeader,
}

/// A disc named TEST with these files (an empty folder ends in `/`), under Joliet names.
pub fn image(files: &[(&str, &[u8])], style: Style) -> Vec<u8> {
    let data = build(files, true);
    if style == Style::Iso {
        return data;
    }
    let mut out = Vec::new();
    for sector in data.chunks(SECTOR) {
        let start = out.len();
        if style != Style::NoHeader {
            out.extend(SYNC);
            out.extend([0, 2, 0, if style == Style::Mode1 { 1 } else { 2 }]);
        }
        if style != Style::Mode1 {
            out.extend([0, 0, 8, 0, 0, 0, 8, 0]);
        }
        out.extend(sector);
        out.resize(
            start
                + if style == Style::NoHeader {
                    RAW - 16
                } else {
                    RAW
                },
            0,
        );
    }
    out
}

/// The same as an ISO with the short names only.
pub fn short_image(files: &[(&str, &[u8])]) -> Vec<u8> {
    build(files, false)
}

fn build(files: &[(&str, &[u8])], joliet: bool) -> Vec<u8> {
    // Each folder's children: a name, and a file's number or a folder's path.
    let mut folders: BTreeMap<String, Vec<(String, Option<usize>)>> = BTreeMap::new();
    folders.insert(String::new(), Vec::new());
    for (i, (path, _)) in files.iter().enumerate() {
        let mut parent = String::new();
        let mut parts = path.split('/').peekable();
        while let Some(part) = parts.next() {
            let last = parts.peek().is_none();
            let list = folders.entry(parent.clone()).or_default();
            if last && part.is_empty() {
                continue;
            } else if last {
                list.push((part.to_owned(), Some(i)));
            } else {
                if !list.iter().any(|(n, f)| n == part && f.is_none()) {
                    list.push((part.to_owned(), None));
                }
                if !parent.is_empty() {
                    parent.push('/');
                }
                parent.push_str(part);
            }
        }
    }
    let mut next = 20u32;
    let mut place = |bytes: usize| {
        let at = next;
        next += bytes.div_ceil(SECTOR).max(1) as u32;
        at
    };
    // Four sectors a folder are plenty here.
    let tables: BTreeMap<&String, u32> = folders.keys().map(|k| (k, place(4 * SECTOR))).collect();
    let data: Vec<u32> = files.iter().map(|(_, b)| place(b.len())).collect();
    let mut out = vec![0u8; next as usize * SECTOR];
    let record = |name: &[u8], at: u32, size: u32, folder: bool| {
        let mut r = vec![0u8; 33];
        r[2..6].copy_from_slice(&at.to_le_bytes());
        r[10..14].copy_from_slice(&size.to_le_bytes());
        r[25] = if folder { 2 } else { 0 };
        r[32] = name.len() as u8;
        r.extend(name);
        if r.len() % 2 == 1 {
            r.push(0);
        }
        r[0] = r.len() as u8;
        r
    };
    for (path, children) in &folders {
        let table_size = 4 * SECTOR as u32;
        let mut records = vec![
            record(&[0], tables[path], table_size, true),
            record(&[1], 20, table_size, true),
        ];
        let mut sorted = children.clone();
        sorted.sort();
        for (name, file) in &sorted {
            let stored: Vec<u8> = match (joliet, file) {
                (true, Some(_)) => format!("{name};1")
                    .encode_utf16()
                    .flat_map(u16::to_be_bytes)
                    .collect(),
                (true, None) => name.encode_utf16().flat_map(u16::to_be_bytes).collect(),
                (false, Some(_)) if !name.contains('.') => format!("{name}.;1").into_bytes(),
                (false, Some(_)) => format!("{name};1").into_bytes(),
                (false, None) => name.clone().into_bytes(),
            };
            records.push(match file {
                Some(i) => record(&stored, data[*i], files[*i].1.len() as u32, false),
                None => {
                    let child = if path.is_empty() {
                        name.clone()
                    } else {
                        format!("{path}/{name}")
                    };
                    record(&stored, tables[&child], table_size, true)
                }
            });
        }
        let mut at = tables[path] as usize * SECTOR;
        for r in records {
            if at % SECTOR + r.len() > SECTOR {
                at = at.next_multiple_of(SECTOR);
            }
            out[at..at + r.len()].copy_from_slice(&r);
            at += r.len();
        }
    }
    for (i, (_, bytes)) in files.iter().enumerate() {
        let at = data[i] as usize * SECTOR;
        out[at..at + bytes.len()].copy_from_slice(bytes);
    }
    let mut descriptor = |sector: usize, kind: u8, root: Option<u32>| {
        let d = &mut out[sector * SECTOR..(sector + 1) * SECTOR];
        d[0] = kind;
        d[1..6].copy_from_slice(b"CD001");
        d[6] = 1;
        if let Some(root) = root {
            d[40..72].fill(b' ');
            d[40..44].copy_from_slice(b"TEST");
            d[128..130].copy_from_slice(&(SECTOR as u16).to_le_bytes());
            if kind == 2 {
                d[88..91].copy_from_slice(b"%/E");
            }
            let r = record(&[0], root, 4 * SECTOR as u32, true);
            d[156..156 + r.len()].copy_from_slice(&r);
        }
    };
    let root = tables[&String::new()];
    descriptor(16, 1, Some(root));
    if joliet {
        descriptor(17, 2, Some(root));
        descriptor(18, 255, None);
    } else {
        descriptor(17, 255, None);
    }
    out
}
