use super::*;
use filmmeta_core::has_custom_value;

#[derive(Clone)]
pub(super) struct Job { pub index:usize, pub path:PathBuf, pub patch:WritePatch }
pub(super) enum Outcome { Saved(Option<PathBuf>), Unchanged, Failed(String), Cancelled }
pub(super) struct BatchLine { pub path:PathBuf, pub outcome:Outcome }
pub(super) struct Pending {
    pub jobs:Vec<Job>, pub skipped:Vec<BatchLine>, pub incompatible:usize,
    pub deletes:usize, pub methods:usize, pub protected:usize, pub options:WriteOptions,
}
pub(super) fn snapshot(s:&State,i:usize)->Option<&MetadataSnapshot>{
    match s.entries.get(i){Some((_,Some(Ok(v))))=>Some(v),_=>None}
}
pub(super) fn targets(s:&State)->Vec<usize>{
    if s.marked.is_empty(){s.selected.filter(|i|snapshot(s,*i).is_some()).into_iter().collect()}
    else{s.marked.iter().copied().filter(|i|snapshot(s,*i).is_some()).collect()}
}
pub(super) fn active_role(role:&str,method:&str)->bool{
    match role{"scanner"=>method=="scan","copy_camera"|"copy_lens"=>method=="camera",_=>true}
}
pub(super) fn edit(s:&mut State){
    if s.busy||s.editing{return;}
    let targets=targets(s);
    if targets.is_empty(){return;}
    let mut draft=BTreeMap::new();let mut mixed=BTreeSet::new();
    for f in catalog(){
        let first=snapshot(s,targets[0]).unwrap().values.get(&f.id).cloned().unwrap_or_default();
        let same=targets.iter().all(|i|snapshot(s,*i).unwrap().values.get(&f.id).map(String::as_str).unwrap_or("")==first);
        if !same {mixed.insert(f.id.clone());}
        draft.insert(f.id.clone(),TextEdit::new(if same{first.as_str()}else{""}));
    }
    s.method=if targets.len()==1{snapshot(s,targets[0]).unwrap().values.get("method").cloned().unwrap_or_default()}else{String::new()};
    if !targets.contains(&s.selected.unwrap_or(usize::MAX)){s.selected=Some(targets[0]);refresh_preview(s);}
    s.targets=targets;s.draft=draft;s.mixed=mixed;s.apply.clear();s.remove.clear();s.pending=None;s.results.clear();
    s.error.clear();s.notice.clear();s.editing=true;s.about=false;s.licenses=false;s.preview_wide=false;
}
pub(super) fn discard(s:&mut State){
    if !s.busy{s.editing=false;s.draft.clear();s.targets.clear();s.apply.clear();s.remove.clear();s.mixed.clear();s.pending=None;s.error.clear();}
}
pub(super) fn plan_batch(s:&State)->Result<Pending,String>{
    let mut jobs=Vec::new();let mut skipped=Vec::new();let mut incompatible=0;let mut deletes=0;let mut methods=0;let mut protected=0;
    let multi=s.targets.len()>1;
    for &i in &s.targets{
        let Some(snap)=snapshot(s,i) else{continue;};
        let path=s.entries[i].0.clone();
        let old_method=snap.values.get("method").map(String::as_str).unwrap_or("");
        let effective=if s.method.is_empty(){old_method}else{s.method.as_str()};
        let mut patch=WritePatch::new();
        if effective!=old_method && !effective.is_empty(){patch.insert("method".into(),effective.into());methods+=1;}
        for f in catalog(){
            let Some(v)=s.draft.get(&f.id) else{continue;};
            let value=v.text.trim();
            let old=snap.values.get(&f.id).map(String::as_str).unwrap_or("");
            let remove=s.remove.contains(&f.id);
            let requested=if multi{s.apply.contains(&f.id)||remove}else{value!=old||remove};
            if !requested{continue;}
            if !active_role(&f.role,effective){incompatible+=1;continue;}
            if remove || value.is_empty(){
                if multi && !remove{return Err(fmt_tr(s,"batch.blank",&[("field",tr(s,&f.label_key))]));}
                if has_custom_value(snap,&f.id){patch.insert(f.id.clone(),String::new());deletes+=1;}else if !old.is_empty(){protected+=1;}
            }else if value!=old || (multi && !has_custom_value(snap,&f.id)){
                patch.insert(f.id.clone(),value.into());
            }
        }
        if patch.is_empty(){skipped.push(BatchLine{path,outcome:Outcome::Unchanged});}
        else{jobs.push(Job{index:i,path,patch});}
    }
    if jobs.is_empty(){return Err(tr(s,"batch.no_changes"));}
    Ok(Pending{jobs,skipped,incompatible,deletes,methods,protected,options:WriteOptions{standard_exif:s.standard,analog_exif:s.analog}})
}
pub(super) fn save(s:&mut State){
    if !s.editing||s.busy||s.preview_running||s.pending.is_some(){return;}
    match plan_batch(s){
        Ok(p)=>{
            let confirm=!s.backup||s.targets.len()>1 || p.deletes>0 || p.methods>0 || p.protected>0 || p.incompatible>0;
            s.pending=Some(p);s.error.clear();
            if !confirm{commit(s);}
        },Err(e)=>s.error=e,
    }
}
fn execute_jobs(jobs:Vec<Job>,options:WriteOptions,keep:bool,stop:&AtomicBool,mut notify:impl FnMut(Job,Option<Result<filmmeta_core::WriteReport,String>>)){
    for job in jobs{
        let result=if stop.load(Ordering::Relaxed){None}
            else{Some(std::panic::catch_unwind(std::panic::AssertUnwindSafe(||filmmeta_core::write_with_backup(&job.path,&job.patch,options,keep))).unwrap_or_else(|_|Err("Metadata writer panicked".into())))};
        notify(job,result);
    }
}
pub(super) fn commit(s:&mut State){
    if s.busy||s.preview_running{return;}
    let Some(handle)=s.handle.clone() else{return;};
    let Some(p)=s.pending.take() else{return;};
    let options=p.options;let keep=s.backup;
    s.write_total=p.jobs.len();s.write_done=0;s.results=p.skipped;
    s.cancel=Arc::new(AtomicBool::new(false));let stop=s.cancel.clone();
    s.busy=true;s.writing=true;s.error.clear();s.notice.clear();
    if let Err(e)=rune::task::spawn("FilmMeta metadata writing",move||{
        execute_jobs(p.jobs,options,keep,&stop,|job,result|{
            let Job{index,path,..}=job;
            handle.update(move|s:&mut State,_:&mut Tx|{
                let outcome=match result{
                    Some(Ok(report))=>{
                        if let Some(entry)=s.entries.get_mut(index){if entry.0==path{entry.1=Some(Ok(report.snapshot));}}
                        Outcome::Saved(report.backup)
                    },Some(Err(e))=>Outcome::Failed(e),None=>Outcome::Cancelled,
                };
                s.results.push(BatchLine{path,outcome});s.write_done+=1;
            });
        });
        handle.update(move|s:&mut State,_:&mut Tx|{
            s.busy=false;s.writing=false;discard(s);s.marked.clear();
            if s.preview_open && s.preview_pixels.is_none() {refresh_preview(s);}
        });
    }){s.busy=false;s.writing=false;s.error=e.to_string();}
}
pub(super) fn toggle_mark(s:&mut State,i:usize){
    if !s.busy&&!s.editing && snapshot(s,i).is_some(){
        if !s.marked.remove(&i){s.marked.insert(i);}
    }
}
pub(super) fn mark_all(s:&mut State){
    if s.busy||s.editing{return;}
    let valid:BTreeSet<_>=(0..s.entries.len()).filter(|i|snapshot(s,*i).is_some()).collect();
    if s.marked==valid{s.marked.clear();}else{s.marked=valid;}
}
pub(super) fn results_view(s:&State,t:Theme)->El{
    let mut counts=(0,0,0,0);
    for r in &s.results{match r.outcome{Outcome::Saved(_)=>counts.0+=1,Outcome::Unchanged=>counts.1+=1,Outcome::Failed(_)=>counts.2+=1,Outcome::Cancelled=>counts.3+=1}}
    let out=col().key("write-results").w_full().padding(10.0).gap(5.0).border(1.0,t.card_border).radius(7.0)
      .child(text(tr(s,"batch.results")).font(type_::TITLE).color(t.text))
      .child(text(fmt_tr(s,"batch.summary",&[("saved",counts.0.to_string()),("unchanged",counts.1.to_string()),("failed",counts.2.to_string()),("cancelled",counts.3.to_string())])).w_full().wrap().font(type_::LABEL).color(t.text));
    out.child(col().w_full().gap(5.).key("result-list").virtual_rows(s.results.len(),48.,|_:&State,i|format!("r-{i}").into(),move|s:&State,idx|{
        let Some(r)=s.results.get(idx) else{return el()};
        let line=match &r.outcome{
            Outcome::Saved(None)=>tr(s,"file.no_backup"),Outcome::Saved(Some(backup))=>fmt_tr(s,"batch.saved",&[("backup",backup.to_string_lossy().into_owned())]),
            Outcome::Unchanged=>tr(s,"batch.unchanged"),
            Outcome::Failed(e)=>fmt_tr(s,"batch.failed",&[("error",diagnostic(s,e))]),
            Outcome::Cancelled=>tr(s,"batch.cancelled"),
        };
        col().key(format!("result-{idx}")).gap(2.0)
          .child(text(r.path.to_string_lossy().into_owned()).w_full().wrap_anywhere().font(type_::LABEL).color(t.text))
          .child(text(line).w_full().wrap_anywhere().font(type_::LABEL).color(t.text_secondary))
    }))
}
pub(super) fn confirmation_view(s:&State,t:Theme,p:&Pending)->El{
    col().key("confirm-batch").gap(7.0).padding(9.0).radius(8.0).border(1.0,t.card_border)
        .child(text(tr(s,"batch.confirm")).font(type_::TITLE).color(t.text))
        .child(text(fmt_tr(s,"batch.confirm_counts",&[("count",p.jobs.len().to_string()),("skipped",p.skipped.len().to_string()),("deletes",p.deletes.to_string()),("methods",p.methods.to_string()),("incompatible",p.incompatible.to_string()),("protected",p.protected.to_string())])).w_full().wrap().font(type_::BODY).color(t.text))
        .child(if p.deletes>0||p.methods>0||p.protected>0{text(tr(s,"batch.clear_warning")).w_full().wrap().font(type_::LABEL).color(t.text_secondary)}else{el()})
        .child(backup_toggle(s,t))
        .child(row().gap(8.0).child(button("confirm-back",tr(s,"batch.back"),t,false).on_press(|s:&mut State|s.pending=None))
          .child(button("confirm-save",tr(s,"batch.commit"),t,true).disabled(s.preview_running).on_press(commit)))
}
pub(super) fn job_view(_s:&State,t:Theme,p:&Pending)->El{
    col().w_full().gap(8.).key("job-list").virtual_rows(p.jobs.len(),84.,|_:&State,i|format!("j-{i}").into(),move|s:&State,i|{
        let Some(job)=s.pending.as_ref().and_then(|p|p.jobs.get(i))else{return el()};
        let fields=job.patch.iter().map(|(k,v)|{
            let label=if k=="method"{tr(s,"batch.method")}else{catalog().iter().find(|f|f.id==*k).map(|f|format!("{} / {}",tr(s,&format!("role.{}",f.role)),tr(s,&f.label_key))).unwrap_or_else(||k.clone())};
            format!("{label}: {}",if v.is_empty(){tr(s,"batch.remove")}else if k=="method"{tr(s,if v=="scan"{"batch.scan"}else{"batch.camera"})}else{v.clone()})
        }).collect::<Vec<_>>().join("\n");
        col().key(format!("confirm-job-{}",job.index)).gap(3.0).padding(8.0).border(1.0,t.card_border).radius(6.0)
            .child(text(job.path.to_string_lossy().into_owned()).w_full().wrap_anywhere().font(type_::BODY).color(t.text))
            .child(text(fields).w_full().wrap().font(type_::LABEL).color(t.text_secondary))
    })
}

