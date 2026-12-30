use super::*;
use filmmeta_core::is_supported;
use std::{ffi::OsString, fs};

#[derive(Default)]
struct Scan {
    paths: Vec<PathBuf>,
    duplicates: usize,
    bad: usize,
}
fn link(m: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if m.file_attributes() & 0x400 != 0 {
            return true;
        }
    }
    m.is_symlink()
}
fn scan(roots: Vec<PathBuf>, existing: Vec<PathBuf>, recursive: bool, stop: &AtomicBool) -> Scan {
    let mut result = Scan::default();
    let mut seen: BTreeSet<_> = existing.into_iter().collect();
    let mut dirs = BTreeSet::new();
    let mut stack: Vec<_> = roots.into_iter().rev().map(|p| (p, true)).collect();
    while let Some((p, explicit)) = stack.pop() {
        if stop.load(Ordering::Relaxed) {
            break;
        }
        let Ok(meta) = fs::symlink_metadata(&p) else {
            result.bad += 1;
            continue;
        };
        if link(&meta) {
            if explicit {
                result.bad += 1
            }
            continue;
        }
        if meta.is_dir() && (explicit || recursive) {
            let Ok(abs) = p.canonicalize() else {
                result.bad += 1;
                continue;
            };
            if !dirs.insert(abs) {
                result.duplicates += 1;
                continue;
            }
            let Ok(iter) = fs::read_dir(p) else {
                result.bad += 1;
                continue;
            };
            let mut children = Vec::new();
            for child in iter {
                if stop.load(Ordering::Relaxed) {
                    return result;
                }
                match child {
                    Ok(e) => {
                        let p = e.path();
                        if recursive || is_supported(&p) {
                            children.push(p)
                        }
                    }
                    Err(_) => result.bad += 1,
                }
            }
            children.sort();
            stack.extend(children.into_iter().rev().map(|p| (p, false)));
        } else if meta.is_file() && is_supported(&p) {
            let Ok(abs) = p.canonicalize() else {
                result.bad += 1;
                continue;
            };
            if seen.insert(abs.clone()) {
                result.paths.push(abs)
            } else {
                result.duplicates += 1
            }
        }
    }
    result
}
pub(super) fn args(args: impl IntoIterator<Item = OsString>, cwd: Option<PathBuf>) -> Vec<PathBuf> {
    args.into_iter()
        .filter_map(|a| {
            let p = PathBuf::from(a);
            if p.as_os_str().is_empty() || p.to_string_lossy().starts_with('-') {
                return None;
            }
            Some(if p.is_absolute() {
                p
            } else {
                cwd.as_ref()?.join(p)
            })
        })
        .collect()
}
pub(super) fn start(s: &mut State, paths: Vec<PathBuf>) {
    s.queue.extend(paths);
    pump(s);
}
pub(super) fn pump(s: &mut State) {
    if s.busy || s.editing || s.lib.open || s.queue.is_empty() {
        return;
    }
    let Some(handle) = s.handle.clone() else {
        return;
    };
    let paths = std::mem::take(&mut s.queue);
    let existing = s.entries.iter().map(|e| e.0.clone()).collect();
    let recursive = s.recursive;
    s.busy = true;
    s.cancel = Arc::new(AtomicBool::new(false));
    let stop = s.cancel.clone();
    s.notice.clear();
    s.error.clear();
    s.results.clear();
    s.read_count = 0;
    s.read_total = 0;
    if let Err(e) = rune::task::spawn("FilmMeta import", move || {
        let Scan {
            paths,
            duplicates,
            bad,
        } = scan(paths, existing, recursive, &stop);
        let total = paths.len();
        handle.update(move |s: &mut State, _: &mut Tx| s.read_total = total);
        let mut batch = Vec::new();
        let mut last = Instant::now();
        for (i, p) in paths.into_iter().enumerate() {
            if stop.load(Ordering::Relaxed) {
                break;
            }
            let result = std::panic::catch_unwind(|| read_photo(&p))
                .unwrap_or_else(|_| Err("Metadata reader panicked".into()));
            batch.push((p, Some(result)));
            if i == 0 || batch.len() >= 64 || last.elapsed().as_millis() > 80 || i + 1 == total {
                let rows = std::mem::take(&mut batch);
                last = Instant::now();
                handle.update(move |s: &mut State, _: &mut Tx| {
                    let first = s.read_count == 0;
                    let idx = s.entries.len();
                    s.read_count += rows.len();
                    s.entries.extend(rows);
                    if first {
                        s.selected = Some(idx);
                        s.about = false;
                        s.licenses = false;
                        s.marked.clear();
                        s.anchor = None;
                        refresh_preview(s)
                    }
                });
            }
        }
        let cancelled = stop.load(Ordering::Relaxed);
        handle.update(move |s: &mut State, _: &mut Tx| {
            s.busy = false;
            s.notice = if cancelled {
                tr(s, "file.stopped")
            } else if total + duplicates + bad == 0 {
                tr(s, "file.no_supported")
            } else {
                fmt_tr(
                    s,
                    "file.summary",
                    &[
                        ("n", s.read_count.to_string()),
                        ("dup", duplicates.to_string()),
                        ("bad", bad.to_string()),
                    ],
                )
            };
            pump(s);
        });
    }) {
        s.busy = false;
        s.error = diagnostic(s, &e.to_string())
    }
}
pub(super) fn visible(s: &State) -> Vec<usize> {
    let q = s.search.text.to_lowercase();
    s.entries
        .iter()
        .enumerate()
        .filter_map(|(i, e)| (q.is_empty() || name(&e.0).to_lowercase().contains(&q)).then_some(i))
        .collect()
}
pub(super) fn select(s: &mut State, i: usize, ctrl: bool, shift: bool) {
    if s.editing || s.busy || i >= s.entries.len() {
        return;
    }
    if shift {
        let a = s.anchor.or(s.selected).unwrap_or(i);
        s.anchor = Some(a);
        if !ctrl {
            s.marked.clear()
        }
        for j in visible(s) {
            if j >= i.min(a) && j <= i.max(a) && snapshot(s, j).is_some() {
                s.marked.insert(j);
            }
        }
    } else {
        if ctrl {
            if s.marked.is_empty() {
                if let Some(a) = s.anchor.filter(|&j| snapshot(s, j).is_some()) {
                    s.marked.insert(a);
                }
            }
            toggle_mark(s, i)
        } else {
            s.marked.clear()
        }
        s.anchor = Some(i);
    }
    s.selected = Some(i);
    s.about = false;
    s.licenses = false;
    s.error.clear();
    s.notice.clear();
    refresh_preview(s);
}
pub(super) fn select_all(s: &mut State) {
    if !s.busy && !s.editing {
        s.marked = visible(s)
            .into_iter()
            .filter(|&i| snapshot(s, i).is_some())
            .collect()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn large_tree() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let sub = root.join("Плёнка 125");
        fs::create_dir(&sub).unwrap();
        fs::write(root.join("one.JPG"), b"").unwrap();
        fs::write(root.join("one.JPG.filmmeta.bak"), b"").unwrap();
        for i in 0..3000 {
            fs::write(sub.join(format!("{i}.TiF")), b"").unwrap()
        }
        #[cfg(unix)]
        std::os::unix::fs::symlink(root, sub.join("loop")).unwrap();
        let stop = AtomicBool::new(false);
        let a = scan(vec![root.into()], vec![], false, &stop);
        assert_eq!(a.paths.len(), 1);
        let b = scan(
            vec![root.into(), sub.clone(), sub.join("0.TiF")],
            a.paths,
            true,
            &stop,
        );
        assert_eq!(b.paths.len(), 3000);
        assert_eq!(b.duplicates, 3);
        stop.store(true, Ordering::Relaxed);
        assert!(scan(vec![root.into()], vec![], true, &stop)
            .paths
            .is_empty());
    }
    #[test]
    fn range() {
        let mut s = State::default();
        for i in 0..5 {
            s.entries.push((
                format!("{i}.jpg").into(),
                Some(read_photo(
                    Path::new(env!("CARGO_MANIFEST_DIR"))
                        .join("../../demo-data/empty-jpeg.jpg")
                        .as_path(),
                )),
            ))
        }
        select(&mut s, 1, false, false);
        select(&mut s, 3, true, false);
        assert_eq!(s.marked, BTreeSet::from([1, 3]));
        select(&mut s, 1, false, true);
        assert_eq!(s.marked, BTreeSet::from([1, 2, 3]));
        s.search = TextEdit::new("4.");
        select_all(&mut s);
        assert_eq!(s.marked, BTreeSet::from([4]));
    }
    #[test]
    fn queue_during_edit() {
        let mut s = State::default();
        s.editing = true;
        let dir = std::env::current_dir().unwrap();
        start(
            &mut s,
            args(
                ["путь с пробелом.jpg".into()].into_iter(),
                Some(dir.clone()),
            ),
        );
        assert_eq!(s.queue, vec![dir.join("путь с пробелом.jpg")]);
        assert!(s.editing && s.backup);
    }
}
