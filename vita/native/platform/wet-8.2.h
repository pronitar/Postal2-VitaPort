/* Native wet particle pass. The VM owns all emitter lifetimes. */
typedef struct {
    Vec3 p,n;
    float r,alpha;
    uint32_t key,slot,row;
} Mark62;
_Static_assert(sizeof(Mark62)==44,"wet sprite ABI");
static Mark62 marks62[512];
void scene_wet62(const Mark62 *src,unsigned count){
    wet_count62=count<=512?count:0;
    if(wet_count62)memcpy(marks62,src,wet_count62*sizeof(*src));
}
static int visible62(const Mark62 *m,Vec3 eye,Vec3 front){
    Vec3 d=subtract(m->p,eye);
    return dot(d,d)<1800.f*1800.f && dot(d,front)>-(1.5f*m->r+12.f);
}
static void stamp62(vita2d_texture_vertex *v,unsigned *n,Mark62 m){
    /* Choose a stable tangent on walls and undersides as well as floors. */
    Vec3 z=m.n;
    float s=z.z<0.f?-1.f:1.f,k=-1.f/(s+z.z),q=z.x*z.y*k;
    Vec3 x={1.f+s*z.x*z.x*k,s*q,-s*z.x},y={q,s+z.y*z.y*k,-z.y};
    Vec3 p=add414(m.p,z,.4f);
    float t=m.row?32.f/63.f:0.f;
    float top=m.slot<2?0.f:t,bot=m.slot<2?1.f:t+31.f/63.f;
    strip414(v,n,add414(p,y,-m.r),add414(p,y,m.r),x,m.r,m.r,m.slot,top,bot);
}
static void draw_wet62(Vec3 eye,Vec3 front){
    if(!wet_count62||!sheet414)return;
    const unsigned reserve=196608u+32768u;
    unsigned space=vita2d_pool_free_space();
    if(space<=reserve+16)return;
    unsigned budget=2,used=0,limit=(space-reserve-16)/sizeof(vita2d_texture_vertex);
    if(limit>3072)limit=3072;
    locked421=0;
    // At most two new projections per frame. A particle's size is immutable.
    // Reuse its clipped floor until its lifetime ends, even as the pool grows.
    unsigned counts[16]={0},starts[16],cursor[16];
    static unsigned char group[512];
    memset(group,0,sizeof(group));
    for(unsigned i=0;i<wet_count62;i++){
        Mark62 m=marks62[i];
        if(!visible62(&m,eye,front))continue;
        if(m.slot>=3){
            unsigned a=(unsigned)(clamp(m.alpha,0,1)*15.f+.5f);
            if(a){counts[a]+=6;group[i]=(unsigned char)a;}
            continue;
        }
        FxEmitter30 e={.pos=m.p,.hit=m.n,.h=m.r,.flags=m.slot?32u:16u,.id=m.key};
        Floor421 *floor=floor421(e,&budget);
        unsigned n=floor&&floor->n?floor->n:6;
        if(used+n>limit)continue;
        vita2d_texture_vertex *v=vita2d_pool_memalign(n*sizeof(*v),16);
        if(!v)return;
        if(floor&&floor->n){
            memcpy(v,floor->v,n*sizeof(*v));
            if(m.slot==1)for(unsigned j=0;j<n;j++)v[j].u+=.5f;
        }else{
            n=0;stamp62(v,&n,m);
        }
        if(!m.slot)for(unsigned j=0;j<n;j++)
            v[j].v=(.5f+64.f*m.row+(v[j].v*256.f-.5f)*(63.f/127.f))/256.f;
        unsigned a=(unsigned)(clamp(m.alpha,0,1)*255.f+.5f);
        if(a)vita2d_draw_array_textured(sheet414,SCE_GXM_PRIMITIVE_TRIANGLES,v,n,0xffffffu|(a<<24));
        used+=n;
    }
    // A group of fully wet footprints costs one draw call, not one per drop.
    unsigned total=0;
    for(int i=15;i>0;i--){
        starts[i]=cursor[i]=total;
        unsigned left=(limit-used-total)/6*6;
        if(counts[i]>left)counts[i]=left;
        total+=counts[i];
    }
    if(!total||vita2d_pool_free_space()<reserve+16+total*sizeof(vita2d_texture_vertex))return;
    vita2d_texture_vertex *v=vita2d_pool_memalign(total*sizeof(*v),16);
    if(!v)return;
    for(unsigned i=0;i<wet_count62;i++){
        unsigned a=group[i];
        if(a&&cursor[a]<starts[a]+counts[a])stamp62(v,&cursor[a],marks62[i]);
    }
    for(unsigned i=1;i<=15;i++)if(counts[i])
        vita2d_draw_array_textured(sheet414,SCE_GXM_PRIMITIVE_TRIANGLES,v+starts[i],counts[i],0xffffffu|((i*17u)<<24));
}



