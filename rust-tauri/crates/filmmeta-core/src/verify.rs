//! Independent classic-TIFF structural and image-payload verification.
//! Never trust a successful writer return value alone.
use sha2::{Digest,Sha256};
use std::{collections::{BTreeMap,BTreeSet},fs::File,io::{Read,Seek,SeekFrom},path::Path};
type Key=(String,u16);
type TagData=(u16,u32,[u8;32]);
#[derive(Debug,PartialEq,Eq)]
pub(crate) struct Inventory{
    pub tags:BTreeMap<Key,TagData>,
    images:BTreeMap<(String,u16,usize),(u64,[u8;32])>,
    ifds:BTreeSet<String>,
}
impl Inventory {
    pub fn image_count(&self)->usize{self.images.len()}
    pub fn compare(&self,other:&Self,allowed:&BTreeSet<Key>)->Result<(),String>{
        if self.images!=other.images{return Err("Verification failed: TIFF image strips/tiles or previews changed".into());}
        // Only an explicitly requested standard mirror may create an EXIF directory.
        if self.ifds!=other.ifds {
            let mut expected=self.ifds.clone();
            if allowed.iter().any(|(k,_)|k=="IFD0/34665:0") {expected.insert("IFD0/34665:0".into());}
            if expected!=other.ifds{return Err("Verification failed: TIFF directory topology changed".into());}
        }
        for key in self.tags.keys().chain(other.tags.keys()){
            if !allowed.contains(key) && self.tags.get(key)!=other.tags.get(key){
                return Err(format!("Verification failed: TIFF tag {} in {} changed",key.1,key.0));
            }
        }
        Ok(())
    }
}
pub(crate) fn digest(path:&Path)->Result<[u8;32],String>{
    let mut f=File::open(path).map_err(|e|e.to_string())?;let n=f.metadata().map_err(|e|e.to_string())?.len();
    hash_range(&mut f,0,n)
}
fn hash_range(f:&mut File,pos:u64,len:u64)->Result<[u8;32],String>{
    f.seek(SeekFrom::Start(pos)).map_err(|e|e.to_string())?;
    let mut h=Sha256::new();let mut remaining=len;let mut buf=[0u8;65536];
    while remaining>0{let n=remaining.min(buf.len() as u64) as usize;f.read_exact(&mut buf[..n]).map_err(|e|e.to_string())?;h.update(&buf[..n]);remaining-=n as u64;}
    Ok(h.finalize().into())
}
struct Walk{f:File,len:u64,le:bool,seen:BTreeSet<u32>,total:u64,out:Inventory}
#[derive(Clone)]
struct Entry {typ:u16,count:u32,field:[u8;4],size:u64}
impl Walk {
    fn u16(&self,b:&[u8])->u16{let a=[b[0],b[1]];if self.le{u16::from_le_bytes(a)}else{u16::from_be_bytes(a)}}
    fn u32(&self,b:&[u8])->u32{let a=[b[0],b[1],b[2],b[3]];if self.le{u32::from_le_bytes(a)}else{u32::from_be_bytes(a)}}
    fn range(&self,p:u64,n:u64)->Result<(),String>{if p.checked_add(n).is_none_or(|v|v>self.len){Err("TIFF offset outside file".into())}else{Ok(())}}
    fn bytes(&mut self,p:u64,n:usize)->Result<Vec<u8>,String>{
        self.range(p,n as u64)?;self.f.seek(SeekFrom::Start(p)).map_err(|e|e.to_string())?;
        let mut v=vec![0;n];self.f.read_exact(&mut v).map_err(|e|e.to_string())?;Ok(v)
    }
    fn values(&mut self,e:&Entry)->Result<Vec<u32>,String>{
        if e.size>16*1024*1024{return Err("TIFF offset array exceeds verification limit".into());}
        let b=if e.size<=4 {e.field[..e.size as usize].to_vec()}else{self.bytes(self.u32(&e.field) as u64,e.size as usize)?};
        match e.typ {1=>Ok(b.iter().map(|v|*v as u32).collect()),3=>Ok(b.chunks_exact(2).map(|v|self.u16(v) as u32).collect()),4|13=>Ok(b.chunks_exact(4).map(|v|self.u32(v)).collect()),_=>Err("Unsupported TIFF pointer/count type".into())}
    }
    fn hash(&mut self,p:u64,n:u64)->Result<[u8;32],String>{
        self.range(p,n)?;
        self.total=self.total.checked_add(n).ok_or("TIFF verification budget exceeded")?;
        if self.total>self.len.saturating_mul(3){return Err("TIFF verification budget exceeded".into());}
        hash_range(&mut self.f,p,n)
    }
    fn walk(&mut self,p:u32,key:String,depth:usize)->Result<(),String>{
        if p==0{return Ok(());}
        if depth>128 || self.seen.len()>=4096 || !self.seen.insert(p){return Err("Cyclic/shared or excessively nested TIFF directories".into());}
        self.out.ifds.insert(key.clone());
        let count_bytes=self.bytes(p as u64,2)?;let count=self.u16(&count_bytes) as usize;
        let data=self.bytes(p as u64+2,count*12+4)?;
        let mut entries=BTreeMap::new();
        for entry in data[..count*12].chunks_exact(12){
            let tag=self.u16(entry);let typ=self.u16(&entry[2..]);let n=self.u32(&entry[4..]);
            let width=match typ{1|2|6|7=>1,3|8=>2,4|9|11|13=>4,5|10|12=>8,_=>return Err(format!("Unsupported TIFF field type {typ}; refusing write"))};
            let size=u64::from(n)*width;
            let e=Entry{typ,count:n,field:entry[8..12].try_into().unwrap(),size};
            if entries.insert(tag,e).is_some(){return Err(format!("Duplicate TIFF tag {tag}"));}
        }
        for (tag,e) in &entries{
            if matches!(*tag,330|34665|34853|40965|273|324|513|700) && (*tag!=700 || key=="IFD0"){continue;}
            let hash=if e.size<=4 {Sha256::digest(&e.field[..e.size as usize]).into()}else{self.hash(self.u32(&e.field) as u64,e.size)?};
            self.out.tags.insert((key.clone(),*tag),(e.typ,e.count,hash));
        }
        for (offsets,counts) in [(273,279),(324,325),(513,514)]{
            match (entries.get(&offsets),entries.get(&counts)){
                (None,None)=>{},
                (Some(o),Some(c))=>{
                    let oo=self.values(o)?;let nn=self.values(c)?;
                    if oo.len()!=nn.len(){return Err("TIFF image offset and byte count mismatch".into());}
                    for (i,(&pos,&n)) in oo.iter().zip(&nn).enumerate(){
                        let h=self.hash(pos as u64,n as u64)?;
                        self.out.images.insert((key.clone(),offsets,i),(n as u64,h));
                    }
                },
                _=>return Err("TIFF image offset or byte counts missing".into()),
            }
        }
        for id in [330,34665,34853,40965]{
            if let Some(e)=entries.get(&id){
                for (i,p) in self.values(e)?.into_iter().enumerate(){self.walk(p,format!("{key}/{id}:{i}"),depth+1)?;}
            }
        }
        self.walk(self.u32(&data[count*12..]),format!("{key}/next"),depth+1)
    }
}
pub(crate) fn tiff(path:&Path)->Result<Inventory,String>{
    let mut f=File::open(path).map_err(|e|e.to_string())?;let len=f.metadata().map_err(|e|e.to_string())?.len();
    let mut h=[0;8];f.read_exact(&mut h).map_err(|e|e.to_string())?;
    let le=match &h[..4]{b"II*\0"=>true,b"MM\0*"=>false,_=>return Err("Only classic TIFF supported for writing".into())};
    let mut w=Walk{f,len,le,seen:BTreeSet::new(),total:0,out:Inventory{tags:BTreeMap::new(),images:BTreeMap::new(),ifds:BTreeSet::new()}};
    w.walk(w.u32(&h[4..]),"IFD0".into(),0)?;
    if w.out.images.is_empty(){return Err("No TIFF image payload verified".into());}
    Ok(w.out)
}
