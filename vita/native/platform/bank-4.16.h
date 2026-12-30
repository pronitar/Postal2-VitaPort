// Greenbelt1 and PL-Greenbelt1 share the same 192-unit terrain cells.
// Remove only the part inside the sealed sewer below the bank sidewalk.
// The caller selects the PVS6 layout and the corresponding terrain material.
static void bankclip411(Record *r,unsigned count,unsigned *used){
    if(r->v[0].x < -3788 || r->v[0].x > -3402 ||
       r->v[0].y < -2326 || r->v[0].y > -2324)return;
    const float tunnel[6]={-3648,-3392,-3072,-2048,-2036,-1764};
    TV42 exterior[128];
    unsigned n=clip_room45(r,exterior,tunnel);
    if(n==UINT32_MAX || *used+n>64)return;
    memcpy(verts+3*(count+*used),exterior,3*n*sizeof(*verts));
    *used+=n;
    r->v[1]=r->v[2]=r->v[0];
}

// The original bank stairwell and adjoining upstairs offices have a shared
// ceiling at Z=-992. PL has different terrain elevations and a rebuilt office.
static void bankstairs411(Record *r,unsigned count,unsigned *used){
    if(r->v[0].x < -1484 || r->v[0].x > -138 ||
       r->v[0].y < -4054 || r->v[0].y > -4052)return;
    const float upstairs[6]={-1464,-48,-3948,-3484,-1248,-992};
    TV42 exterior[128];
    unsigned n=clip_room45(r,exterior,upstairs);
    if(n==UINT32_MAX || *used+n>128)return;
    memcpy(verts+3*(count+64+*used),exterior,3*n*sizeof(*verts));
    *used+=n;
    r->v[1]=r->v[2]=r->v[0];
}

// Additional intersections with two pairs of washrooms and two corridors.
// Each slot owns 64 triangles. PL reuses material 31 at two separate locations.
enum { BANK_EXTRA411=5*64 };
typedef struct {unsigned base,pl;float box[6];} BankRoom411;
static const BankRoom411 bankrooms411[5]={
    {54,0,{-764,-252,7424,8224,-1128,-872}},
    {66,19,{328,840,1676,2484,-1480,-1224}},
    {118,11,{328,840,1676,2484,-1480,-1224}},
    {101,31,{5464,5591,-996,-484,-696,-168}},
    {116,31,{9152,9664,-1960,-1884,-752,-496}}
};
static void bankextra411(Record *r,unsigned count,unsigned bank,unsigned used[5]){
    for(unsigned i=0;i<5;i++){
        const BankRoom411 *room=bankrooms411+i;
        unsigned mat=bank==141?room->base:room->pl;
        if(!mat || mat!=r->mat)continue;
        const float *b=room->box;
        float x=r->v[0].x,y=r->v[0].y;
        if(x<b[0]-193 || x>b[1]+193 || y<b[2]-193 || y>b[3]+193)continue;
        TV42 exterior[128];
        unsigned n=clip_room45(r,exterior,b);
        if(n==UINT32_MAX || used[i]+n>64)return;
        unsigned first=count+(bank==141?192:64)+64*i+used[i];
        memcpy(verts+3*first,exterior,3*n*sizeof(*verts));
        used[i]+=n;
        r->v[1]=r->v[2]=r->v[0];
        return;
    }
}
static int bankgroups411(unsigned count,unsigned bank,const unsigned used[5]){
    for(unsigned i=0;i<5;i++){
        if(!used[i])continue;
        if(ng==MAX_BATCHES)return 0;
        unsigned first=count+(bank==141?192:64)+64*i;
        const TV42 *v=verts+3*first;
        Vec3 lo={v->x,v->y,v->z},hi=lo;
        for(unsigned j=1;j<3*used[i];j++){
            lo.x=fminf(lo.x,v[j].x);hi.x=fmaxf(hi.x,v[j].x);
            lo.y=fminf(lo.y,v[j].y);hi.y=fmaxf(hi.y,v[j].y);
            lo.z=fminf(lo.z,v[j].z);hi.z=fmaxf(hi.z,v[j].z);
        }
        Vec3 mid={(lo.x+hi.x)*.5f,(lo.y+hi.y)*.5f,(lo.z+hi.z)*.5f};
        Vec3 half={hi.x-mid.x+.01f,hi.y-mid.y+.01f,hi.z-mid.z+.01f};
        unsigned mat=bank==141?bankrooms411[i].base:bankrooms411[i].pl;
        zone45[ng]=0;
        groups[ng++]=(Batch){first,used[i],mat,mid,half};
    }
    return 1;
}
