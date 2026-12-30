use super::*;
use serde_json::{json, Value as V};
use std::{fs, io::Write};
type R<T> = Result<T, String>;
const K: [&str; 6] = [
    "films",
    "cameras",
    "lenses",
    "scanners",
    "developments",
    "presets",
];
const ROLE: [&str; 6] = ["film", "camera", "lens", "scanner", "development", ""];
fn file(k: usize) -> &'static str {
    if k == 5 {
        "presets.json"
    } else {
        "library.json"
    }
}
fn empty() -> V {
    json!({"version":1,"films":[],"cameras":[],"lenses":[],"scanners":[],"developments":[],"presets":[]})
}
pub(super) struct Library {
    pub open: bool,
    root: Option<PathBuf>,
    data: V,
    kind: usize,
    query: TextEdit,
    fields: BTreeMap<String, TextEdit>,
    index: Option<usize>,
    deleting: Option<usize>,
    msg: String,
    blocked: bool,
    pub visible: Option<BTreeSet<String>>,
    prefs: V,
    settings_bad: bool,
}
impl Default for Library {
    fn default() -> Self {
        Self {
            open: false,
            root: None,
            data: empty(),
            kind: 0,
            query: TextEdit::new(""),
            fields: BTreeMap::new(),
            index: None,
            deleting: None,
            msg: String::new(),
            blocked: false,
            visible: None,
            prefs: json!({}),
            settings_bad: false,
        }
    }
}
fn read(p: &Path) -> R<V> {
    let bytes = fs::read(p).map_err(|e| e.to_string())?;
    serde_json::from_slice(&bytes).map_err(|e| format!("{}: {e}", p.display()))
}
fn atomic(p: &Path, v: &V, new: bool) -> R<()> {
    let dir = p.parent().ok_or("error.settings")?;
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let mut tmp = tempfile::NamedTempFile::new_in(dir).map_err(|e| e.to_string())?;
    serde_json::to_writer_pretty(&mut tmp, v).map_err(|e| e.to_string())?;
    tmp.flush()
        .and_then(|_| tmp.as_file().sync_all())
        .map_err(|e| e.to_string())?;
    if new {
        tmp.persist_noclobber(p)
    } else {
        tmp.persist(p)
    }
    .map_err(|e| e.to_string())?;
    Ok(())
}
fn store(dir: &Path, name: &str, v: &V) -> R<()> {
    let path = dir.join(name);
    if path.try_exists().map_err(|e| e.to_string())? {
        let old = read(&path)?;
        if old == *v {
            return Ok(());
        }
        atomic(&dir.join("backups").join(name), &old, false)?;
    }
    atomic(&path, v, false)
}
fn document(data: &V, k: usize) -> V {
    let mut v = json!({"version":1});
    for (i, key) in K.iter().enumerate() {
        if file(i) == file(k) {
            v[*key] = data[*key].clone()
        }
    }
    v
}
fn key(k: usize, f: &filmmeta_core::FieldDefinition) -> String {
    if k == 5 {
        f.id.clone()
    } else {
        f.field.clone()
    }
}
fn validate(k: usize, row: &V) -> R<V> {
    let mut v = json!({});
    for (a, b) in row.as_object().ok_or("error.library_entry")? {
        if !(k == 5 && a == "title")
            && !catalog()
                .iter()
                .any(|f| (k == 5 || f.role == ROLE[k]) && key(k, f) == *a)
        {
            return Err(format!("{}: {a}", K[k]));
        }
        let x = match b {
            V::String(x) => x.trim().to_owned(),
            V::Number(n) => n.to_string(),
            _ => return Err("error.library_entry".into()),
        };
        if x.is_empty() {
            continue;
        }
        match a.rsplit('.').next().unwrap() {
            "iso" => {
                let n = x
                    .parse::<u16>()
                    .ok()
                    .filter(|n| *n > 0)
                    .ok_or("error.iso")?;
                v[a] = json!(n)
            }
            "grain" | "number" if !x.bytes().all(|b| b.is_ascii_digit()) => {
                return Err("error.integer".into())
            }
            _ => v[a] = V::String(x),
        }
    }
    if k < 4 && (v["manufacturer"].is_null() || v[if k == 0 { "name" } else { "model" }].is_null())
    {
        return Err("error.preset_name".into());
    }
    if k == 4 && v["name"].is_null() && v["lab"].is_null() {
        return Err("lib.developer".into());
    }
    if k == 5 && (v["title"].is_null() || v.as_object().unwrap().len() < 2) {
        return Err("lib.need".into());
    }
    Ok(v)
}
fn merge(data: &mut V, v: &V, k: usize) -> R<usize> {
    if v["version"] != 1 {
        return Err("error.library_format".into());
    }
    let mut out = data.clone();
    let mut n = 0;
    for (i, a) in K.iter().enumerate() {
        if file(i) != file(k) || i == 4 && v.get(*a).is_none() {
            continue;
        }
        for row in v[*a].as_array().ok_or("error.library_format")? {
            let item = validate(i, row)?;
            let list = out[*a].as_array_mut().unwrap();
            if !list.contains(&item) {
                list.push(item);
                n += 1
            }
        }
    }
    *data = out;
    Ok(n)
}
fn legacy(dir: &Path) -> Vec<PathBuf> {
    let mut dirs = vec![dir.join("FilmMeta")];
    #[cfg(target_os = "linux")]
    if let Some(base) = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
    {
        let p = base.join("FilmMeta");
        dirs.push(p.join("FilmMeta"));
        dirs.push(p);
    }
    dirs
}
fn load_items(lib: &mut Library, dir: &Path) -> R<()> {
    for k in [0, 5] {
        let path = dir.join(file(k));
        let src = if path.try_exists().map_err(|e| e.to_string())? {
            path.clone()
        } else if k == 0 {
            let Some(old) = legacy(dir)
                .iter()
                .map(|d| d.join(file(k)))
                .find(|p| p.is_file())
            else {
                continue;
            };
            old
        } else {
            continue;
        };
        merge(&mut lib.data, &read(&src)?, k)?;
        if src != path {
            atomic(&path, &document(&lib.data, k), true)?
        }
    }
    Ok(())
}
pub(super) fn load(s: &mut State) {
    let Some(dir) = preview_settings_path().and_then(|p| p.parent().map(Path::to_owned)) else {
        return;
    };
    s.lib.root = Some(dir.clone());
    if let Err(e) = load_items(&mut s.lib, &dir) {
        s.lib.blocked = true;
        s.lib.msg = diagnostic(s, &e);
        s.error = s.lib.msg.clone()
    }
    let path = dir.join("settings.json");
    let mut v = json!({});
    let mut paths = vec![path.clone(), dir.join("rune-preview.json")];
    paths.extend(legacy(&dir).iter().map(|p| p.join("settings.json")));
    for p in paths {
        if !p.exists() {
            continue;
        }
        match read(&p) {
            Ok(obj) if obj.is_object() && obj.get("version").is_none_or(|a| a == 1) => {
                for (a, b) in obj.as_object().unwrap() {
                    if v.get(a).is_none() {
                        v[a] = b.clone()
                    }
                }
                if p == path {
                    break;
                }
            }
            _ => {
                s.error = format!("{} {}", tr(s, "error.settings"), p.display());
                s.lib.settings_bad = true;
                return;
            }
        }
    }
    let configured =
        v["language"]
            .as_str()
            .unwrap_or(if v["english"] == true { "en" } else { "ru" });
    s.language = LANGUAGES
        .iter()
        .find(|(id, _, _)| *id == configured)
        .map(|(id, _, _)| *id)
        .unwrap_or("ru");
    s.dark = v["dark"].as_bool().unwrap_or(v["theme"] == "dark");
    s.preview_open = v["open"] == true;
    s.preview_width = v["width"].as_f64().unwrap_or(320.).clamp(240., 440.) as f32;
    s.backup=v["backup_originals"].as_bool().unwrap_or(true);
    s.recursive=v["recursive"].as_bool().unwrap_or(false);
    s.analog = v["analog_exif"] == true;
    s.standard = v["standard_exif"] == true;
    s.lib.visible = v["visible_fields"].as_array().map(|a| {
        a.iter()
            .filter_map(|x| x.as_str().map(String::from))
            .collect()
    });
    s.lib.prefs = v;
    if !path.exists() {
        save_settings(s)
    }
}
pub(super) fn save_settings(s: &mut State) {
    let Some(dir) = &s.lib.root else { return };
    if s.lib.settings_bad {
        return;
    }
    let mut v = s.lib.prefs.clone();
    let opts = json!({"version":1,"backup_originals":s.backup,"recursive":s.recursive,"language":s.language,"theme":if s.dark{"dark"}else{"light"},"dark":s.dark,"open":s.preview_open,"width":s.preview_width,"analog_exif":s.analog,"standard_exif":s.standard});
    v.as_object_mut()
        .unwrap()
        .extend(opts.as_object().unwrap().clone());
    if let Err(e) = store(dir, "settings.json", &v) {
        s.error = diagnostic(s, &e)
    }
}
fn value(v: &V) -> String {
    match v {
        V::String(x) => x.clone(),
        V::Number(n) => n.to_string(),
        _ => String::new(),
    }
}
fn label(row: &V) -> String {
    [
        "title",
        "manufacturer",
        "name",
        "model",
        "iso",
        "serial",
        "alias",
        "lab",
        "dilution",
        "time",
        "software",
    ]
    .iter()
    .map(|a| {
        if *a == "iso" && !row[*a].is_null() {
            format!("ISO {}", row[*a])
        } else {
            value(&row[*a])
        }
    })
    .filter(|x| !x.is_empty())
    .collect::<Vec<_>>()
    .join(" ")
}
fn commit(lib: &mut Library, candidate: V) -> R<()> {
    if lib.blocked {
        return Err("error.library_format".into());
    }
    let dir = lib.root.as_ref().ok_or("error.settings")?;
    let k = lib.kind;
    let path = dir.join(file(k));
    if path.exists() {
        let mut disk = empty();
        merge(&mut disk, &read(&path)?, k)?;
        if document(&disk, k) != document(&lib.data, k) {
            return Err("lib.conflict".into());
        }
    }
    store(dir, file(k), &document(&candidate, k))?;
    lib.data = candidate;
    Ok(())
}
fn reset(lib: &mut Library) {
    lib.fields.clear();
    lib.index = None;
    lib.deleting = None;
    lib.msg.clear();
    lib.query = TextEdit::new("")
}
fn form(s: &mut State, index: Option<usize>) {
    let l = &mut s.lib;
    reset(l);
    l.index = index;
    let k = l.kind;
    let old = index.map(|i| &l.data[K[k]][i]);
    if k == 5 {
        l.fields.insert(
            "title".into(),
            TextEdit::new(&old.map(|r| value(&r["title"])).unwrap_or_default()),
        );
    }
    for f in catalog().iter().filter(|f| k == 5 || f.role == ROLE[k]) {
        let a = key(k, f);
        let x = if let Some(row) = old {
            value(&row[&a])
        } else if s.editing
            && !s.remove.contains(&f.id)
            && (s.targets.len() == 1 || s.apply.contains(&f.id))
            && (s.method.is_empty() && s.targets.len() > 1 || active_role(&f.role, &s.method))
        {
            s.draft
                .get(&f.id)
                .map(|v| v.text.clone())
                .unwrap_or_default()
        } else {
            String::new()
        };
        l.fields.insert(a, TextEdit::new(&x));
    }
}
fn change(s: &mut State, delete: Option<usize>) -> R<()> {
    let l = &mut s.lib;
    let k = l.kind;
    let mut data = l.data.clone();
    let rows = data[K[k]].as_array_mut().unwrap();
    if let Some(i) = delete {
        rows.remove(i);
    } else {
        let raw: V = l
            .fields
            .iter()
            .map(|(a, x)| (a.clone(), json!(x.text)))
            .collect();
        let item = validate(k, &raw)?;
        if rows
            .iter()
            .enumerate()
            .any(|(i, r)| Some(i) != l.index && *r == item)
        {
            return Err("error.duplicate".into());
        }
        if let Some(i) = l.index {
            rows[i] = item
        } else {
            rows.push(item)
        }
    }
    commit(l, data)?;
    reset(l);
    Ok(())
}
fn apply(s: &mut State, i: usize, copy: bool) {
    let k = s.lib.kind;
    if !s.editing {
        edit(s)
    }
    if !s.editing {
        return;
    }
    let row = &s.lib.data[K[k]][i];
    let role = if copy {
        format!("copy_{}", ROLE[k])
    } else {
        ROLE[k].into()
    };
    let mut count = 0;
    let mut skipped = 0;
    for f in catalog().iter().filter(|f| k == 5 || f.role == role) {
        let x = value(&row[&key(k, f)]);
        if x.is_empty() {
            continue;
        }
        if !(s.targets.len() > 1 && s.method.is_empty()) && !active_role(&f.role, &s.method) {
            skipped += 1;
            continue;
        }
        s.draft.insert(f.id.clone(), TextEdit::new(&x));
        s.apply.insert(f.id.clone());
        s.remove.remove(&f.id);
        s.mixed.remove(&f.id);
        count += 1;
    }
    if count == 0 {
        s.lib.msg = tr(s, "lib.inactive");
        return;
    }
    s.lib.open = false;
    s.notice = fmt_tr(
        s,
        "lib.done",
        &[("n", count.to_string()), ("skip", skipped.to_string())],
    );
}
fn transfer(s: &mut State, tx: &mut Tx, export: bool) {
    let k = s.lib.kind;
    let options = FileDialogOptions {
        title: format!(
            "{} · {}",
            tr(s, if export { "lib.export" } else { "lib.import" }),
            file(k)
        ),
        ..Default::default()
    }
    .filter("JSON", &["json"]);
    if export {
        let data = document(&s.lib.data, k);
        tx.save_file(options, move |s: &mut State, res, _| match res {
            Ok(Some(mut p)) => {
                if p.extension().is_none() {
                    p.set_extension("json");
                }
                s.lib.msg = match atomic(&p, &data, true) {
                    Ok(()) => p.display().to_string(),
                    Err(e) => diagnostic(s, &e),
                }
            }
            Err(e) => s.lib.msg = diagnostic(s, &e.to_string()),
            _ => {}
        })
    } else {
        tx.open_file(options, move |s: &mut State, res, _| match res {
            Ok(Some(p)) if s.lib.kind == k && s.lib.open && s.lib.fields.is_empty() => {
                let mut data = s.lib.data.clone();
                let result = read(&p)
                    .and_then(|v| merge(&mut data, &v, k))
                    .and_then(|n| {
                        if n > 0 {
                            commit(&mut s.lib, data)?
                        }
                        Ok(n)
                    });
                s.lib.msg = match result {
                    Ok(n) => fmt_tr(s, "lib.added", &[("n", n.to_string())]),
                    Err(e) => diagnostic(s, &e),
                }
            }
            Err(e) => s.lib.msg = diagnostic(s, &e.to_string()),
            _ => {}
        })
    }
}
pub(super) fn open(s: &mut State) {
    if !s.busy && s.pending.is_none() {
        s.lib.open = true;
        s.lib.deleting = None;
    }
}
fn input(s: &State, t: Theme, id: String, title: String) -> El {
    let field = &s.lib.fields[&id];
    row()
        .w_full()
        .center_y()
        .gap(10.)
        .child(
            text(title.clone())
                .w(200.)
                .wrap()
                .font(type_::LABEL)
                .color(t.text_secondary),
        )
        .child(
            text_input(field, type_::BODY)
                .key(format!("lib-field-{id}"))
                .label(title)
                .color(t.text)
                .w(0.)
                .grow(1.)
                .h(32.)
                .px(9.)
                .radius(5.)
                .fill(t.bg)
                .border(1., t.card_border)
                .on_edit(move |s: &mut State| s.lib.fields.get_mut(&id).unwrap()),
        )
}
pub(super) fn view(s: &State, t: Theme) -> El {
    let l = &s.lib;
    let k = l.kind;
    let editing = !l.fields.is_empty();
    let mut side = col().w(218.).h_full().padding(16.).gap(8.).child(
        text(tr(s, "library.title"))
            .font(type_::TITLE)
            .color(t.text),
    );
    for (i, a) in K.iter().enumerate() {
        side = side.child(
            button(
                &format!("lib-kind-{i}"),
                format!(
                    "{}  ·  {}",
                    tr(s, &format!("list.{a}")),
                    l.data[*a].as_array().unwrap().len()
                ),
                t,
                k == i,
            )
            .w_full()
            .disabled(editing)
            .on_press(move |s: &mut State| {
                reset(&mut s.lib);
                s.lib.kind = i
            }),
        )
    }
    side = side.child(el().grow(1.)).child(
        button("lib-close", tr(s, "about.close"), t, false)
            .disabled(editing)
            .on_press(|s: &mut State| s.lib.open = false),
    );
    let mut body = col()
        .h_full()
        .w(0.)
        .grow(1.)
        .fill(t.card)
        .padding(18.)
        .gap(10.);
    let mut list = col()
        .w_full()
        .gap(8.)
        .grow(1.)
        .min_h(0.)
        .scroll(ScrollSpec::default());
    if editing {
        body = body.child(
            row()
                .w_full()
                .center_y()
                .gap(8.)
                .child(
                    text(tr(
                        s,
                        if l.index.is_some() {
                            "library.edit_title"
                        } else {
                            "library.add_title"
                        },
                    ))
                    .font(type_::TITLE)
                    .color(t.text),
                )
                .child(el().grow(1.))
                .child(
                    button("lib-cancel", tr(s, "button.cancel"), t, false)
                        .on_press(|s: &mut State| reset(&mut s.lib)),
                )
                .child(button("lib-save", tr(s, "button.save"), t, true).on_press(
                    |s: &mut State| {
                        if let Err(e) = change(s, None) {
                            s.lib.msg = diagnostic(s, &e)
                        }
                    },
                )),
        );
        if k == 5 {
            list = list.child(input(s, t, "title".into(), tr(s, "lib.title")))
        }
        let mut prev = "";
        for f in catalog().iter().filter(|f| k == 5 || f.role == ROLE[k]) {
            if prev != f.role {
                prev = &f.role;
                list = list.child(
                    text(tr(s, &format!("role.{prev}")))
                        .font(type_::TITLE)
                        .color(t.text),
                )
            }
            list = list.child(input(s, t, key(k, f), tr(s, &f.label_key)))
        }
    } else {
        body = body.child(
            row()
                .w_full()
                .gap(8.)
                .center_y()
                .child(
                    text(tr(s, &format!("list.{}", K[k])))
                        .font(type_::TITLE)
                        .color(t.text),
                )
                .child(el().grow(1.))
                .child(
                    button("lib-import", tr(s, "lib.import"), t, false)
                        .disabled(l.blocked)
                        .on_press(|s: &mut State, tx: &mut Tx| transfer(s, tx, false)),
                )
                .child(
                    button("lib-export", tr(s, "lib.export"), t, false)
                        .disabled(l.blocked)
                        .on_press(|s: &mut State, tx: &mut Tx| transfer(s, tx, true)),
                )
                .child(
                    button("lib-add", tr(s, "library.add"), t, true)
                        .disabled(l.blocked)
                        .on_press(|s: &mut State| form(s, None)),
                ),
        );
        if let Some(dir) = &l.root {
            body = body.child(
                text(dir.join(file(k)).display().to_string())
                    .font(type_::LABEL)
                    .color(t.text_secondary)
                    .w_full()
                    .wrap_anywhere(),
            )
        }
        body = body.child(
            text_input(&l.query, type_::BODY)
                .key("lib-search")
                .label(tr(s, "lib.search"))
                .placeholder(tr(s, "lib.search"), t.text_secondary)
                .color(t.text)
                .w_full()
                .h(34.)
                .px(10.)
                .radius(6.)
                .fill(t.bg)
                .border(1., t.card_border)
                .on_edit(|s: &mut State| &mut s.lib.query),
        );
        let q = l.query.text.to_lowercase();
        let mut n = 0;
        for (i, r) in l.data[K[k]].as_array().unwrap().iter().enumerate() {
            if !r
                .as_object()
                .unwrap()
                .values()
                .any(|x| value(x).to_lowercase().contains(&q))
            {
                continue;
            }
            n += 1;
            let mut buttons = row().w_full().gap(6.).center_y();
            if l.deleting == Some(i) {
                buttons = buttons
                    .child(
                        button("lib-no", tr(s, "button.cancel"), t, false)
                            .on_press(|s: &mut State| s.lib.deleting = None),
                    )
                    .child(button("lib-yes", tr(s, "lib.confirm"), t, true).on_press(
                        move |s: &mut State| {
                            if let Err(e) = change(s, Some(i)) {
                                s.lib.msg = diagnostic(s, &e)
                            }
                        },
                    ));
            } else {
                if s.editing || !targets(s).is_empty() {
                    buttons = buttons.child(
                        button(&format!("lib-use-{i}"), tr(s, "lib.apply"), t, true)
                            .on_press(move |s: &mut State| apply(s, i, false)),
                    );
                    if k == 1 || k == 2 {
                        buttons = buttons.child(
                            button(&format!("lib-copy-{i}"), tr(s, "lib.copy"), t, false)
                                .on_press(move |s: &mut State| apply(s, i, true)),
                        )
                    }
                }
                buttons = buttons
                    .child(el().grow(1.))
                    .child(
                        button(&format!("lib-edit-{i}"), tr(s, "library.edit"), t, false)
                            .disabled(l.blocked)
                            .on_press(move |s: &mut State| form(s, Some(i))),
                    )
                    .child(
                        button(
                            &format!("lib-delete-{i}"),
                            tr(s, "library.delete"),
                            t,
                            false,
                        )
                        .disabled(l.blocked)
                        .on_press(move |s: &mut State| s.lib.deleting = Some(i)),
                    );
            }
            let desc = catalog()
                .iter()
                .filter(|f| k == 5 || f.role == ROLE[k])
                .filter_map(|f| {
                    let x = value(&r[&key(k, f)]);
                    if x.is_empty() {
                        return None;
                    }
                    let prefix = if k == 5 {
                        format!("{} / ", tr(s, &format!("role.{}", f.role)))
                    } else {
                        String::new()
                    };
                    Some(format!("{prefix}{}: {x}", tr(s, &f.label_key)))
                })
                .collect::<Vec<_>>()
                .join(" · ");
            list = list.child(
                col()
                    .key(format!("lib-card-{k}-{i}"))
                    .w_full()
                    .gap(8.)
                    .padding(12.)
                    .radius(8.)
                    .border(1., t.card_border)
                    .child(
                        text(label(r))
                            .font(TextStyle::new(15., 650.))
                            .color(t.text)
                            .w_full()
                            .wrap_anywhere(),
                    )
                    .child(
                        text(desc)
                            .font(type_::LABEL)
                            .color(t.text_secondary)
                            .w_full()
                            .wrap_anywhere(),
                    )
                    .child(buttons),
            );
        }
        if n == 0 {
            list = list.child(
                text(tr(
                    s,
                    if q.is_empty() {
                        "lib.empty"
                    } else {
                        "lib.none"
                    },
                ))
                .font(type_::BODY)
                .color(t.text_secondary)
                .w_full()
                .wrap(),
            )
        }
    }
    if !l.msg.is_empty() {
        body = body.child(
            text(l.msg.clone())
                .w_full()
                .wrap_anywhere()
                .font(type_::LABEL)
                .color(t.text),
        )
    }
    row()
        .key("library")
        .grow(1.)
        .min_h(0.)
        .w_full()
        .child(side)
        .child(body.child(list.key(format!("lib-list-{k}-{editing}"))))
}
impl Library {
    pub(super) fn in_form(&self) -> bool {
        !self.fields.is_empty()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn old() -> V {
        json!({"version":1,"films":[{"manufacturer":"Kodak","name":"Gold","iso":200}],"cameras":[{"manufacturer":"Nikon","model":"F80S"}],"lenses":[],"scanners":[]})
    }
    #[test]
    fn migrate_once() {
        let t = tempfile::tempdir().unwrap();
        let d = t.path();
        let p = d.join("FilmMeta/library.json");
        atomic(&p, &old(), true).unwrap();
        let bytes = fs::read(&p).unwrap();
        let mut l = Library::default();
        load_items(&mut l, d).unwrap();
        assert_eq!(l.data["films"][0]["iso"], 200);
        l.root = Some(d.into());
        let mut c = l.data.clone();
        c["films"] = json!([]);
        commit(&mut l, c).unwrap();
        let mut next = Library::default();
        load_items(&mut next, d).unwrap();
        assert_eq!(next.data["films"], json!([]));
        assert_eq!(bytes, fs::read(&p).unwrap());
        assert_eq!(
            read(&d.join("backups/library.json")).unwrap()["films"],
            old()["films"]
        );
    }
    #[test]
    fn import_is_all_or_nothing() {
        let mut data = empty();
        let mut v = old();
        v["cameras"][0]["model"] = json!(false);
        assert!(merge(&mut data, &v, 0).is_err());
        assert_eq!(data, empty());
        assert_eq!(merge(&mut data, &old(), 0).unwrap(), 2);
        assert_eq!(merge(&mut data, &old(), 0).unwrap(), 0);
        assert!(validate(0, &json!({"manufacturer":"A","name":"B","iso":0})).is_err());
        assert!(validate(5, &json!({"title":"Test"})).is_err());
    }
    #[test]
    fn draft_only() {
        let mut s = State::default();
        s.editing = true;
        s.targets = vec![0, 1];
        s.lib.kind = 5;
        s.lib.data["presets"] = json!([{"title":"Roll","film.iso":200,"camera.model":"F80S"}]);
        s.draft.insert("film.name".into(), TextEdit::new("Keep"));
        s.remove.insert("film.iso".into());
        apply(&mut s, 0, false);
        assert_eq!(s.draft["film.name"].text, "Keep");
        assert_eq!(s.draft["film.iso"].text, "200");
        assert_eq!(s.apply.len(), 2);
        assert!(s.remove.is_empty());
        assert!(!s.writing);
    }
    #[test]
    fn export_and_conflict() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("library.json");
        atomic(&p, &old(), true).unwrap();
        assert!(atomic(&p, &empty(), true).is_err());
        let mut l = Library::default();
        l.root = Some(t.path().into());
        assert!(commit(&mut l, empty()).is_err());
        assert_eq!(read(&p).unwrap(), old());
    }
    #[test]
    fn reproduction() {
        let mut s = State::default();
        s.editing = true;
        s.targets = vec![0];
        s.lib.kind = 1;
        merge(&mut s.lib.data, &old(), 0).unwrap();
        s.method = "scan".into();
        apply(&mut s, 0, true);
        assert!(s.draft.is_empty());
        s.method = "camera".into();
        apply(&mut s, 0, true);
        assert_eq!(s.draft["copy_camera.model"].text, "F80S");
        assert!(!s.draft.contains_key("camera.model"));
    }
}
