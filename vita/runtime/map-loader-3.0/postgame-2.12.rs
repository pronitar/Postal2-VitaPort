//! Permanent campaign completions. Never write these from the DEV unlock switches.
use std::{path::Path, fs, io::{self,Write,Read}};
use p2_vm::awards211::Profile;

fn read(path:&Path)->Option<(u32,u8)>{
    let mut bytes=[0u8;16];
    let mut f=fs::File::open(path).ok()?;
    if f.metadata().ok()?.len()!=16{return None}
    f.read_exact(&mut bytes).ok()?;
    if &bytes[..4]!=b"P2F1" || bytes[8]>15 || bytes[9..12]!=[0;3] ||
       bytes[12..]!=sum(&bytes[..12]).to_le_bytes(){return None}
    Some((u32::from_le_bytes(bytes[4..8].try_into().ok()?),bytes[8]))
}
fn sum(s:&[u8])->u32{s.iter().fold(2166136261,|a,&b|(a^u32::from(b)).wrapping_mul(16777619))}
fn record(root:&Path)->(u32,u8,usize){
    ["finish-a.dat","finish-b.dat"].iter().enumerate()
        .filter_map(|(i,f)|read(&root.join(f)).map(|(g,c)|(g,c,i))).max().unwrap_or((0,0,1))
}
fn access(mask:u8)->i32 {
    // All campaign endings open Cheats. The main story is needed for Enhanced.
    if mask & 5 != 0 {3} else if mask!=0 {1} else {0}
}
// These bits affect the new-game form only. Never persist them in the finish record.
fn day_bits86(mask:u8)->i32{
    let friday=mask&5!=0;
    let sunday=mask&6!=0;
    4*i32::from(friday)+8*i32::from(sunday)+16*i32::from(friday||sunday)+32*i32::from(mask&8!=0)
}
#[test]
fn separate_day_unlocks86(){
    assert_eq!(day_bits86(0),0);
    assert_eq!(day_bits86(1),4|16);
    assert_eq!(day_bits86(2),8|16);
    assert_eq!(day_bits86(4),4|8|16);
    assert_eq!(day_bits86(8),32);
    assert_eq!(day_bits86(15),60);
}
pub(super) fn menu_access86(root:&Path)->i32{
    let mut mask=record(root).1;
    let mut bits=access(mask);
    let mut p=Profile::default();
    if p.open(root).is_ok(){
        if p.unlocked("GameComplete"){bits|=3}
        if p.unlocked("FridayComplete"){mask|=1}
        if p.unlocked("SundayComplete"){mask|=2}
        if p.unlocked("PLFridayComplete"){mask|=8}
        if mask!=0{bits|=1}
    }
    bits|day_bits86(mask)
}
pub(super) fn load(root:&Path)->i32{
    let mut p=Profile::default();
    let mut bits=access(record(root).1);
    if p.open(root).is_ok(){
        if p.unlocked("GameComplete"){bits|=3}
        if ["FridayComplete","SundayComplete","PLFridayComplete"].iter().any(|key|p.unlocked(key)){bits|=1}
    }
    bits
}
pub(super) fn finish(root:&Path,campaign:usize)->io::Result<i32>{
    if campaign>=4 {return Err(io::Error::other("Invalid campaign"))}
    let (generation,mask,old)=record(root);
    let next=mask|(1<<campaign);
    if next!=mask {
        let n=generation.checked_add(1).ok_or_else(||io::Error::other("Finish generation exhausted"))?;
        let path=root.join(["finish-a.dat","finish-b.dat"][old^1]);
        let mut body=[0;16];
        body[..4].copy_from_slice(b"P2F1");
        body[4..8].copy_from_slice(&n.to_le_bytes());
        body[8]=next;
        let hash=sum(&body[..12]);
        body[12..].copy_from_slice(&hash.to_le_bytes());
        {let mut f=fs::File::create(&path)?;f.write_all(&body)?;f.flush()?;}
        if read(&path)!=Some((n,next)){return Err(io::Error::other("Finish verification failed"))}
    }
    Ok(access(next))
}
#[test]
fn own_file_and_recover(){
    let root=std::env::current_dir().unwrap().join(format!("finish-test-{}",std::process::id()));
    fs::create_dir(&root).unwrap();
    assert_eq!(load(&root),0);
    assert_eq!(finish(&root,3).unwrap(),1);
    assert_eq!(finish(&root,0).unwrap(),3);
    assert_eq!(load(&root),3);
    fs::write(root.join("finish-b.dat"),b"torn").unwrap();
    assert_eq!(load(&root),1);
    assert_eq!(finish(&root,2).unwrap(),3);
    assert_eq!(load(&root),3);
    for f in ["finish-a.dat","finish-b.dat"]{fs::remove_file(root.join(f)).unwrap()}
    fs::remove_dir(root).unwrap();
}
