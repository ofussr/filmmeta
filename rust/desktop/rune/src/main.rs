#![forbid(unsafe_code)]
#![cfg_attr(all(target_os = "windows", not(debug_assertions)), windows_subsystem = "windows")]
mod preview;
#[cfg(any(test,target_os="windows"))]
#[allow(dead_code)]
mod icon_resource;
mod library;
mod batch;
mod import;
use import::start;
use batch::*;
use filmmeta_core::{catalog, read_photo, MetadataSnapshot, WriteOptions, WritePatch, VERSION};
use rune::{App, AppHandle, AppSpec, Cx, El, MenuItem, FileDialogOptions, ScrollSpec, TextEdit, TextStyle, Tx, col, el, row, text, text_input};
use rune::tok::{self, Theme, type_};
use rune_kit::{Kit, MenubarState, native_menu_bar};
use std::time::{Duration, Instant};
use std::{collections::{BTreeMap,BTreeSet}, path::{Path, PathBuf}, sync::{OnceLock, Arc, atomic::{AtomicBool, Ordering}}};

type Entry = (PathBuf, Option<Result<MetadataSnapshot, String>>);
struct State {
    backup:bool,recursive:bool,anchor:Option<usize>,queue:Vec<PathBuf>,read_count:usize,read_total:usize,
    lib:library::Library,
    entries: Vec<Entry>, selected: Option<usize>, marked:BTreeSet<usize>, targets:Vec<usize>, apply:BTreeSet<String>, remove:BTreeSet<String>, mixed:BTreeSet<String>, pending:Option<Pending>, results:Vec<BatchLine>, write_total:usize, write_done:usize, search: TextEdit,
    language: &'static str, dark: bool, all: bool, sources: bool, about: bool, licenses: bool, menubar: MenubarState, menu_signature: Option<(&'static str,u32)>,
    renderer_info: Option<(String, String, bool)>,
    handle: Option<AppHandle<State>>, busy: bool, cancel: Arc<AtomicBool>, error: String,
    preview_open: bool, preview_wide: bool, preview_raw: bool, preview_zoom: bool, preview_width: f32, preview_generation: u64, preview_running: bool, preview_active: u64, preview_timed_out: bool, preview_stop: Arc<AtomicBool>, preview_pixels: Option<rune::Pixels>, preview_info: String,
    editing: bool, writing: bool, draft: BTreeMap<String,TextEdit>, method: String, standard: bool, analog: bool, notice: String,
}
impl Default for State {
    fn default() -> Self {
        Self {backup:true,recursive:false,anchor:None,queue:Vec::new(),read_count:0,read_total:0,lib:Default::default(), entries: Vec::new(), selected: None, marked:BTreeSet::new(),targets:Vec::new(),apply:BTreeSet::new(),remove:BTreeSet::new(),mixed:BTreeSet::new(),pending:None,results:Vec::new(),write_total:0,write_done:0,search: TextEdit::new(""),
            language: "ru", dark: false, all: false, sources: true, about: false, licenses: false, menubar: MenubarState::default(), menu_signature: None,
            renderer_info: None, handle: None, busy: false, cancel: Arc::new(AtomicBool::new(false)), error: String::new(),
            preview_open:false,preview_wide:false,preview_raw:false,preview_zoom:false,preview_width:320.0,preview_generation:0,preview_running:false,preview_active:0,preview_timed_out:false,preview_stop:Arc::new(AtomicBool::new(false)),preview_pixels:None,preview_info:String::new(),
            editing:false, writing:false, draft:BTreeMap::new(), method:String::new(), standard:false, analog:false, notice:String::new() }
    }
}
const LANGUAGES:&[(&str,&str,&str)]=&[
    ("ru","Русский",include_str!("../../../ui/locales/ru.json")),
    ("en","English",include_str!("../../../ui/locales/en.json")),
    ("fr","Français",include_str!("../../../ui/locales/fr.json")),
    ("de","Deutsch",include_str!("../../../ui/locales/de.json")),
];
fn dict(language:&str)->&'static BTreeMap<String,String>{
    static DICTS:OnceLock<BTreeMap<&'static str,BTreeMap<String,String>>>=OnceLock::new();
    let d=DICTS.get_or_init(||LANGUAGES.iter().map(|(code,_,json)|(*code,serde_json::from_str(json).expect("valid locale JSON"))).collect());
    d.get(language).unwrap_or(&d["en"])
}
fn tr(s:&State,key:&str)->String{dict(s.language).get(key).or_else(||dict("en").get(key)).cloned().unwrap_or_else(||key.into())}
fn fmt_tr(s:&State,key:&str,values:&[(&str,String)])->String{
    let mut result=tr(s,key);
    for (k,v) in values{result=result.replace(&format!("{{{k}}}"),v);}
    result
}
// Keep original source details for unknown third-party errors; translate known diagnostic prefixes.
fn diagnostic(s:&State,raw:&str)->String{
    if raw.is_empty() {return String::new()}
    if let Some(v)=dict(s.language).get(raw){return v.clone()}
    for (prefix,key) in DIAGNOSTICS {
        if let Some(rest)=raw.strip_prefix(prefix) {
            return format!("{}{}",tr(s,key),rest);
        }
    }
    fmt_tr(s,"diagnostic.detail",&[("detail",raw.into())])
}
const DIAGNOSTICS:&[(&str,&str)]=&[
    ("Invalid ICC profile: ","diagnostic.icc"),
    ("Unsupported ICC conversion: ","diagnostic.icc_conversion"),
    ("Preview dimensions exceed the 60 MP limit","diagnostic.preview_limit"),
    ("Unexpected RGB sample count","diagnostic.rgb"),
    ("Unsupported TIFF sample representation","diagnostic.tiff_samples"),
    ("Unsupported preview format","diagnostic.preview_format"),
    ("Preview decoder panicked","diagnostic.panic"),
    ("Cannot parse image metadata: ","diagnostic.metadata"),
    ("Incomplete image header","diagnostic.header"),
    ("BigTIFF is outside the current compatibility scope","diagnostic.bigtiff"),
    ("The file is not a JPEG, classic TIFF, or DNG image","diagnostic.format"),
    ("Files of 2 GB or larger are outside the current read limit","diagnostic.read_limit"),
    ("Files of 1 GB or larger are outside the current write limit","diagnostic.write_limit"),
    ("Only regular, non-symlink files can be written","diagnostic.regular"),
    ("ISO must be an integer from 1 to 65535","error.iso"),
    ("Original file changed concurrently","diagnostic.concurrent"),
    ("Invalid XMP: ","diagnostic.xmp"),
    ("Cannot safely edit XMP: ","diagnostic.xmp_edit"),
    ("Read-only XMP packet","diagnostic.xmp_readonly"),
    ("Verification failed: ","diagnostic.verify"),
    ("Cancelled","diagnostic.cancelled"),
];
fn configure_locale(language:&'static str){
    rune::labels::set_locale(language);
    rune::set_labels(move|label|{
        let key=match label{
            rune::Label::Menu("File")=>"menu.file",rune::Label::Menu("Edit")=>"menu.edit",rune::Label::Menu("About")=>"menu.about",rune::Label::Menu("Window")=>"menu.window",
            rune::Label::Cut=>"rune.cut",rune::Label::Copy=>"rune.copy",rune::Label::Paste=>"rune.paste",rune::Label::SelectAll=>"rune.select_all",
            rune::Label::Undo=>"rune.undo",rune::Label::Redo=>"rune.redo",rune::Label::Minimize=>"rune.minimize",rune::Label::Maximize=>"rune.maximize",
            rune::Label::Restore=>"rune.restore",rune::Label::Close=>"rune.close",rune::Label::Cancel=>"rune.cancel",_=>return None,
        };
        dict(language).get(key).cloned()
    });
}
fn name(p: &Path) -> String { p.file_name().unwrap_or_default().to_string_lossy().into_owned() }
fn button(key: &str, title: String, t: Theme, active: bool) -> El {
    row().key(key).role("button").label(title.clone()).focusable(true).h(34.0).px(12.0)
        .center().radius(7.0).fill(if active { tok::accent(0, true) } else { t.card })
        .border(1.0,t.card_border).hover(t.hover)
        .child(text(title).font(type_::LABEL).color(if active { tok::theme(true).text } else {t.text}))
}
fn toggle(key: &str, title: String, t: Theme, value: bool) -> El {
    row().key(key).role("checkbox").label(title.clone()).checked(value).focusable(true).gap(7.0).center_y()
      .child(el().size(18.0,18.0).radius(4.0).border(1.0,t.control_off)
        .fill(if value {tok::accent(0,true)} else {t.card})
        .center().child(text(if value {"✓"} else {""}).font(type_::LABEL).color(tok::theme(true).text)))
      .child(text(title).font(type_::LABEL).color(t.text))
}
fn backup_toggle(s:&State,t:Theme)->El{
 toggle("backup",tr(s,"file.backup"),t,s.backup).on_press(|s:&mut State|{s.backup=!s.backup;save_preview_settings(s)})
}
const PREVIEW_TIMEOUT: Duration = Duration::from_secs(30);
fn refresh_preview(s:&mut State){
    s.preview_generation=s.preview_generation.wrapping_add(1);
    s.preview_stop.store(true,Ordering::Relaxed);
    s.preview_pixels=None;
    s.preview_info.clear();
    if s.preview_open && s.selected.is_some() {
        if s.preview_running {
            s.preview_info=if s.preview_timed_out {
                "preview.stalled".into()
            } else {"preview.cancelling".into()};
        }else if s.writing {s.preview_info="preview.wait_write".into();}
        else {launch_preview(s);}
    }
}
fn expire_preview(s:&mut State,generation:u64){
    if !s.preview_running || s.preview_active!=generation{return;}
    s.preview_timed_out=true;
    s.preview_stop.store(true,Ordering::Relaxed);
    eprintln!("[preview] generation={generation} timeout_ms={}",PREVIEW_TIMEOUT.as_millis());
    if s.preview_open {
        s.preview_info="preview.timeout".into();
    }
}
fn launch_preview(s:&mut State){
    if s.preview_running || !s.preview_open || s.writing { return; }
    let Some((path,_))=s.selected.and_then(|i|s.entries.get(i)) else{return;};
    let path=path.clone();
    let Some(handle)=s.handle.clone() else{return;};
    let watchdog=handle.clone();
    let generation=s.preview_generation;
    let raw=s.preview_raw;
    let stop=Arc::new(AtomicBool::new(false));s.preview_stop=stop.clone();
    s.preview_running=true;s.preview_active=generation;s.preview_timed_out=false;
    s.preview_info="preview.loading".into();
    let (done_tx,done_rx)=std::sync::mpsc::channel::<()>();
    let queued=Instant::now();
    if let Err(e)=std::thread::Builder::new().name("filmmeta-preview-watchdog".into()).spawn(move||{
        if matches!(done_rx.recv_timeout(PREVIEW_TIMEOUT),Err(std::sync::mpsc::RecvTimeoutError::Timeout)){
            watchdog.update(move|s:&mut State,_:&mut Tx|{
                expire_preview(s,generation);
            });
        }
    }) {s.preview_running=false;s.preview_info=e.to_string();return;}
    if let Err(e)=std::thread::Builder::new().name("filmmeta-preview".into()).spawn(move||{
        eprintln!("[preview] generation={generation} queue_ms={}",queued.elapsed().as_millis());
        let res=std::panic::catch_unwind(std::panic::AssertUnwindSafe(||preview::load(&path,raw,&stop)))
            .unwrap_or_else(|_|Err("Preview decoder panicked".into()));
        let finished=Instant::now();
        handle.update(move|s:&mut State,_:&mut Tx|{
            let _=done_tx.send(());
            eprintln!("[preview] generation={generation} ui_dispatch_ms={}",finished.elapsed().as_millis());
            let timed_out=s.preview_timed_out;
            s.preview_running=false;s.preview_timed_out=false;
            if s.preview_open && s.preview_generation==generation {
                if !timed_out {match res {
                    Ok(p)=>{
                        let stage=Instant::now();
                        s.preview_info=p.description;
                        s.preview_pixels=Some(rune::Pixels::from_rgba(p.width,p.height,p.rgba));
                        eprintln!("[preview] generation={generation} pixels_ms={} end_to_end_ms={}",stage.elapsed().as_millis(),queued.elapsed().as_millis());
                    },
                    Err(e)=>s.preview_info=e,
                }}else{s.preview_info="preview.cancelled".into();}
            }else if s.preview_open{launch_preview(s);}
        });
    }) {s.preview_running=false;s.preview_info=e.to_string();}
}
fn preview_settings_path()->Option<PathBuf>{
    if let Some(d)=std::env::var_os("FILMMETA_DATA_DIR").filter(|p|!p.is_empty()){return Some(PathBuf::from(d).join("settings.json"))}
    if std::env::var_os("FILMMETA_DEMO_FILES").is_some(){return None;}
    let base=if cfg!(target_os="windows"){std::env::var_os("APPDATA").map(PathBuf::from)}
    else if cfg!(target_os="macos"){std::env::var_os("HOME").map(|h|PathBuf::from(h).join("Library/Application Support"))}
    else{std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).or_else(||std::env::var_os("HOME").map(|h|PathBuf::from(h).join(".config")))};
    base.map(|p|p.join("FilmMeta").join("settings.json"))
}
use library::{load as load_preview_settings,save_settings as save_preview_settings};
fn toggle_preview(s:&mut State){s.preview_open=!s.preview_open;if !s.preview_open{s.preview_wide=false;}refresh_preview(s);save_preview_settings(s);}
fn preview_panel(s:&State,t:Theme)->El{
    let mut panel=col().key("preview-panel").w(if s.preview_wide{0.0}else{s.preview_width}).min_w(0.0).h_full().gap(10.0).padding(12.0).fill(t.card);
    if s.preview_wide{panel=panel.grow(1.0);}
    panel=panel.child(row().center_y().gap(5.0)
      .child(text(tr(s,"preview.title")).font(type_::TITLE).color(t.text))
      .child(el().grow(1.0))
      .child(button("preview-expand",if s.preview_wide{"↙".into()}else{"↗".into()},t,false).label(tr(s,"preview.expand")).on_press(|s:&mut State|s.preview_wide=!s.preview_wide))
      .child(button("preview-close","×".into(),t,false).label(tr(s,"preview.close")).on_press(toggle_preview)));
    let mut photo=el().key("preview-photo").w_full().grow(1.0).min_h(0.0).fill(rune::Color::srgb(0x555555)).radius(4.0).on_double_press(|s:&mut State|s.preview_wide=!s.preview_wide);
    if let Some(p)=&s.preview_pixels{photo=photo.pixels_fit(p,if s.preview_zoom{rune::SurfaceFit::Fill}else{rune::SurfaceFit::Fit});}
    let info=if let Some(status)=dict(s.language).get(&s.preview_info){status.clone()}else{
        let mut info=if s.preview_pixels.is_some(){s.preview_info.clone()}else{diagnostic(s,&s.preview_info)};
        for key in ["preview.dng_jpeg","preview.dng_rendered","preview.bits","preview.srgb_declared","preview.srgb_assumed","preview.icc_bypass"]{
            if let Some(english)=dict("en").get(key){info=info.replace(english,&tr(s,key));}
        }
        info
    };
    panel=panel.child(photo)
      .child(row().gap(5.0).center_y()
      .child(button("preview-narrow","−".into(),t,false).label(tr(s,"preview.narrow")).disabled(s.preview_wide).on_press(|s:&mut State|{s.preview_width=(s.preview_width-40.0).max(240.0);save_preview_settings(s);}))
      .child(button("preview-widen","+".into(),t,false).label(tr(s,"preview.widen")).disabled(s.preview_wide).on_press(|s:&mut State|{s.preview_width=(s.preview_width+40.0).min(440.0);save_preview_settings(s);}))
      .child(button("preview-fit",tr(s,if s.preview_zoom{"preview.fill"}else{"preview.fit"}),t,false).on_press(|s:&mut State|s.preview_zoom=!s.preview_zoom)))
      .child(toggle("preview-raw",tr(s,"preview.raw"),t,s.preview_raw).on_press(|s:&mut State|{s.preview_raw=!s.preview_raw;refresh_preview(s);}))
      .child(text(info).w_full().wrap().font(type_::LABEL).color(t.text_secondary));
    panel
}
fn open_photos(s:&mut State,tx:&mut Tx){
    if s.busy || s.editing {return;}
    let options=FileDialogOptions{title:tr(s,"reader.choose"),filters:vec![("JPEG, TIFF, DNG".into(),["jpg","jpeg","tif","tiff","dng"].iter().map(|v|v.to_string()).collect())],..Default::default()};
    tx.open_files(options,|s:&mut State,res,_|match res {Ok(Some(p))=>start(s,p),Ok(None)=>{},Err(e)=>s.error=diagnostic(s,&e.to_string())});
}
fn open_folder(s:&mut State,tx:&mut Tx){
    if s.busy || s.editing {return;}
    tx.open_folder(FileDialogOptions{title:tr(s,"file.folder_title"),..Default::default()},|s:&mut State,res,_|{
        match res{Ok(Some(path))=>start(s,vec![path]),Ok(None)=>{},Err(e)=>s.error=diagnostic(s,&e.to_string())}
    });
}
fn clear(s:&mut State){
    if !s.busy && !s.editing {s.anchor=None;s.entries.clear();s.selected=None;s.marked.clear();s.results.clear();s.search=TextEdit::new("");s.about=false;s.licenses=false;s.notice.clear();s.error.clear();refresh_preview(s);}
}
fn app_menu(s:&State)->Vec<MenuItem<State>>{
    if s.lib.open{return vec![MenuItem::<State>::new(tr(s,"about.close"),|s,_|s.lib.open=false).id("close-library").menu("Edit").enabled(!s.lib.in_form())]}
    let available=!s.busy && !s.editing;
    let selected=!targets(s).is_empty();
    let mut settings:Vec<MenuItem<State>>=LANGUAGES.iter().map(|(code,title,_)|{
        let code=*code;
        MenuItem::<State>::with_action(*title,move|s,_|{s.language=code;save_preview_settings(s);}).id(format!("language-{code}")).checked(s.language==code)
    }).collect();
    settings.push(MenuItem::<State>::separator());
    settings.push(MenuItem::<State>::new(tr(s,"menu.light"),|s,_|{s.dark=false;save_preview_settings(s);}).id("theme-light").checked(!s.dark));
    settings.push(MenuItem::<State>::new(tr(s,"menu.dark"),|s,_|{s.dark=true;save_preview_settings(s);}).id("theme-dark").checked(s.dark));
    vec![
        MenuItem::<State>::new(tr(s,"menu.open"),open_photos).id("menu-open").key_equivalent("mod+o".parse().expect("valid shortcut")).menu("File").enabled(available),
        MenuItem::<State>::new(tr(s,"file.recursive"),|s,_|{s.recursive=!s.recursive;save_preview_settings(s)}).id("recursive").menu("File").checked(s.recursive).enabled(available),
        MenuItem::<State>::new(tr(s,"menu.folder"),open_folder).id("menu-folder").menu("File").enabled(available),
        MenuItem::<State>::new(tr(s,"menu.clear"),|s,_|clear(s)).id("menu-clear").menu("File").enabled(available && !s.entries.is_empty()),
        MenuItem::<State>::separator().menu("File"),
        MenuItem::<State>::new(tr(s,"menu.exit"),|s,tx|if !s.busy && !s.editing{tx.quit()}).id("menu-exit").menu("File").enabled(available),
        MenuItem::<State>::new(tr(s,"file.select_all"),|s,_|import::select_all(s)).id("select-all").menu("Edit").enabled(available&&!s.entries.is_empty()),
        MenuItem::<State>::new(tr(s,"window.library"),|s,_|library::open(s)).id("menu-library").menu("Edit").enabled(!s.busy&&s.pending.is_none()),
        MenuItem::<State>::new(tr(s,"menu.edit_metadata"),|s,_|edit(s)).id("menu-edit").menu("Edit").enabled(available && selected),
        MenuItem::<State>::new(tr(s,"menu.save"),|s,_|save(s)).id("menu-save").key_equivalent("mod+s".parse().expect("valid shortcut")).menu("Edit").enabled(s.editing && !s.busy && !s.preview_running && s.pending.is_none()),
        MenuItem::<State>::new(tr(s,"menu.discard"),|s,_|discard(s)).id("menu-discard").menu("Edit").enabled(s.editing && !s.busy),
        MenuItem::<State>::separator().menu("Edit"),
        MenuItem::<State>::new(tr(s,"preview.title"),|s,_|toggle_preview(s)).id("preview-toggle").key_equivalent("f3".parse().expect("valid shortcut")).menu("Edit").checked(s.preview_open).enabled(!(s.editing&&s.targets.len()>1)),
        MenuItem::<State>::submenu(tr(s,"menu.settings"),settings).id("menu-settings").menu("Edit"),
        MenuItem::<State>::new(tr(s,"menu.about_app"),|s,_|if !s.editing{s.about=true;s.licenses=false;s.preview_wide=false;}).id("menu-about").menu("About").enabled(!s.editing),
        MenuItem::<State>::new(tr(s,"menu.licenses"),|s,_|if !s.editing{s.about=true;s.licenses=true;s.preview_wide=false;}).id("menu-licenses").menu("About").enabled(!s.editing),
        MenuItem::<State>::new("GitHub",|s,tx|if let Err(e)=tx.open_url("https://github.com/ofussr/filmmeta"){s.error=diagnostic(s,&e.to_string());}).id("menu-github").menu("About"),
    ]
}
fn poll_menu(s:&mut State,_:f64,_:&mut Tx)->bool{
    let idle=!s.busy&&!s.lib.open&&!s.editing&&!s.queue.is_empty();if idle{import::pump(s)}
    let signature=[s.recursive,s.lib.open,s.lib.in_form(),s.dark,s.busy,s.editing,s.preview_running,s.preview_open,!s.entries.is_empty(),!targets(s).is_empty(),s.pending.is_some(),s.targets.len()>1].iter().enumerate().fold(0u32,|a,(i,b)|a|((u32::from(*b))<<i));
    if s.menu_signature!=Some((s.language,signature)) {
        if s.menu_signature.map(|(lang,_)|lang)!=Some(s.language){configure_locale(s.language);}
        s.menu_signature=Some((s.language,signature));
        if let Some(handle)=&s.handle{let _=handle.set_menu(app_menu(s));}
    }
    // The handle reports the adapter actually attached to the window, not an enumerated
    // or requested GPU. It becomes None during CPU startup, fallback and GPU loss.
    let info = if s.about {
        s.handle.as_ref().and_then(|h|h.gpu_adapter_info()).map(|a|{
            let api = match a.backend.to_str() {
                "dx12" => "DirectX 12", "metal" => "Metal", "vulkan" => "Vulkan",
                "gl" => "OpenGL", "webgpu" => "WebGPU", other => other,
            }.to_string();
            let software = a.device_type == rune::gpu::DeviceType::Cpu;
            (api, a.name, software)
        })
    }else{None};
    let changed=s.renderer_info!=info;
    s.renderer_info=info;
    idle || changed
}
fn render_description(s:&State)->String{
    match &s.renderer_info {
        Some((api,device,software)) => {
            let name=if device.is_empty(){tr(s,"about.device_unknown")}else{device.clone()};
            let mode=if *software{tr(s,"about.software_gpu")}else{tr(s,"about.gpu")};
            format!("{mode} · {api} · {name}")
        }
        None=>tr(s,"about.cpu"),
    }
}
fn view(s: &State, cx: &mut Cx<State>) -> El {
    let t=tok::theme(s.dark); let accent=tok::accent(0,true);
    let show_preview=s.preview_open&&!(s.editing&&s.targets.len()>1);
    let mut layer=Vec::new();
    let items=app_menu(s);
    let top=native_menu_bar("filmmeta-menu",&items,&s.menubar,|s:&mut State|&mut s.menubar,cx,&Kit::neutral(s.dark),&mut layer);
    if s.lib.open{return rune_kit::root(col().key("filmmeta-library").on_drop_files(|s:&mut State,paths,_|start(s,paths.to_vec())).w_full().h_full().fill(t.bg).child(library::view(s,t)),layer)}
    let ids=Arc::new(import::visible(s));let keys=ids.clone();
    let list=if s.entries.is_empty(){col().child(text("JPEG · TIFF · DNG").font(type_::LABEL).color(t.text_secondary))}else{
    col().key("visible-photos").w_full().gap(5.).virtual_rows(ids.len(),60.,move|_:&State,n|format!("photo-{}",keys[n]).into(),move|s:&State,n|{
        let i=ids[n];let Some((path,result))=s.entries.get(i)else{return el()};
        let file=name(path);

        let active=s.selected==Some(i);
        let status=match result {Some(Ok(_))=>tr(s,"reader.ready"),Some(Err(_))=>tr(s,"reader.error"),None=>tr(s,"reader.pending")};
        let mark=toggle(&format!("mark-{i}"),String::new(),t,s.marked.contains(&i))
            .label(fmt_tr(s,"batch.mark_file",&[("file",file.clone())]))
            .disabled(s.busy||s.editing||!matches!(result,Some(Ok(_)))).on_press(move|s:&mut State|toggle_mark(s,i));
        row().key(format!("file-row-{i}")).w_full().center_y().gap(4.0).child(mark).child(col().key(format!("file-{i}")).role("button").label(file.clone()).focusable(true)
          .w(0.0).grow(1.0).padding(10.0).gap(4.0).radius(7.0)
          .fill(if active||s.marked.contains(&i) {accent.alpha(0.15)} else {t.card})
          .border(1.0,if active {accent}else{t.card_border}).hover(t.hover)
          .child(text(file).font(TextStyle::new(14.0,600.0)).color(t.text))
          .child(text(status).font(type_::LABEL).color(t.text_secondary))
          .on_press_with(rune::Mods::CMD,move |s:&mut State|import::select(s,i,true,false))
          .on_press_with(rune::Mods::SHIFT,move |s:&mut State|import::select(s,i,false,true))
          .on_press_with(rune::Mods::CMD.union(rune::Mods::SHIFT),move |s:&mut State|import::select(s,i,true,true))
          .on_press(move |s:&mut State|import::select(s,i,false,false)))
    })};
    let open=button("open",tr(s,"reader.choose"),t,true).on_press(open_photos);
    let sidebar=col().w(267.0).h_full().padding(16.0).gap(12.0)
      .child(row().w_full().center_y().justify_between().child(text(tr(s,"reader.files")).font(type_::TITLE).color(t.text))
        .child(text(s.entries.len().to_string()).font(type_::LABEL).color(t.text_secondary)))
      .child(open.w_full().disabled(s.busy || s.editing))
      .child(button("library-open",tr(s,"library.title"),t,false).w_full().disabled(s.busy||s.pending.is_some()).on_press(library::open))
      .child(row().w_full().center_y().justify_between()
        .child(toggle("mark-all",tr(s,"batch.mark_all"),t,!s.marked.is_empty()&&s.marked.len()==s.entries.iter().filter(|e|matches!(e.1,Some(Ok(_)))).count()).disabled(s.busy||s.editing).on_press(mark_all))
        .child(text(s.marked.len().to_string()).font(type_::LABEL).color(t.text_secondary)))
      .child(text_input(&s.search,type_::BODY).key("search").label(tr(s,"reader.search")).placeholder(tr(s,"reader.search"),t.text_secondary)
        .color(t.text).w_full().h(34.0).px(9.0).radius(6.0).fill(t.card).border(1.0,t.card_border)
        .on_edit(|s:&mut State|&mut s.search))
      .child(col().w_full().child(list).key("files").grow(1.0).min_h(0.0).scroll(ScrollSpec::default()))
      .child(button("clear",tr(s,"reader.clear"),t,false).disabled(s.busy||s.editing).on_press(clear).w_full());
    let mut detail=col().w(0.0).grow(1.0).min_w(0.0).h_full().padding(20.0).gap(12.0).fill(t.card);
    let chosen=s.selected.and_then(|i|s.entries.get(i));
    detail=detail.child(row().w_full().center_y().gap(10.0)
      .child(text(if s.editing&&s.targets.len()>1{fmt_tr(s,"batch.edit_count",&[("count",s.targets.len().to_string())])}else{chosen.map(|(p,_)|name(p)).unwrap_or_else(||tr(s,"reader.select"))}).font(type_::TITLE).color(t.text).w(0.0).grow(1.0).wrap())
      .child(el().w(0.0))
      .child(button("preview-toggle-button",tr(s,"preview.title"),t,s.preview_open).shortcut_hint("F3").checked(s.preview_open).disabled(s.selected.is_none()||(s.editing&&s.targets.len()>1)).on_press(toggle_preview))
      .child(if s.pending.is_some()||s.writing{el()}else if s.editing {
        button("discard",tr(s,"edit.cancel"),t,false).disabled(s.busy).on_press(discard)
      }else{
        button("edit",tr(s,"edit.edit"),t,false).disabled(s.busy || targets(s).is_empty()).on_press(edit)
      }).child(if s.editing&&s.pending.is_none()&&!s.writing{
        button("save",tr(s,if s.writing{"edit.writing"}else{"menu.save"}),t,true).disabled(s.busy||s.preview_running||s.pending.is_some()).on_press(save)
      }else{el()}));
    if s.editing && s.pending.is_none() && !s.writing{
        detail=detail.child(row().gap(6.0).center_y()
          .child(text(tr(s,"batch.method")).font(type_::LABEL).color(t.text_secondary))
          .child(if s.targets.len()>1{button("keep-method",tr(s,"batch.keep_method"),t,s.method.is_empty()).on_press(|s:&mut State|s.method.clear())}else{el()})
          .child(button("scan",tr(s,"batch.scan"),t,s.method=="scan").on_press(|s:&mut State|if !s.busy{s.method="scan".into()}))
          .child(button("camera",tr(s,"batch.camera"),t,s.method=="camera").on_press(|s:&mut State|if !s.busy{s.method="camera".into()})));
        detail=detail.child(row().gap(16.0)
          .child(toggle("analog",tr(s,"edit.analog"),t,s.analog).on_press(|s:&mut State|if !s.busy{s.analog=!s.analog;save_preview_settings(s)}))
          .child(toggle("standard",tr(s,"edit.standard"),t,s.standard).on_press(|s:&mut State|if !s.busy{s.standard=!s.standard;save_preview_settings(s)})));
        detail=detail.child(backup_toggle(s,t));
        detail=detail.child(text(tr(s,if s.targets.len()>1{"batch.help"}else{"batch.single_help"})).w_full().wrap().font(type_::LABEL).color(t.text_secondary));
    }
    if let Some(p)=&s.pending{detail=detail.child(confirmation_view(s,t,p));}
    if s.writing{detail=detail.child(text(fmt_tr(s,"batch.progress",&[("done",s.write_done.to_string()),("total",s.write_total.to_string())])).font(type_::BODY).color(t.text));}
    if s.busy&&!s.writing{detail=detail.child(text(if s.read_total==0{tr(s,"file.scanning")}else{fmt_tr(s,"file.reading",&[("done",s.read_count.to_string()),("total",s.read_total.to_string())])}).font(type_::LABEL).color(t.text));}
    if !s.queue.is_empty(){detail=detail.child(text(fmt_tr(s,"file.queued",&[("n",s.queue.len().to_string())])).font(type_::LABEL).color(t.text));}
    if !s.notice.is_empty(){detail=detail.child(text(s.notice.clone()).font(type_::LABEL).color(t.text));}
    if !s.error.is_empty(){detail=detail.child(text(s.error.clone()).w_full().wrap().font(type_::LABEL).color(t.text));}
    if !s.editing { detail=detail.child(row().gap(20.0).center_y()
      .child(toggle("all",tr(s,"reader.allFields"),t,s.all).on_press(|s:&mut State|s.all=!s.all))
      .child(toggle("sources",tr(s,"reader.sources"),t,s.sources).on_press(|s:&mut State|s.sources=!s.sources))); }
    let mut metadata=col().w_full().gap(11.0);
    if let Some(p)=&s.pending{metadata=metadata.child(job_view(s,t,p));}
    else if s.writing{metadata=metadata.child(results_view(s,t));}
    else if s.about {
        static LOGO:OnceLock<rune::Pixels>=OnceLock::new();
        let logo=LOGO.get_or_init(||rune::Pixels::from_rgba(256,256,include_bytes!("../assets/filmmeta-256.rgba").to_vec()));
        metadata=metadata.child(row().gap(12.0).center_y()
          .child(el().key("about-logo").size(64.0,64.0).pixels_fit(logo,rune::SurfaceFit::Fit))
          .child(text(format!("FilmMeta {VERSION}")).font(type_::TITLE).color(t.text)))
          .child(text(tr(s,"about.description")).font(type_::BODY).color(t.text_secondary))
          .child(text(format!("{}: {}",tr(s,"about.renderer"),render_description(s))).key("about-renderer").w_full().wrap().font(type_::LABEL).color(t.text_secondary))
          .child(button("about-close",tr(s,"about.close"),t,false).on_press(|s:&mut State|{s.about=false;s.licenses=false;}));
        if s.licenses{metadata=metadata.child(text(include_str!("../../../THIRD_PARTY_NOTICES.md")).font(type_::BODY).color(t.text));}
    } else if let Some((_,Some(Ok(snapshot))))=chosen {
        if !s.results.is_empty()&&!s.editing{metadata=metadata.child(results_view(s,t));}
        for role in ["film","camera","lens","scanner","copy_camera","copy_lens","exposure","development"] {
            if s.editing && !(s.targets.len()>1&&s.method.is_empty()) && !active_role(role,&s.method) {continue;}
            let fields:Vec<_>=catalog().iter().filter(|f|f.role==role && (s.editing || s.all || s.lib.visible.as_ref().map_or(f.default_visible,|v|v.contains(&f.id)))).collect();
            if fields.is_empty(){continue;}
            let mut section=col().w_full().radius(8.0).border(1.0,t.card_border).padding(12.0).gap(6.0)
              .child(text(tr(s,&format!("role.{role}"))).font(TextStyle::new(15.0,650.0)).color(t.text));
            for field in fields {
                let v=snapshot.values.get(&field.id).map(String::as_str).filter(|v|!v.is_empty()).unwrap_or("—");
                let mut val=col().w(0.0).grow(1.0).gap(2.0)
                    .child(text(v.to_owned()).font(type_::BODY).color(if v=="—"{t.text_secondary}else{t.text}));
                if s.editing && !s.writing {
                    let id=field.id.clone();
                    let multi=s.targets.len()>1;
                    if let Some(draft)=s.draft.get(&id){
                        let removing=s.remove.contains(&id);
                        let enabled=(!multi||s.apply.contains(&id))&&!removing;
                        let check_id=id.clone();let remove_id=id.clone();
                        let input=text_input(draft,type_::BODY).key(format!("edit-{id}")).label(tr(s,&field.label_key))
                          .placeholder(if removing{tr(s,"batch.remove")}else if s.mixed.contains(&id){tr(s,"batch.mixed")}else{tr(s,"batch.empty")},t.text_secondary)
                          .color(t.text).w_full().h(30.0).px(8.0).radius(5.0).fill(t.bg).border(1.0,t.card_border)
                          .disabled(!enabled).on_edit(move |s:&mut State|s.draft.get_mut(&id).unwrap());
                        val=col().w(0.0).grow(1.0).gap(3.0).child(row().w_full().gap(6.0).center_y()
                            .child(if multi{toggle(&format!("apply-{}",field.id),String::new(),t,s.apply.contains(&field.id)).label(tr(s,"batch.apply")).on_press(move|s:&mut State|{s.remove.remove(&check_id);if !s.apply.remove(&check_id){s.apply.insert(check_id.clone());}})}else{el()})
                            .child(input.w(0.0).grow(1.0))
                            .child(if multi{button(&format!("remove-{}",field.id),"×".into(),t,removing).label(tr(s,"batch.remove")).on_press(move|s:&mut State|{s.apply.remove(&remove_id);if !s.remove.remove(&remove_id){s.remove.insert(remove_id.clone());}})}else{el()}));
                    }
                } else if s.sources { if let Some(source)=snapshot.sources.get(&field.id).filter(|v|!v.is_empty()) {
                    val=val.child(text(source.clone()).font(TextStyle::new(11.0,400.0)).color(t.text_secondary));
                }}
                section=section.child(row().w_full().center_y().gap(10.0)
                  .child(text(tr(s,&field.label_key)).font(type_::LABEL).color(t.text_secondary).w(if show_preview{140.0}else{200.0}).wrap())
                  .child(val));
            }
            metadata=metadata.child(section);
        }
        for warn in &snapshot.warnings { metadata=metadata.child(text(diagnostic(s,warn)).font(type_::LABEL).color(t.text_secondary)); }
    } else if let Some((_,Some(Err(e))))=chosen { metadata=metadata.child(text(diagnostic(s,e)).font(type_::BODY).color(t.text)); }
    else {metadata=metadata.child(text(tr(s,if chosen.is_some(){"reader.pendingHint"}else{"reader.empty"})).font(type_::BODY).color(t.text_secondary));}
    detail=detail.child(metadata.key("metadata").grow(1.0).min_h(0.0).scroll(ScrollSpec::default()));
    let done=s.entries.iter().filter(|e|matches!(e.1,Some(Ok(_)))).count();
    let failed=s.entries.iter().filter(|e|matches!(e.1,Some(Err(_)))).count();
    let mut bottom=row().w_full().h(38.0).px(16.0).gap(12.0).center_y()
      .child(text(format!("{}: {done}   ·   {}: {failed}   ·   {}: {}",tr(s,"reader.loaded"),tr(s,"reader.errors"),tr(s,"reader.total"),s.entries.len())).font(type_::LABEL).color(t.text_secondary))
      .child(el().grow(1.0));
    if s.busy {bottom=bottom.child(button("cancel",tr(s,if s.writing{"batch.stop"}else{"reader.cancel"}),t,false).on_press(|s:&mut State|s.cancel.store(true,Ordering::Relaxed)));}
    bottom=bottom.child(text(format!("{VERSION}")).font(type_::LABEL).color(t.text_secondary));
    let mut body=row().w_full().grow(1.0).min_h(0.0);
    if !s.preview_wide||!show_preview{body=body.child(sidebar.key("files-sidebar")).child(el().key("left-divider").w(1.0).h_full().fill(t.separator)).child(detail.key("details"));}
    if show_preview{body=body.child(el().key("preview-divider").w(1.0).h_full().fill(t.separator)).child(preview_panel(s,t));}
    let mut content=col().key("filmmeta").on_drop_files(|s:&mut State,paths,_|start(s,paths.to_vec())).on_key(|s:&mut State,e,tx|{if e.is_command('a')&&!s.editing&&!s.busy{import::select_all(s);true}
        else if e.is_command('o')&&!s.editing&&!s.busy{open_photos(s,tx);true}
        else if e.is_command('s')&&s.editing&&!s.busy&&!s.preview_running&&s.pending.is_none(){save(s);true}
        else if e.key==rune::Key::Function(3)&&s.selected.is_some()&&!(s.editing&&s.targets.len()>1){toggle_preview(s);true}
        else{false}}).w_full().h_full().fill(t.bg);
    if let Some(top)=top{content=content.child(top).child(el().w_full().h(1.0).fill(t.separator));}
    rune_kit::root(content.child(body).child(el().w_full().h(1.0).fill(t.separator)).child(bottom),layer)
}
fn ascii_diag(s:&str)->String{
    s.replace('·',"|").replace('×',"x").replace('→',"->").chars().flat_map(|c|if c.is_ascii(){vec![c]}else{c.escape_unicode().collect()}).collect()
}
fn main(){
    if std::env::args().nth(1).as_deref()==Some("--preview-check"){
        let mut ok=true;let mut count=0;
        for path in std::env::args_os().skip(2){count+=1;match preview::load(Path::new(&path),false,&AtomicBool::new(false)){Ok(p)=>println!("{}: {} ({} x {})",ascii_diag(&path.to_string_lossy()),ascii_diag(&p.description),p.width,p.height),Err(e)=>{eprintln!("{}: {}",ascii_diag(&path.to_string_lossy()),ascii_diag(&e));ok=false;}}}
        if count==0{eprintln!("Usage: filmmeta --preview-check <file>...");std::process::exit(2);}
        std::process::exit(if ok{0}else{1});
    }
    let argv:Vec<_>=std::env::args_os().skip(1).collect();
    let tooling=std::env::var_os("FILMMETA_DEMO_FILES").is_some()||argv.iter().any(|x|matches!(x.to_str(),Some("--script"|"--tree"|"--snap"|"--headless"|"--rune-script"|"--help")));
    if !tooling&&!rune::single_instance("org.ofussr.FilmMeta"){return}
    let incoming=if tooling{Vec::new()}else{import::args(argv,std::env::current_dir().ok())};
    rune::set_app_id("org.ofussr.FilmMeta");
    #[cfg(target_os="windows")]
    rune::set_app_icon_resource(icon_resource::GROUP_ID);
    #[cfg(not(target_os="windows"))]
    if let Err(e)=rune::set_app_icon(include_bytes!("../assets/filmmeta.png").to_vec()){eprintln!("FilmMeta icon: {e}");}
    configure_locale("ru");
    let app=App::new(AppSpec::<State>{
        poll:Some(poll_menu),
        scenes:&[("dark",|s|s.dark=true),("all",|s|s.all=true),("english",|s|s.language="en")],
        ..AppSpec::new("FilmMeta",(1040.0,760.0),State::default,view)
    });
    let app=app.cpu_first(rune::CpuFirst::Gpu).on_open_files(|s,paths,_|{start(s,paths.to_vec());if let Some(h)=&s.handle{h.open()}})
      .on_open_args(|s,launch,_|{start(s,import::args(launch.args,launch.cwd));if let Some(h)=&s.handle{h.open()}});
    let app=app_menu(&State::default()).into_iter().fold(app,|app,item|app.menu_item(item));
    let handle=app.handle();
    app.init(move||{
        let mut s=State::default();s.handle=Some(handle);s.queue=incoming;load_preview_settings(&mut s);configure_locale(s.language);
        if let Some(paths)=std::env::var_os("FILMMETA_DEMO_FILES"){
            s.entries=std::env::split_paths(&paths).map(|p|{let r=read_photo(&p);(p,Some(r))}).collect();
            if !s.entries.is_empty(){s.selected=Some(0);}
        }
        s
    }).run();
}