#[cfg(test)]
mod tests{
    use super::*;
    fn state()->State{
        let mut s=State::default();
        for (i,method) in ["scan","camera","scan"].iter().enumerate(){
            let mut raw=filmmeta_core::RawMetadata::default();
            raw.xmp.insert("Xmp.fm.DigitizationType".into(),method.to_string());
            raw.xmp.insert("Xmp.fm.FilmName".into(),format!("Film {i}"));
            s.entries.push((PathBuf::from(format!("test{i}.jpg")),Some(Ok(filmmeta_core::resolve(raw)))));
        }
        s.selected=Some(0);s.marked.extend([0,1,2]);edit(&mut s);s
    }
    #[test] fn mixed_and_untouched_fields_are_never_overwritten(){
        let mut s=state();assert!(s.mixed.contains("film.name"));
        assert!(plan_batch(&s).is_err());
        s.apply.insert("film.iso".into());s.draft.insert("film.iso".into(),TextEdit::new("200"));
        let p=plan_batch(&s).unwrap();assert_eq!(p.jobs.len(),3);
        assert!(p.jobs.iter().all(|j|j.patch.len()==1&&j.patch["film.iso"]=="200"));
    }
    #[test] fn keep_method_only_updates_compatible_files(){
        let mut s=state();
        s.apply.insert("scanner.model".into());s.draft.insert("scanner.model".into(),TextEdit::new("Plustek"));
        let p=plan_batch(&s).unwrap();assert_eq!(p.jobs.len(),2);assert_eq!(p.skipped.len(),1);assert_eq!(p.incompatible,1);
        assert!(p.jobs.iter().all(|j|!j.patch.contains_key("method")));
    }
    #[test] fn mixed_blank_requires_explicit_delete(){
        let mut s=state();s.apply.insert("film.name".into());assert!(plan_batch(&s).is_err());
        s.remove.insert("film.name".into());let p=plan_batch(&s).unwrap();assert_eq!(p.deletes,3);assert!(p.jobs.iter().all(|j|j.patch["film.name"].is_empty()));
    }
    #[test] fn cancellation_stops_before_the_next_file(){
        let dir=std::env::temp_dir().join(format!("filmmeta-alpha3-stop-{}",std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let original=include_bytes!("../../../demo-data/empty-jpeg.jpg");
        let jobs=(0..2).map(|index|{
            let path=dir.join(format!("{index}.jpg"));std::fs::write(&path,original).unwrap();
            let patch=[("film.name".to_string(),"Gold 200".to_string())].into_iter().collect();
            Job{index,path,patch}
        }).collect();
        let stop=AtomicBool::new(false);let mut count=0;
        execute_jobs(jobs,WriteOptions::default(),true,&stop,|job,result|{
            if count==0{assert!(result.unwrap().is_ok());stop.store(true,Ordering::Relaxed);}
            else{assert!(result.is_none());assert_eq!(std::fs::read(job.path).unwrap(),original);}
            count+=1;
        });
        assert_eq!(count,2);
        std::fs::remove_dir_all(dir).unwrap();
    }

}
