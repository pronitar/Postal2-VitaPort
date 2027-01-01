// PVS records occupy 64 bytes. Never grow a whole-map Vec in the Vita heap.
// A page also matches the read granularity of the geometry/texture bridge.
const FACES56:usize=PAGE53D/64;
#[derive(Default)]
struct Faces56{pages:Vec<Page600>,size:usize}
impl Faces56{
    fn len(&self)->usize{self.size}
    fn capacity(&self)->usize{self.pages.len()*FACES56}
    fn get(&self,i:usize)->&Triangle{&self.pages[i/FACES56][i%FACES56]}
    fn at(&mut self,i:usize)->&mut Triangle{&mut self.pages[i/FACES56][i%FACES56]}
    fn iter(&self)->impl Iterator<Item=&Triangle>{self.pages.iter().flat_map(|p|p.iter())}
    fn iter_mut(&mut self)->impl Iterator<Item=&mut Triangle>{self.pages.iter_mut().flat_map(|p|p.iter_mut())}
    fn truncate(&mut self,n:usize){
        self.pages.truncate(n.div_ceil(FACES56));
        if n%FACES56!=0{self.pages.last_mut().unwrap().truncate(n%FACES56);}
        self.size=n;
    }
    fn retain(&mut self,mut keep:impl FnMut(&Triangle)->bool){
        let mut to=0;
        for i in 0..self.len(){
            if keep(self.get(i)){
                if to!=i{*self.at(to)=*self.get(i);}
                to+=1;
            }
        }
        self.truncate(to);
    }
    fn sort56(&mut self,solid:usize,lightmaps:&LightMaps017)->Result500<()>{
        // Only the permutation is contiguous. A stable tie-break by source
        // index preserves the old triangle order (including coplanar faces).
        let n=self.len();
        if n>u32::MAX as usize{return Err("Geometry index limit".into())}
        const MASK:u64=(1<<21)-1;
        let mut keys=Vec::<u64>::new();
        if n>=256 && n<=1<<21 && keys.try_reserve_exact(n).is_ok(){
            for (i,t) in self.iter().enumerate(){
                let (mat,x,y)=batch_key(t);
                if mat>=1024 || !(-1024..1024).contains(&x) || !(-1024..1024).contains(&y) {break}
                let rank=lightmaps.rank(t.material);
                keys.push((mat as u64)<<54 | ((x+1024) as u64)<<43 | ((y+1024) as u64)<<32 | (rank as u64)<<21 | i as u64);
            }
            if keys.len()==n{
                let (a,b)=keys.split_at_mut(solid);
                a.sort_unstable();
                b.sort_unstable();
                for start in 0..n{
                    if (keys[start]&MASK) as usize==start{continue}
                    let saved=*self.get(start);
                    let mut j=start;
                    loop{
                        let next=(keys[j]&MASK) as usize;
                        keys[j]=j as u64;
                        if next==start{*self.at(j)=saved;break}
                        *self.at(j)=*self.get(next);
                        j=next;
                    }
                }
                return Ok(());
            }
        }
        drop(keys);
        let mut order=Vec::<u32>::new();
        order.try_reserve_exact(n).map_err(|_|format!("geometry index: {n}"))?;
        order.extend(0..n as u32);
        let (a,b)=order.split_at_mut(solid);
        for part in [a,b]{
            part.sort_unstable_by_key(|&i|(batch_key(self.get(i as usize)),lightmaps.rank(self.get(i as usize).material),i));
        }
        for start in 0..n{
            if order[start] as usize==start{continue}
            let saved=*self.get(start);
            let mut j=start;
            loop{
                let next=order[j] as usize;
                order[j]=j as u32;
                if next==start{*self.at(j)=saved;break}
                *self.at(j)=*self.get(next);
                j=next;
            }
        }
        Ok(())
    }
    fn groups56(&self,lightmaps:&LightMaps017)->usize{
        let mut groups=0;let mut prev=None;let mut len=0;
        for face in self.iter(){
            let key=lightmaps.group(face.material);
            if len==48 || prev!=Some(key){groups+=1;len=0;prev=Some(key);}
            len+=1;
        }
        groups
    }
    fn slice56(&self,offset:usize)->&[u8]{
        let page=&self.pages[offset/PAGE53D];
        // Triangle has no padding (checked next to interleave53d). The
        // last page may be shorter. Never expose its unused capacity.
        let bytes=unsafe{std::slice::from_raw_parts(page.as_ptr().cast::<u8>(),page.len()*64)};
        &bytes[offset%PAGE53D..]
    }
}
fn push_face53d(tris:&mut Faces56,face:Triangle)->Result500<()>{
    if tris.size%FACES56==0{
        let page=Page600::new(tris.pages.len(),tris.pages.last())?;
        tris.pages.push(page);
    }
    tris.pages.last_mut().unwrap().push(face);
    tris.size+=1;
    Ok(())
}