#[cfg(test)]
mod desktop_tests {
    use super::*;
    #[test]
    fn timeout_preserves_single_worker_and_ignores_stale_watchdog(){
        let mut s=State::default();
        s.preview_open=true;s.preview_running=true;s.preview_active=7;s.preview_generation=8;
        expire_preview(&mut s,6);
        assert!(!s.preview_timed_out);
        assert!(!s.preview_stop.load(Ordering::Relaxed));
        expire_preview(&mut s,7);
        assert!(s.preview_timed_out && s.preview_running);
        assert!(s.preview_stop.load(Ordering::Relaxed));
        assert_eq!(s.preview_info,"preview.timeout");
        assert!(s.preview_pixels.is_none());
    }
    #[test]
    fn console_diagnostic_is_ascii(){
        assert_eq!(ascii_diag("JPEG · 1920 × 2560 → sRGB"),"JPEG | 1920 x 2560 -> sRGB");
        assert!(ascii_diag("профиль").is_ascii());
    }
    #[test]
    fn localized_diagnostics_preserve_details(){
        let mut s=State::default();
        s.language="fr";
        assert_eq!(diagnostic(&s,"Invalid ICC profile: 123"),"Profil ICC invalide : 123");
        assert_eq!(diagnostic(&s,"OS error 5"),"Détails : OS error 5");
        s.language="de";
        assert_eq!(diagnostic(&s,"Incomplete image header"),"Unvollständiger Bildheader");
    }
    #[test]
    fn renderer_description_distinguishes_cpu_hardware_and_software(){
        let mut s=State::default();s.language="en";
        assert_eq!(render_description(&s),"CPU (software rendering)");
        s.renderer_info=Some(("Vulkan".into(),"Test adapter".into(),false));
        assert_eq!(render_description(&s),"GPU · Vulkan · Test adapter");
        s.renderer_info=Some(("DirectX 12".into(),"WARP".into(),true));
        assert_eq!(render_description(&s),"Software GPU · DirectX 12 · WARP");
        s.renderer_info=None;
        assert_eq!(render_description(&s),"CPU (software rendering)");
    }
    #[test]
    fn localization_dictionary_keys_match(){
        for (lang,_,_) in LANGUAGES {assert_eq!(dict(lang).keys().collect::<Vec<_>>(),dict("en").keys().collect::<Vec<_>>());}
        assert_eq!(dict("ru")["menu.file"],"Файл");
        assert_eq!(dict("en")["menu.file"],"File");
        for f in catalog(){assert!(dict("ru").contains_key(&f.label_key));}
    }

}
