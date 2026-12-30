// Restrict TerrainInfo geometry to the BSP leaves that the level marks as
// terrain zones. Derive a compact tree and discard the editor model before
// loading any heightmaps. Negative children are terminal states.
struct Zone517 { plane:[f32;4], children:[i32;2] }
struct Terrain517 { nodes:Vec<Zone517>, root:i32, cut:usize, removed:usize }
impl Terrain517 {
    const KEEP:i32=-1;
    const HIDE:i32=-2;
    fn new(model:&Model, enabled:&[bool;256])->Self {
        let mut out=Self{nodes:Vec::new(),root:Self::KEEP,cut:0,removed:0};
        if model.nodes.is_empty() || !enabled.iter().any(|&v|v){return out}
        let mut done=vec![i32::MIN;model.nodes.len()];
        let mut stack=vec![(0usize,false)];
        let mut budget=model.nodes.len().saturating_mul(4);
        while let Some((i,visited))=stack.pop(){
            if budget==0 || i>=done.len(){return out}
            budget-=1;
            if done[i]!=i32::MIN{continue}
            let n=&model.nodes[i];
            if !visited{
                stack.push((i,true));
                for j in [n.front,n.back].into_iter().flatten(){stack.push((j,false));}
                continue
            }
            let mut sides=[0i32;2];
            for (s,c) in [n.back,n.front].into_iter().enumerate(){
                sides[s]=if let Some(j)=c {done[j]} else if enabled[n.zones[s] as usize] {Self::KEEP} else {Self::HIDE};
            }
            done[i]=if sides[0]==sides[1] {sides[0]} else {
                let next=out.nodes.len() as i32;
                out.nodes.push(Zone517{plane:n.plane,children:sides});next
            };
        }
        // Do not discard an entire terrain on malformed or unused zone tables.
        if done[0]>=0{out.root=done[0]}
        out
    }
    #[inline] fn dist(p:[f32;4],v:[f32;3])->f32{p[0]*v[0]+p[1]*v[1]+p[2]*v[2]-p[3]}
    fn push(&mut self,out:&mut Faces56,tri:Triangle)->Result500<()>{
        let mut next=self.root;
        while next>=0 {
            let node=&self.nodes[next as usize];
            let ds=tri.xyz.map(|v|Self::dist(node.plane,v));
            if ds.iter().all(|d|*d>=0.) {next=node.children[1]}
            else if ds.iter().all(|d|*d<=0.) {next=node.children[0]}
            else {return self.split(next,out,tri)}
        }
        if next==Self::KEEP {push_face53d(out,tri)} else {self.removed+=1;Ok(())}
    }
    fn split(&mut self,start:i32,out:&mut Faces56,tri:Triangle)->Result500<()> {
        type V=[f32;5];
        let to_v=|i:usize|{let [x,y,z]=tri.xyz[i];let [u,v]=tri.uv[i];[x,y,z,u,v]};
        let xyz=|v:V|[v[0],v[1],v[2]];
        let mut work=vec![(start,vec![to_v(0),to_v(1),to_v(2)])];
        let mut visible=Vec::new();
        let mut hidden=false;
        while let Some((mut i,poly))=work.pop(){
            loop{
                if i==Self::KEEP {visible.push(poly);break}
                if i==Self::HIDE {hidden=true;break}
                let n=&self.nodes[i as usize];
                let d=|v:V|Self::dist(n.plane,xyz(v));
                if poly.iter().all(|&v|d(v)>=0.) {i=n.children[1];continue}
                if poly.iter().all(|&v|d(v)<=0.) {i=n.children[0];continue}
                let mut pair=[Vec::with_capacity(poly.len()+1),Vec::with_capacity(poly.len()+1)];
                let mut a=*poly.last().unwrap();
                let mut da=d(a);
                for b in poly{
                    let db=d(b);
                    if (da<0. && db>0.)||(da>0. && db<0.){
                        let t=da/(da-db);
                        let v=std::array::from_fn(|k|a[k]+(b[k]-a[k])*t);
                        pair[0].push(v);pair[1].push(v);
                    }
                    if db<=0.{pair[0].push(b)}
                    if db>=0.{pair[1].push(b)}
                    a=b;da=db;
                }
                for (j,p) in pair.into_iter().enumerate(){if p.len()>=3 {work.push((n.children[j],p));}}
                break
            }
        }
        if !hidden{return push_face53d(out,tri)}
        if visible.is_empty(){self.removed+=1;return Ok(())}
        self.cut+=1;
        for poly in visible{
            for j in 2..poly.len(){
                let v=[poly[0],poly[j-1],poly[j]];
                let [a,b,c]=v.map(xyz);
                // Terrain projects onto XY. Only exact degeneracies are omitted.
                if (b[0]-a[0])*(c[1]-a[1])==(b[1]-a[1])*(c[0]-a[0]){continue}
                push_face53d(out,Triangle{xyz:[a,b,c],uv:v.map(|p|[p[3],p[4]]),material:tri.material})?;
            }
        }
        Ok(())
    }
}