// A 1 MiB block owns sixteen non-overlapping 64 KiB triangle pages. Borrow
// unused CPU RAM only while preparing a scene. No CDRAM or GPU bindings.
#[cfg(target_os="vita")]
unsafe extern "C"{
    fn scene_block600(base:*mut usize)->i32;
    fn scene_free600(uid:i32);
}
struct Block600{base:usize,uid:i32}
impl Drop for Block600{
    fn drop(&mut self){
        #[cfg(target_os="vita")]
        unsafe{scene_free600(self.uid);}
    }
}
enum Page600 {
    Heap(Vec<Triangle>),
    External{owner:std::sync::Arc<Block600>,offset:usize,used:usize}
}
impl Page600 {
    fn new(index:usize,previous:Option<&Self>)->Result500<Self>{
        #[cfg(target_os="vita")]
        if index<24*16 {
            if index%16==0 {
                let mut base=0usize;
                let uid=unsafe{scene_block600(&mut base)};
                if uid>=0{
                    let block=Block600{base,uid};
                    if base!=0 && base%std::mem::align_of::<Triangle>()==0{
                        return Ok(Self::External{owner:std::sync::Arc::new(block),offset:0,used:0})
                    }
                }
            }else if let Some(Self::External{owner,offset,..})=previous{
                if *offset+PAGE53D<1024*1024{
                    return Ok(Self::External{owner:owner.clone(),offset:*offset+PAGE53D,used:0})
                }
            }
        }
        let mut page=Vec::new();
        page.try_reserve_exact(FACES56).map_err(|_|format!("geometry page {index}"))?;
        Ok(Self::Heap(page))
    }
    fn push(&mut self,t:Triangle){
        match self{
            Self::Heap(page)=>page.push(t),
            Self::External{owner,offset,used}=>{
                assert!(*used<FACES56);
                // Each page owns a distinct page-aligned subrange of its block.
                unsafe{((owner.base+*offset) as *mut Triangle).add(*used).write(t);}
                *used+=1;
            }
        }
    }
    fn truncate(&mut self,n:usize){
        match self{
            Self::Heap(page)=>page.truncate(n),
            Self::External{used,..}=>*used=(*used).min(n)
        }
    }
}
impl std::ops::Deref for Page600 {
    type Target=[Triangle];
    fn deref(&self)->&[Triangle]{
        match self{
            Self::Heap(page)=>page,
            Self::External{owner,offset,used}=>unsafe{std::slice::from_raw_parts((owner.base+*offset) as *const Triangle,*used)}
        }
    }
}
impl std::ops::DerefMut for Page600 {
    fn deref_mut(&mut self)->&mut [Triangle]{
        match self{
            Self::Heap(page)=>page,
            Self::External{owner,offset,used}=>unsafe{std::slice::from_raw_parts_mut((owner.base+*offset) as *mut Triangle,*used)}
        }
    }
}



