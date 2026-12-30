// Read only the chosen translation of the retail parallel arrays. No
// references to unloaded sound packages. The game uses a UTF-16BE ini.
use std::{path::Path,io::{BufReader,Read},fs::File};
#[derive(Default)]
pub struct Lines {
    key:Option<(std::path::PathBuf,usize)>,rows:Vec<(u64,u32,u16,u16,f32,i32,u32,u32)>,actors:Vec<(String,String,u32,u32)>,pub defaults:[u32;5],
    text:String, last:Vec<(u64,f32)>,
}
fn color65(s:&str)->u32{
    let mut c=0;
    for kv in s.trim_matches(['(',')']).split(','){
        let Some((k,x))=kv.trim().split_once('=')else{continue};
        let Ok(b)=x.trim().parse::<u8>()else{continue};
        match k{"R"=>c|=b as u32,"G"=>c|=(b as u32)<<8,"B"=>c|=(b as u32)<<16,_=>continue}
    }
    c
}
fn hash(s:&str)->u64{s.bytes().fold(14695981039346656037u64,|h,c|(h^c.to_ascii_lowercase() as u64).wrapping_mul(1099511628211))}
fn value(s:&str,lang:usize)->&str{
    let s=s.split_once("=(").map_or(s,|(_,v)|v).trim_end_matches(')');
    let mut quote=false;let mut prev=0;let mut i=0;
    for (p,c) in s.char_indices(){
        if c=='"' && !s[..p].ends_with('\\'){quote=!quote}
        if c==','&&!quote{
            if lang==i{return s[prev..p].trim().trim_matches('"')}
            prev=p+1;i+=1;
        }
    }
    if i==lang{s[prev..].trim().trim_matches('"')}else{""}
}
impl Lines {
    pub fn load(&mut self,path:&Path,lang:usize)->usize{
        if self.key.as_ref().is_some_and(|(p,l)|p==path && *l==lang){return self.rows.len()}
        *self=Self::default();self.key=Some((path.to_owned(),lang));
        let Ok(file)=File::open(path)else{return 0};
        let mut r=BufReader::with_capacity(65536,file);
        let mut pair=[0;2];if r.read_exact(&mut pair).is_err(){return 0}
        let little=pair==[255,254];
        let narrow=!little && pair!=[254,255];
        let mut buf=Vec::with_capacity(512);
        let mut name=String::new();let mut line=String::new();let mut sound=String::new();
        let mut time=0.;let mut priority=0;let mut nc=0;let mut tc=0;
        self.defaults=[0x1973ff,0xb9b9b9,0x5ffacd,0xb9b9b9,0x2d2dff];
        loop {
            let end=if narrow{r.read_exact(&mut pair[..1]).is_err()}else{r.read_exact(&mut pair).is_err()};
            if end&&buf.is_empty(){break}
            let x=if end{10}else if narrow{pair[0] as u16}else if little{u16::from_le_bytes(pair)}else{u16::from_be_bytes(pair)};
            if x!=10{if x!=13&&buf.len()<8192{buf.push(x)}continue}
            let row=if narrow{String::from_utf8_lossy(&buf.iter().map(|&v|v as u8).collect::<Vec<_>>()).into_owned()}else{String::from_utf16_lossy(&buf)};
            buf.clear();
            let Some((key,v))=row.trim().split_once('=')else{continue};
            match key{
                "DefaultNameColor"=>self.defaults[0]=color65(v),
                "DefaultColor"=>self.defaults[1]=color65(v),
                "AppealForPlayerColor"=>self.defaults[2]=color65(v),
                "EnemyColor"=>self.defaults[3]=color65(v),
                "PlayerColor"=>self.defaults[4]=color65(v),
                "ActorID"=>self.actors.push((v.trim_matches('"').to_owned(),String::new(),0,0)),
                "ActorName"=>if let Some(row)=self.actors.last_mut(){row.1=value(v,lang).to_owned()},
                "ActorNameColor"=>if let Some(row)=self.actors.last_mut(){row.2=color65(v)},
                "ActorTextColor"=>if let Some(row)=self.actors.last_mut(){row.3=color65(v)},
                "NameColor"=>nc=color65(v),
                "TextColor"=>tc=color65(v),
                "SubSound"=>{nc=0;tc=0;sound.clear();name.clear();line.clear();priority=0;time=0.;
                    if let Some((_,s))=v.split_once('\''){sound.push_str(s.trim_end_matches('\''));}},
                "SpeakerName"=>name.push_str(value(v,lang)),
                "Subtitle"=>line.push_str(&value(v,lang).replace("\\\"","\"").replace("\\n","\n")),
                "Priority"=>priority=v.parse().unwrap_or(0),
                "DisplayTime"=>{time=value(v,lang).parse::<f32>().unwrap_or(0.);if time<=0.{time=value(v,0).parse().unwrap_or(0.);}},
                "SubTag"=>{
                    let offset=self.text.len() as u32;
                    self.text.push_str(&name);self.text.push_str(&line);
                    for (id, tag) in [(&sound[..],false),(v.trim_matches('"'),true)] {
                        if !id.is_empty() {
                            let key = hash(id) ^ if tag { u64::MAX } else { 0 };
                            self.rows.push((key,offset,name.len() as u16,line.len() as u16,time,priority,nc,tc));
                        }
                    }
                },_=>{}
            }
        }
        self.rows.sort_by_key(|row| row.0);
        self.rows.dedup_by_key(|row| row.0);
        self.rows.len()
    }
    pub fn take(&mut self,key:&str,now:f32)->Option<(String,String,f32,i32)>{
        self.take65(key,now,"").map(|(a,b,c,d,_,_)|(a,b,c,d))
    }
    pub fn take65(&mut self,key:&str,now:f32,actor:&str)->Option<(String,String,f32,i32,u32,u32)>{
        self.take_kind96(key, now, actor, false)
    }

    pub fn take_kind96(&mut self,key:&str,now:f32,actor:&str,tag:bool)->Option<(String,String,f32,i32,u32,u32)>{
        let h = hash(key) ^ if tag { u64::MAX } else { 0 };
        let &(_,p,m,n,t,k,mut nc,mut tc)=self.rows.get(self.rows.binary_search_by_key(&h,|r|r.0).ok()?)?;
        if !tag {
            self.last.retain(|&(_,a)|now>=a && now-a<=5.);
            if self.last.iter().any(|&(v,_)|v==h){return None}
            self.last.push((h,now));
        }
        if n == 0 { return None }
        let a=p as usize;let b=a+m as usize;
        let mut name=self.text[a..b].to_owned();
        if !actor.is_empty() && let Some((_,label,who,say))=self.actors.iter().rev().find(|r|r.0.eq_ignore_ascii_case(actor)){
            if !label.is_empty(){name=label.clone()}
            if *who!=0{nc=*who}
            if *say!=0{tc=*say}
        }
        Some((name,self.text[b..b+n as usize].to_owned(),t,k,if nc==0{self.defaults[0]}else{nc},tc))
    }
}

