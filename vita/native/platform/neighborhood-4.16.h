// PVS6, 5100. Door cells lie north of the outside face Y=-6464, and
// the four cells under the steps are west of X=-3120. Keep adjacent cells.
static inline void neighborhood411(Record *r,unsigned id,unsigned count,unsigned world,unsigned nt){
    if(count==310796 && world==76612 && nt==544){
        if(id!=76592 || r->mat!=494)return;
    }else if(count==540726 && world==66762 && nt==422){
        if(r->mat!=41)return;
        if(!((id>=21073 && id<=21075) || id==21267 ||
             id==21080 || id==21081 || id==21083 || id==21084))return;
    }else return;
    // Keep material ranges and offsets, without reserving any new vertices.
    r->v[1]=r->v[2]=r->v[0];
}
