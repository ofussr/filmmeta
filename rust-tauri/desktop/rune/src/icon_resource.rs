// Standard Win32 .res format from the Windows-compatible multi-resolution ICO.
// MSVC link.exe accepts compiled resources directly.
pub const GROUP_ID: u16 = 101;
fn read16(b: &[u8], at: usize) -> Option<u16> { Some(u16::from_le_bytes(b.get(at..at+2)?.try_into().ok()?)) }
fn read32(b: &[u8], at: usize) -> Option<u32> { Some(u32::from_le_bytes(b.get(at..at+4)?.try_into().ok()?)) }
fn w16(b: &mut Vec<u8>, x: u16) { b.extend_from_slice(&x.to_le_bytes()); }
fn w32(b: &mut Vec<u8>, x: u32) { b.extend_from_slice(&x.to_le_bytes()); }
fn record(out: &mut Vec<u8>, kind: u16, id: u16, data: &[u8]) {
    w32(out,data.len() as u32); w32(out,32);
    for x in [0xffff,kind,0xffff,id] { w16(out,x); }
    w32(out,0); w16(out,if kind==0 {0} else {0x1030}); w16(out,0);
    w32(out,0); w32(out,0);
    out.extend_from_slice(data);
    while out.len()%4 != 0 {out.push(0);}
}
pub fn compile(ico: &[u8]) -> Option<Vec<u8>> {
    if read16(ico,0)? != 0 || read16(ico,2)? != 1 {return None}
    let count=read16(ico,4)?;
    if count==0 || count>128 {return None}
    let mut out=Vec::new(); record(&mut out,0,0,&[]);
    let mut group=ico.get(..6)?.to_vec();
    for i in 0..count {
        let p=6+usize::from(i)*16;
        let header=ico.get(p..p+16)?;
        let len=read32(header,8)? as usize;
        let offset=read32(header,12)? as usize;
        if len==0 || offset < 6+usize::from(count)*16 {return None}
        let data=ico.get(offset..offset.checked_add(len)?)?;
        let id=i+1;
        record(&mut out,3,id,data);
        group.extend_from_slice(&header[..12]); w16(&mut group,id);
    }
    record(&mut out,14,GROUP_ID,&group);
    Some(out)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn windows_bitmap_sizes_and_group_are_preserved() {
        let ico=include_bytes!("../assets/filmmeta-windows.ico");
        let res=compile(ico).unwrap();
        let count=read16(ico,4).unwrap() as usize;
        assert_eq!(count,7);
        assert_eq!(read32(&res,4),Some(32));
        let mut pos=32;
        for i in 0..count {
            let at=6+i*16;
            let size=read32(ico,at+8).unwrap() as usize;
            let offset=read32(ico,at+12).unwrap() as usize;
            assert_eq!(read16(&res,pos+10),Some(3));
            assert_eq!(read16(&res,pos+14),Some(i as u16+1));
            let payload=&ico[offset..offset+size];
            let w=if ico[at]==0 {256} else {u32::from(ico[at])};
            if w<=128 {
                assert_eq!(read32(payload,0),Some(40)); // BITMAPINFOHEADER
                assert_eq!(read32(payload,4),Some(w));
                assert_eq!(read32(payload,8),Some(2*w));
                assert_eq!(read16(payload,12),Some(1));
                assert_eq!(read16(payload,14),Some(32));
                assert_eq!(payload.len(),40+4*(w*w) as usize+((w+31)/32*4*w) as usize);
            } else {assert!(payload.starts_with(b"\x89PNG\r\n\x1a\n"));}
            assert_eq!(&res[pos+32..pos+32+size],payload);
            pos=(pos+32+size+3)&!3;
        }
        assert_eq!(read16(&res,pos+10),Some(14));
        assert_eq!(read16(&res,pos+14),Some(GROUP_ID));
        assert_eq!(read16(&res,pos+36),Some(count as u16));
        assert_eq!(res.len(),(pos+32+6+14*count+3)&!3);
        assert!(compile(&ico[..20]).is_none());
    }
}
