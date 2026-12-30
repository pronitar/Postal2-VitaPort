#include "fire-light-4.19.h"
/* Only an immutable copy crosses the frame boundary. Units match the VM. */
typedef struct { Vec3 pos,hit; float h,yaw; uint32_t flags,id; } FxEmitter30;
typedef struct {uint32_t count;Vec3 p[10];} Arc414;
typedef struct {float x,y,scale;uint32_t rgba;} Swirl416;
typedef struct {float zoom,roll,aspect,fade,fog[3];uint32_t hide,injury;float nip;uint32_t hot,count;float ceiling;FxEmitter30 emit[32];float titles[4][4];uint32_t tints[4],intro_logo,scope414,scope_alpha414;Arc414 arcs[4];Swirl416 swirl416[3];Fog75 distance75;} FxFrame30;
_Static_assert(sizeof(FxFrame30)==1980,"effect layout");
static FxFrame30 fx30={.zoom=1.f};
typedef struct {uint32_t id; uint64_t start,seen;} Burst419;
static Burst419 bursts41[64];
enum { FX_HEAD85=1u<<27, FX_BLAST85=1u<<28 };
typedef struct {unsigned id,next,used;float time[15],last;Vec3 pos[15];} Head85;
static Head85 head85[16];
enum { FX_FIRE_LINE419=1u<<20, FX_SHOCK_SPARK419=1u<<21, FX_SMOKE61=1u<<26 };

static Burst419 *burst419(uint32_t id){
    Burst419 *oldest=bursts41;
    for(unsigned i=0;i<64;i++){
        Burst419 *entry=&bursts41[i];
        if(entry->seen && entry->id==id)return entry;
        if(entry->seen<oldest->seen)oldest=entry;
    }
    return oldest;
}

static unsigned wet_count62,foam_count62;
static void reset_floor421(void);
void scene_effects30(const FxFrame30 *state){
    if(!state){
        fx30=(FxFrame30){.zoom=1.f};
        wet_count62=foam_count62=0;
        memset(bursts41,0,sizeof bursts41);
        memset(head85,0,sizeof head85);
        reset_floor421();
        return;
    }
    fx30=*state;
    const uint64_t now=sceKernelGetProcessTimeWide()+1;
    for(unsigned i=0;i<fx30.count && i<32;i++){
        const FxEmitter30 *e=&fx30.emit[i];
        if(!(e->flags&12288))continue;
        Burst419 *entry=burst419(e->id);
        if(!entry->seen || entry->id!=e->id)*entry=(Burst419){e->id,now,now};
        entry->seen=now;
    }
}
static float phase30(void){return (sceKernelGetProcessTimeWide()%60000000ULL)*.000001f;}
static void quad30(vita2d_color_vertex *dst,unsigned *n,Vec3 p,Vec3 end,Vec3 right,float width,uint32_t a,uint32_t b){
    float x=right.x*width,y=right.y*width,z=right.z*width;
    vita2d_color_vertex u={p.x-x,p.y-y,p.z-z,a},v={p.x+x,p.y+y,p.z+z,a};
    vita2d_color_vertex w={end.x-x,end.y-y,end.z-z,b},t={end.x+x,end.y+y,end.z+z,b};
    unsigned i=*n;dst[i]=u;dst[i+1]=v;dst[i+2]=w;dst[i+3]=w;dst[i+4]=v;dst[i+5]=t;*n=i+6;
}
// Vertex alpha falls off in both axes. One emission batch per frame, no heap.
static void plume31(vita2d_color_vertex *dst,unsigned *n,Vec3 p,Vec3 right,float w,float h,float drift,uint32_t color){
    vita2d_color_vertex peak={p.x,p.y,p.z,color};
    vita2d_color_vertex edge[4]={
        {p.x-right.x*w,p.y-right.y*w,p.z-right.z*w,0x000021fa},
        {p.x+right.x*drift,p.y+right.y*drift,p.z+h+right.z*drift,0x000013d4},
        {p.x+right.x*w,p.y+right.y*w,p.z+right.z*w,0x000021fa},
        {p.x,p.y,p.z-h*.56f,0x00178fff}
    };
    for(unsigned j=0;j<4;j++){
        dst[(*n)++]=peak;dst[(*n)++]=edge[j];dst[(*n)++]=edge[(j+1)&3];
    }
}
static float age41(uint32_t key){
    const Burst419 *entry=burst419(key);
    if(!entry->seen || entry->id!=key)return 0.f;
    uint64_t now=sceKernelGetProcessTimeWide()+1;
    return now>entry->start?(now-entry->start)*.000001f:0.f;
}
/* Keep the same world-space fuel rim when the camera crosses an LOD boundary. */
static unsigned pool_steps45(unsigned flags,unsigned level){return (flags&112)?16u:(16u>>level);}
/* Preserve the 12-sided wet patch and the 16/8/4-sided LOD rings.
   Keep both endpoints: sinf(2*pi) is not exactly sinf(0). */
static float ring49[2][17][3];
static int ring_ready49;
static void warm_effects49(void){
    if(ring_ready49)return;
    for(unsigned k=0;k<2;k++){
        unsigned steps=k?12:16;
        for(unsigned j=0;j<=steps;j++){
            float t=6.2831853f*j/steps;
            ring49[k][j][0]=cosf(t);ring49[k][j][1]=sinf(t);ring49[k][j][2]=cosf(t*5.f);
        }
    }
    ring_ready49=1;
}
static void pool41(vita2d_color_vertex *dst,unsigned *n,FxEmitter30 e,unsigned steps){
    warm_effects49();
    unsigned shadow=e.flags&16384;
    uint32_t color=shadow?0x65000000:0xec0d0879;
    Vec3 p=e.pos;p.z+=shadow?.35f:.85f;
    // Rotate a horizontal disc to the tangent plane without changing its radius.
    Vec3 normal=e.hit;
    float len2=dot(normal,normal);
    if(!(normal.z>=.55f && len2>.999f && len2<1.001f))normal=(Vec3){0,0,1};
    const float inv=1.f/(1.f+normal.z);
    vita2d_color_vertex center={p.x,p.y,p.z,color},a={0};
    for(unsigned j=0;j<=steps;j++){
        // Constant boundary samples in world space. Irregularity belongs to
        // the material, never to the distance or the amount added this tick.
        float noise=unit210(e.id+j%steps);
        float r=e.h*(shadow?1.15f:.89f+.20f*noise);
        const float *ring=steps==12?ring49[1][j]:ring49[0][j*16/steps];
        float x=ring[0]*r,y=ring[1]*r*(shadow?.73f:.94f);
        uint32_t rim=(color&0xffffff)|0x68000000;
        float dz=-(x*normal.x+y*normal.y);
        vita2d_color_vertex b={p.x+x+normal.x*dz*inv,p.y+y+normal.y*dz*inv,p.z+dz,
            shadow?0:rim};
        if(j){dst[(*n)++]=center;dst[(*n)++]=a;dst[(*n)++]=b;}
        a=b;
    }
}
// Retain the five nearby contact meshes. The VM still tests the surface on
// each step, so doors and moving floors invalidate the projection immediately.
typedef struct {
    FxEmitter30 source;
    unsigned steps;
    vita2d_color_vertex verts[48];
} Contact48;
static Contact48 contacts48[5];
static unsigned next_contact48;
static void contact48(vita2d_color_vertex *dst,unsigned *n,FxEmitter30 e,unsigned steps){
    for(unsigned i=0;i<5;i++){
        Contact48 *c=contacts48+i;
        if(c->steps==steps && !memcmp(&c->source,&e,sizeof e)){
            memcpy(dst+*n,c->verts,3*steps*sizeof(*dst));*n+=3*steps;
            return;
        }
    }
    Contact48 *c=contacts48+next_contact48;
    next_contact48=(next_contact48+1)%5;
    c->steps=steps;c->source=e;
    unsigned start=*n;
    pool41(dst,n,e,steps);
    memcpy(c->verts,dst+start,3*steps*sizeof(*dst));
}
static Vec3 arc41(Vec3 a,Vec3 b,float t,float lift){
    return (Vec3){a.x+(b.x-a.x)*t,a.y+(b.y-a.y)*t,a.z+(b.z-a.z)*t+4*lift*t*(1-t)};
}
static void blast41(vita2d_color_vertex *dst,unsigned *n,FxEmitter30 e,Vec3 right,float age,unsigned pieces){
    int blood=e.flags&8192;
    float u=age/(blood?.64f:.92f);
    if(u>=1.f)return;
    for(unsigned j=0;j<pieces;j++){
        unsigned s=e.id+j*41;
        float r=e.h*(.16f+.96f*u),w=e.h*(blood?.17f:.55f)*(.32f+unit210(s))*(1.f-.65f*u);
        Vec3 b={e.pos.x+r*(unit210(s+1)-.5f)*2,e.pos.y+r*(unit210(s+2)-.5f)*2,
                e.pos.z+r*(unit210(s+3)+(blood?.48f-1.6f*u:.42f))};
        uint32_t rgb=blood?0x000306b9:u<.19f?0x00baffff:u<.52f?0x000967ff:0x00413e41;
        plume31(dst,n,b,right,w,1.42f*w,0,((unsigned)(245.f*(1-u))<<24)|rgb);
    }
}
/* One personal RGBA atlas, shared across maps. The pool allocator is reset
   each frame. Missing/corrupt caches keep the geometry-only renderer usable. */
static vita2d_texture *sheet414;

// The PC emitter layers many translucent sprites. Vita uses one ribbon
// and eight droplets, so correct the opacity once, in the two source tiles.
static void jet_contrast415(unsigned char *rgba){
    for(unsigned tile=0;tile<2;tile++){
        unsigned start=tile?(192*256+64):(128*256+192);
        for(unsigned y=0;y<64;y++)for(unsigned x=0;x<64;x++){
            unsigned char *p=rgba+4*(start+256*y+x);
            unsigned a=p[3];
            if(!a)continue;
            unsigned inv=255-a, twice=(inv*inv+127)/255;
            p[3]=255-(twice*twice+127)/255;
            // Compensate for dark RGB on the straight-alpha GXM path.
            unsigned value=(p[0]+p[1]+1)/2;
            p[0]=183+(value*72+127)/255;
            p[1]=153+(value*96+127)/255;
            p[2]=30+(p[2]*110+127)/255;
        }
    }
}
/* scene_boot initializes Vita2D before the VM installs its texture assets
   on the game thread. No GPU access from the package or audio workers.
   Once published, these textures are immutable through level transitions. */
static int clean421;
static vita2d_texture *upload421(const uint8_t *rgba,unsigned w,unsigned h){
    vita2d_texture *t=vita2d_create_empty_texture(w,h);
    if(!t)return NULL;
    void *dst=vita2d_texture_get_datap(t);
    if(!dst){vita2d_free_texture(t);return NULL;}
    memcpy(dst,rgba,4u*w*h);
    vita2d_texture_set_filters(t,SCE_GXM_TEXTURE_FILTER_LINEAR,SCE_GXM_TEXTURE_FILTER_LINEAR);
    return t;
}
int scene_fluids_texture421(const uint8_t *rgba,uint32_t w,uint32_t h){
    if(!rgba||w!=256||h!=256)return 0;
    if(sheet414)return clean421;
    sheet414=upload421(rgba,w,h);
    if(!sheet414)return 0;
    clean421=1;return 1;
}
static int load_fluids_cache422(void){
    if(sheet414)return 1;
    for(unsigned legacy=0;legacy<=1;legacy++){
        FILE *f=fopen(legacy?"ux0:data/postal2-vita/fluids414.bin":"ux0:data/postal2-vita/fluids421.bin","rb");
        if(!f)continue;
        char tag[8];
        if(fread(tag,1,8,f)==8&&!memcmp(tag,legacy?"P2FLU414":"P2FLU421",8)){
            vita2d_texture *t=vita2d_create_empty_texture(256,256);
            if(t){
                void *dst=vita2d_texture_get_datap(t);
                if(!dst||fread(dst,4,65536,f)!=65536||fgetc(f)!=EOF||ferror(f))vita2d_free_texture(t);
                else{
                    if(legacy)jet_contrast415(dst);
                    vita2d_texture_set_filters(t,SCE_GXM_TEXTURE_FILTER_LINEAR,SCE_GXM_TEXTURE_FILTER_LINEAR);
                    sheet414=t;clean421=!legacy;
                }
            }
        }
        fclose(f);
        if(sheet414)return 1;
    }
    return 0;
}
static Vec3 add414(Vec3 a,Vec3 v,float r){return (Vec3){a.x+r*v.x,a.y+r*v.y,a.z+r*v.z};}
// Approximate the 5100 softwhitedot sprite by a centre-to-edge gradient.
// Keep up to 15 actual positions from the last half-second of game time.
static void trail85(vita2d_color_vertex *dst,unsigned *n,FxEmitter30 e,Vec3 eye,Vec3 front,Vec3 right,Vec3 up,unsigned level){
    Head85 *a=head85;
    for(unsigned i=0;i<16;i++){
        if(head85[i].id==e.id){a=&head85[i];break;}
        if(!head85[i].used || head85[i].last<a->last)a=&head85[i];
    }
    if(a->id!=e.id || e.yaw<a->last || e.yaw-a->last>.5f)*a=(Head85){.id=e.id};
    if(e.flags==FX_BLAST85){
        if(!a->used){a->time[0]=e.yaw;a->used=1;}
        a->last=e.yaw;
        float t=(e.yaw-a->time[0])/.65f;
        if(t>=1.f)return;
        for(unsigned j=0;j<12;j++){
            float r=28.f+102.f*t,angle=j*.52359878f;
            Vec3 v={cosf(angle),sinf(angle),0};
            Vec3 p=add414(e.pos,v,r);
            p.z+=8.f+65.f*t;
            if(dot(subtract(p,eye),front)<30.f)continue;
            plume31(dst,n,p,right,12.f,25.f,0.f,((unsigned)(154.f*(1.f-t))<<24)|0x0064c800);
        }
        return;
    }
    if(!a->used || e.yaw-a->last>=.032f){
        a->time[a->next]=a->last=e.yaw;
        a->pos[a->next]=e.pos;a->next=(a->next+1)%15;
        if(a->used<15)a->used++;
    }
    for(unsigned j=0;j<a->used;j+=1u<<level){
        Vec3 p=a->pos[j];
        float age=2.f*(e.yaw-a->time[j]),z=dot(subtract(p,eye),front);
        if(age>=1.f || !(z>38.f))continue;
        float f=1.f-age,r=(8.f+2.f*unit210(e.id+j))*clamp((z-38.f)/40.f,0.f,1.f);
        unsigned rgb=255u|((unsigned)(220.f*f)<<8);
        vita2d_color_vertex peak={p.x,p.y,p.z,rgb|((unsigned)(220.f*f)<<24)};
        Vec3 edge[4]={add414(p,right,r),add414(p,up,r),add414(p,right,-r),add414(p,up,-r)};
        for(unsigned k=0;k<4;k++){
            Vec3 u=edge[k],v=edge[(k+1)%4];
            dst[(*n)++]=peak;
            dst[(*n)++]=(vita2d_color_vertex){u.x,u.y,u.z,rgb};
            dst[(*n)++]=(vita2d_color_vertex){v.x,v.y,v.z,rgb};
        }
    }
}
static void strip414(vita2d_texture_vertex *v,unsigned *n,Vec3 a,Vec3 b,Vec3 side,float w,float h,unsigned slot,float t,float u){
    float size=slot<2?127.f:63.f;
    float x=slot<2?128.f*slot:64.f*((slot-2)%4),y=slot<2?0.f:128.f+64.f*((slot-2)/4);
    float l=(x+.5f)/256.f,r=(x+.5f+size)/256.f,top=(y+.5f+t*size)/256.f,bot=(y+.5f+u*size)/256.f;
    Vec3 p=add414(a,side,-w),q=add414(a,side,w),s=add414(b,side,-h),z=add414(b,side,h);
    vita2d_texture_vertex pair[4]={{p.x,p.y,p.z,l,top},{q.x,q.y,q.z,r,top},{s.x,s.y,s.z,l,bot},{z.x,z.y,z.z,r,bot}};
    unsigned i=*n;v[i]=pair[0];v[i+1]=pair[1];v[i+2]=v[i+3]=pair[2];v[i+4]=pair[1];v[i+5]=pair[3];*n=i+6;
}
typedef struct {
    char owner[48],texture[96];
    uint32_t slot,style,direction,max_particles,cols,rows,flags,key_count;
    float rate,initial_rate,fade_in,fade_out,life[2],size[6],velocity[6],location[6],
          offset[3],accel[3],spin[6],keys[8][2];
    uint32_t color_count;
    float color[8][5],beam[2],low[6],high[6];uint32_t points,system;
} Emitter421;
_Static_assert(sizeof(Emitter421)==612,"FX.u emitter ABI");
static Emitter421 gas421,fire421,line421,burst_fx421,urine421,puke421,trail421;
static Emitter421 jetdef421[3][3];
#include "emit-5.7.h"
static int valid421(const Emitter421 *p){
    if(p->color_count>8)return 0;
    for(unsigned i=0;i<p->color_count;i++){
        for(unsigned j=0;j<5;j++)if(!(p->color[i][j]>=0.f&&p->color[i][j]<=1.f))return 0;
        if(i&&p->color[i][0]<=p->color[i-1][0])return 0;
    }
    if(!memchr(p->owner,0,48)||!memchr(p->texture,0,96)||p->key_count>8||
       p->cols!=1||!p->max_particles||p->max_particles>4096)return 0;
    float values[52];
    memcpy(values,&p->rate,sizeof values);
    for(unsigned i=0;i<52;i++)if(!(fabsf(values[i])<=65536.f))return 0;
    for(unsigned i=1;i<p->key_count;i++)if(p->keys[i][0]<=p->keys[i-1][0])return 0;
    return p->life[0]>.001f&&p->life[1]>=p->life[0]&&p->life[1]<=60.f&&p->size[0]>0.f;
}
void scene_emitters421(const Emitter421 *ptr,uint32_t count){
    reset_floor421();
    fx_init57();
    memset(jetdef421,0,sizeof jetdef421);
    gas421=fire421=line421=burst_fx421=urine421=puke421=trail421=(Emitter421){0};
    if(!ptr||count>512)return;
    for(unsigned i=0;i<count;i++){
        const Emitter421 *p=ptr+i;
        if(!valid421(p))continue;
        fx_class57(p);
        if(p->slot<3){
            if(!strcasecmp(p->owner,"GasPourFeeder"))jetdef421[0][p->slot]=*p;
            if(!strcasecmp(p->owner,"UrinePourFeeder"))jetdef421[1][p->slot]=*p;
            if(!strcasecmp(p->owner,"PukePourFeeder"))jetdef421[2][p->slot]=*p;
        }
        if(p->rows==2&&!strcasecmp(p->owner,"GasPuddle")&&!strcasecmp(p->texture,"nathans.Skins.GasPuddle"))gas421=*p;
        if(p->rows==1&&!strcasecmp(p->owner,"UrinePuddle")&&!strcasecmp(p->texture,"nathans.Skins.UrinePuddle"))urine421=*p;
        if(p->rows==2&&!strcasecmp(p->owner,"PukePuddle")&&!strcasecmp(p->texture,"nathans.Skins.pukesplat"))puke421=*p;
        if(p->rows==2&&!strcasecmp(p->owner,"GasTrail")&&!strcasecmp(p->texture,"nathans.Skins.gassplat1"))trail421=*p;
        if(p->style!=6||p->rows!=4||strcasecmp(p->texture,"nathans.Skins.firegroup3"))continue;
        if(!strcasecmp(p->owner,"FirePuddleBurst")&&p->initial_rate>=1&&p->initial_rate<=1000){
            burst_fx421=*p;burst_fx421.rate=p->initial_rate;
        }
        if(p->rate<1||p->rate>1000)continue;
        if(!strcasecmp(p->owner,"FirePuddle"))fire421=*p;
        if(!strcasecmp(p->owner,"FireStreak"))line421=*p;
    }
}
static const Emitter421 *flame421(FxEmitter30 e){
    return e.flags&FX_FIRE_LINE419?&line421:e.flags==256?&burst_fx421:&fire421;
}
static float range421(const float *a,unsigned seed);
static void stain414(vita2d_texture_vertex *v,unsigned *n,FxEmitter30 e,unsigned pieces){
    if(e.flags&32768){
        Vec3 d=subtract(e.hit,e.pos);
        float len=sqrtf(dot(d,d));
        if(!(len>.01f))return;
        unsigned tile=e.flags&16?3:e.flags&32?4:2;
        float xy=hypotf(d.x,d.y);
        Vec3 side=xy>.1f?(Vec3){-d.y/xy,d.x/xy,0}:(Vec3){1,0,0};
        Vec3 a=e.pos,b=e.hit;
        if(fabsf(d.z)<.25f*len){
            float lift=e.flags&16?.85f:.6f;
            a.z+=lift;b.z+=lift;
        }
        float row=unit210(e.id)>.5f?32.f:0.f;
        if((e.flags&16)&&trail421.rows&&!(trail421.flags&4))row=0.f;
        strip414(v,n,a,b,side,e.h,e.h,tile,row/63.f,(row+31.f)/63.f);
        return;
    }
    Vec3 normal=e.hit,p=e.pos;
    if(!(normal.z>=.55f&&fabsf(dot(normal,normal)-1.f)<.002f))normal=(Vec3){0,0,1};
    float k=1.f/(1.f+normal.z);
    Vec3 x={1-normal.x*normal.x*k,-normal.x*normal.y*k,-normal.x};
    Vec3 y={x.y,1-normal.y*normal.y*k,-normal.y};
    p=add414(p,normal,e.flags&16?.85f:.69f);
    if(!(e.flags&64)){
        strip414(v,n,add414(p,y,-e.h),add414(p,y,e.h),x,e.h,e.h,e.flags&16?0:1,0,1);
        return;
    }
    // PukePuddle.AddQuantity emits splats of radius UseColRadius/3.
    for(unsigned i=0;i<pieces;i++){
        float theta=6.2831853f*unit210(e.id)+2.399963f*i,c=cosf(theta),s=sinf(theta);
        float r=puke421.rows?range421(puke421.size,e.id+17*i):e.h/3.f;
        float off=fmaxf(0,e.h-r)*sqrtf(i/8.f);
        Vec3 a=add414(add414(p,x,c*off),y,s*off);
        Vec3 f=add414(add414((Vec3){0},x,c),y,s),side=add414(add414((Vec3){0},x,-s),y,c);
        float row=(puke421.flags&4)&&unit210(e.id+i)>.5f?32.f:0.f;
        strip414(v,n,add414(a,f,-r),add414(a,f,r),side,r,r,2,row/63.f,(row+31.f)/63.f);
    }
}
static Vec3 sample414(FxEmitter30 e,float t){
    unsigned idx=(e.flags>>17)&7u;
    if(idx&&idx<=4){
        const Arc414 *arc=&fx30.arcs[idx-1];
        if(arc->count>=2&&arc->count<=10){
            float q=t*(arc->count-1);unsigned j=(unsigned)q;
            if(j>=arc->count-1)return e.hit;
            return add414(arc->p[j],subtract(arc->p[j+1],arc->p[j]),q-j);
        }
    }
    float sec=hypotf(e.hit.x-e.pos.x,e.hit.y-e.pos.y)/(e.flags&1024?600.f:300.f);
    float gravity=e.flags&1024?2000.f:e.flags&512?1500.f:1800.f;
    return arc41(e.pos,e.hit,t,fminf(120.f,.125f*gravity*sec*sec));
}
/* The liquid ribbon uses the published trajectory and only emits splashes on contact. */
static void liquid420(vita2d_color_vertex *dst,unsigned *n,FxEmitter30 e,Vec3 right,
                      uint64_t now,unsigned steps,int textured){
    int gas=e.flags&512,puke=e.flags&2048;
    uint32_t rim=gas?0x804d3229:puke?0x9e134384:0x786ba3da;
    uint32_t core=gas?0xe5d6e4f2:puke?0xe42f91cf:0xe75ee1ff;
    float w=gas?1.22f:puke?1.55f:.82f;
    const float clock=(now%500000u)/500000.f;
    Vec3 a=e.pos;
    for(unsigned i=1;i<=steps;i++){
        const float u=(float)i/steps;
        Vec3 b=sample414(e,u);
        float pulse=1.f+.17f*sinf(6.2831853f*(2.f*u-clock));
        float width=w*pulse*(1.f+(puke?1.68f:gas?.28f:-.18f)*u);
        if(puke){
            float blob=.5f+.5f*cosf(6.2831853f*(4.f*u-clock));
            Vec3 p=add414(b,right,(unit210(e.id+i)-.5f)*width*4.f);
            Vec3 q=p;q.z-=1.1f+1.6f*blob;
            Vec3 side=add414(p,right,.45f+.55f*blob);
            Vec3 other=add414(p,right,-.45f-.55f*blob);
            Vec3 top=p;top.z+=.77f;
            vita2d_color_vertex l={other.x,other.y,other.z,0x92135c9e},r={side.x,side.y,side.z,0xb41a6ca1};
            dst[(*n)++]=l;dst[(*n)++]=r;dst[(*n)++]=(vita2d_color_vertex){top.x,top.y,top.z,0x08135c9e};
            dst[(*n)++]=r;dst[(*n)++]=l;dst[(*n)++]=(vita2d_color_vertex){q.x,q.y,q.z,0x0914729e};
            width*=.38f+.85f*blob;
        }else if(!textured)quad30(dst,n,a,b,right,width*2.15f,rim,rim);
        quad30(dst,n,a,b,right,width*(textured?.62f:1.f),core,core);
        a=b;
    }
    if(e.flags&65536)return;
    float z=clamp(e.h-2.f,-1.f,1.f),xy=sqrtf(fmaxf(0.f,1.f-z*z));
    Vec3 normal={xy*cosf(e.yaw),xy*sinf(e.yaw),z};
    for(unsigned j=0;j<6;j++){
        unsigned seed=e.id+j*29u;
        float u=clock+unit210(seed);
        u-=floorf(u);
        Vec3 d={(unit210(seed+1)-.5f)*24.f,(unit210(seed+2)-.5f)*24.f,0.f};
        Vec3 p=add414(add414(a,d,u),normal,1.f+32.f*u*(1.f-u));
        Vec3 end=add414(add414(p,d,.07f),normal,1.8f);
        quad30(dst,n,p,end,right,w*.6f,core,core&0xffffff);
    }
}
static void jet414(vita2d_texture_vertex *v,unsigned *n,FxEmitter30 e,Vec3 right,
                   float tm,uint64_t now,unsigned steps){
    int gas=e.flags&512,puke=e.flags&2048;
    unsigned tile=gas&&!clean421?9:puke?6:5;
    const Emitter421 *p=jetdef421[gas?0:puke?2:1];
    float w=clean421&&p->rows?range421(p->size,e.id):gas?4.1f:puke?2.f:1.55f;
    Vec3 a=e.pos;
    float prev=w;
    for(unsigned i=1;i<=steps;i++){
        float t=(float)i/steps;
        Vec3 b=sample414(e,t);
        const float pulse=gas?6.2831853f*(2.f*t-(now%500000u)/500000.f):t*23.f-tm*21.f;
        float width=w*(1.f+.17f*sinf(pulse))*(1.f+(puke?1.8f:gas?.28f:-.18f)*t);
        if(puke)width*=.67f+.33f*cosf(6.2831853f*(4.f*t-(now%500000u)/500000.f));
        strip414(v,n,a,b,right,prev,width,tile,(float)(i-1)/steps,t);
        prev=width;a=b;
    }
    if(e.flags&65536)return;
    float z=clamp(e.h-2.f,-1.f,1.f),r=sqrtf(fmaxf(0.f,1.f-z*z));
    Vec3 normal={r*cosf(e.yaw),r*sinf(e.yaw),z};
    for(unsigned j=0;j<8;j++){
        const unsigned life=260000u+9000u*j;
        float age=(gas?(now%life)/(float)life:tm*(3.25f+unit210(e.id+j)))+unit210(e.id+37*j);
        float t=age-floorf(age),u=t+.065f;
        Vec3 dir={(unit210(e.id+21+j)-.5f)*32,(unit210(e.id+41+j)-.5f)*32,7.f};
        Vec3 p=add414(add414(a,dir,t),normal,1.f+22.f*t*(1-t));
        Vec3 q=add414(add414(a,dir,u),normal,1.f+22.f*u*(1-u));
        p.z-=10*t*t;q.z-=10*u*u;
        float size=gas?1.9f:puke?1.6f:1.4f;
        float row=unit210(e.id+j)>.5f?32.f:0.f;
        strip414(v,n,p,q,right,size,size,puke?2:gas?8:7,gas?0:row/63.f,gas?1:(row+31.f)/63.f);
    }
}
#include "floor-4.21.h"
static void reset_floor421(void){memset(floors421,0,sizeof floors421);cursor421=locked421=0;}
static vita2d_texture *sheet421;
static unsigned width421,height421;
// PTDS_Brighten with Vita2D ONE + ONE: premultiply only the GPU copy
// by the original mask. Do this before publication on both loading paths.
static void mask421(vita2d_texture *sheet,unsigned pixels){
    uint8_t *rgba=vita2d_texture_get_datap(sheet);
    for(unsigned i=0;i<pixels;i++,rgba+=4)
        for(unsigned j=0;j<3;j++)rgba[j]=(rgba[j]*rgba[3]+127u)/255u;
}
int scene_fire_texture421(const uint8_t *rgba,uint32_t w,uint32_t h){
    if(!rgba||w!=64||h!=256)return 0;
    if(sheet421)return width421==w&&height421==h;
    sheet421=upload421(rgba,w,h);
    if(!sheet421)return 0;
    mask421(sheet421,w*h);
    width421=w;height421=h;return 1;
}
static int load_fire_cache422(void){
    if(sheet421)return 1;
    FILE *f=fopen("ux0:data/postal2-vita/fire421.bin","rb");
    if(!f)return 0;
    uint32_t h[4];
    if(fread(h,4,4,f)==4&&!memcmp(h,"P2FIR421",8)){
        unsigned w=h[2],y=h[3];
        if(w==64&&y==256){
            vita2d_texture *tex=vita2d_create_empty_texture(w,y);
            if(tex){
                void *dst=vita2d_texture_get_datap(tex);
                if(!dst||fread(dst,4,w*y,f)!=w*y||fgetc(f)!=EOF||ferror(f))
                    vita2d_free_texture(tex);
                else{
                    vita2d_texture_set_filters(tex,SCE_GXM_TEXTURE_FILTER_LINEAR,SCE_GXM_TEXTURE_FILTER_LINEAR);
                    mask421(tex,w*y);
                    sheet421=tex;width421=w;height421=y;
                }
            }
        }
    }
    fclose(f);return sheet421!=NULL;
}
static float range421(const float *a,unsigned seed){
    return a[0]+(a[1]-a[0])*unit210(seed);
}
static float size421(const Emitter421 *p,float u){
    if(!(p->flags&32)||!p->key_count)return 1.f;
    float t=0.f,s=1.f;
    for(unsigned i=0;i<p->key_count;i++){
        float x=p->keys[i][0],y=p->keys[i][1];
        if(x>u)return s+(y-s)*(u-t)/(x-t);
        t=x;s=y;
    }
    return s;
}
static float fade421(const Emitter421 *p,float age,float life){
    float a=1.f;
    if((p->flags&1)&&age<p->fade_in)a=age/p->fade_in;
    if((p->flags&2)&&age>p->fade_out)a*=(life-age)/(life-p->fade_out);
    return clamp(a,0,1);
}
/* GXM tint is per draw. Bin the crossfade weights once for all visible
   emitters, keeping the draw count independent of the number of particles. */
typedef struct { Vec3 pos; float c,s; unsigned row,alpha; } Card421;
static Card421 cards421[922]; // 108 KiB / (6 vertices * 20 bytes)
static unsigned nc421;
static void card421(Vec3 q,float c,float s,unsigned row,float opacity){
    unsigned alpha=(unsigned)(clamp(opacity,0,1)*8.f+.5f);
    if(alpha&&nc421<922)cards421[nc421++]=(Card421){q,c,s,row,alpha};
}
/* FluidPuddle.PrepExpansion passes MIN_KEEP_RADIUS=50.
   FirePuddle.ClientPrepExpansion applies the full fire-detail rate.
   Subsample birth indices for the Vita budget, never shorten a lifetime. */
static unsigned max421(const Emitter421 *p,FxEmitter30 e){
    return p==&fire421?(unsigned)(40.f+fmaxf(0.f,e.h-100.f)):p->max_particles;
}
static float rate421(const Emitter421 *p,FxEmitter30 e){
    return p==&fire421?1.3f*max421(p,e):p->rate;
}
static unsigned particles421(const Emitter421 *p,FxEmitter30 e,unsigned lod,unsigned *stride){
    unsigned count=(unsigned)ceilf(p->life[1]*rate421(p,e)),max=max421(p,e);
    if(count>max)count=max;
    *stride=((count+47)/48)<<lod;
    return count?(count+*stride-1)/ *stride:0;
}
static void spawn421(FxEmitter30 e,const Emitter421 *p,unsigned lod,Vec3 eye,Vec3 front,uint64_t now){
    unsigned step,count=particles421(p,e,lod,&step);
    if(!count)return;
    float rate=rate421(p,e);
    double clock=(double)now*.000001*rate+unit210(e.id);
    uint64_t current=(uint64_t)clock;
    float frac=(float)(clock-(double)current);
    Vec3 normal=e.hit;
    if(!(normal.z>=.55f&&fabsf(dot(normal,normal)-1.f)<.002f))normal=(Vec3){0,0,1};
    for(unsigned i=0;i<count;i++){
        unsigned back=i*step+((unsigned)current%step);
        unsigned seed=e.id*137u+((unsigned)current-back)*47u;
        float age=(frac+back)/rate,life=range421(p->life,seed);
        if(age>=life)continue;
        float t=age/life;
        Vec3 q=e.pos;
        if(e.flags&FX_FIRE_LINE419)q=add414(q,subtract(e.hit,e.pos),unit210(seed+1));
        else if(p!=&torso57&&p!=&smoke57){
            float angle=6.2831853f*unit210(seed+1),r=e.h*sqrtf(unit210(seed+2));
            float x=r*cosf(angle),y=r*sinf(angle),dz=-x*normal.x-y*normal.y;
            q=add414(q,(Vec3){x,y,dz},1.f);
            q.x+=normal.x*dz/(1.f+normal.z);q.y+=normal.y*dz/(1.f+normal.z);
        }
        float delta[3];
        for(unsigned j=0;j<3;j++)
            delta[j]=p->offset[j]+range421(p->location+2*j,seed+3+j)+
                age*(range421(p->velocity+2*j,seed+6+j)+.5f*p->accel[j]*age);
        q=add414(q,(Vec3){delta[0],delta[1],delta[2]},1.f);
        float depth=dot(subtract(q,eye),front);
        if(!(depth>9.f))continue;
        // Treat StartSizeRange as the sprite half-extent, as for the wet
        // footprint. Cross-checked against the small PL spill and AW frames.
        float size=range421(p->size,seed+9)*size421(p,t);
        float alpha=fade421(p,age,life)*clamp((depth-9.f)/fmaxf(size,1.f),0.f,1.f);
        float angle=(p->flags&16)?6.2831853f*age*range421(p->spin,seed+10):0.f;
        float c=size*cosf(angle),s=size*sinf(angle);
        float frame=t*(p->rows-1);
        unsigned row=(unsigned)frame;
        float blend=(p->flags&8)?frame-row:0;
        unsigned page=p==&smoke57?4:0;
        card421(q,c,s,page+row,alpha*(1.f-blend));
        if(blend>0&&row+1<p->rows)card421(q,c,s,page+row+1,alpha*blend);
    }
}
static void draw421(vita2d_texture_vertex *v,Vec3 right,Vec3 up){
    // PTDS_Brighten uses additive accumulation. vita2d blends ONE + ONE,
    // so lifetime and frame weights must modulate RGB, not just alpha.
    for(unsigned page=0;page<2;page++){
    vita2d_texture *sheet=page?smoke_sheet57:sheet421;
    if(!sheet)continue;
    unsigned width=page?64:width421,height=page?256:height421;
    vita2d_set_blend_mode_add(!page);
    for(unsigned a=1;a<=8;a++){
        unsigned n=0;
        for(unsigned i=0;i<nc421;i++){
            Card421 b=cards421[i];if(b.alpha!=a||b.row/4!=page)continue;b.row%=4;
            Vec3 x=add414(add414((Vec3){0},right,b.c),up,b.s);
            Vec3 y=add414(add414((Vec3){0},right,-b.s),up,b.c);
            Vec3 top=add414(b.pos,y,1),bottom=add414(b.pos,y,-1);
            Vec3 p=add414(top,x,-1),q=add414(top,x,1),r=add414(bottom,x,-1),z=add414(bottom,x,1);
            float l=.5f/width,h=1-l,t=b.row*.25f+.5f/height,u=(b.row+1)*.25f-.5f/height;
            v[n++]=(vita2d_texture_vertex){p.x,p.y,p.z,l,t};
            v[n++]=(vita2d_texture_vertex){q.x,q.y,q.z,h,t};
            v[n++]=(vita2d_texture_vertex){r.x,r.y,r.z,l,u};
            v[n]=v[n-1];v[n+1]=v[n-2];n+=2;
            v[n++]=(vita2d_texture_vertex){z.x,z.y,z.z,h,u};
        }
        unsigned weight=a*255u/8u;
        uint32_t color=page?(0xffffffu|(weight<<24)):(0xff000000u|weight*0x010101u);
        if(n)vita2d_draw_array_textured(sheet,SCE_GXM_PRIMITIVE_TRIANGLES,v,n,color);
        v+=n;
    }
    }
    vita2d_set_blend_mode_add(0);
}
static uint32_t tint421(const Emitter421 *p,float u){
    if(!p->color_count)return 0xffffffff;
    unsigned i=0;
    while(i+1<p->color_count&&p->color[i+1][0]<u)i++;
    const float *a=p->color[i],*b=i+1<p->color_count?p->color[i+1]:a;
    float w=a==b?0:clamp((u-a[0])/(b[0]-a[0]),0,1);
    float life=.5f*(p->life[0]+p->life[1]);
    float opacity=fade421(p,life*u,life);
    // ColorScale.A is unused (zero in visible Gas/Urine emitters).
    // Preserve the texture mask and use the particle's own fade curve.
    uint32_t tint=(uint32_t)(255.f*opacity+.5f)<<24;
    for(unsigned j=0;j<3;j++){
        float c=a[j+1]+w*(b[j+1]-a[j+1]);
        if(p->style==6)c*=opacity;
        tint|=(uint32_t)(clamp(c,0,1)*255.f+.5f)<<(8*j);
    }
    return tint;
}
static void drawjet421(vita2d_texture_vertex *v,unsigned steps,unsigned flags){
    const Emitter421 *p=jetdef421[flags&512?0:flags&2048?2:1];
    for(unsigned slot=0;slot<2;slot++){
        if(slot&&(flags&65536))break;
        unsigned length=slot?8:steps;
        if(p[slot].style==6)vita2d_set_blend_mode_add(1);
        for(unsigned i=0;i<4;i++){
            uint32_t tint=tint421(p+slot,(i+.5f)*.25f);
            unsigned n=6*(length/4);
            vita2d_draw_array_textured(sheet414,SCE_GXM_PRIMITIVE_TRIANGLES,v,n,tint);
            v+=n;
        }
        if(p[slot].style==6)vita2d_set_blend_mode_add(0);
    }
}
#include "wet-8.2.h"
#include "foam-8.2.h"
static void emit30(Vec3 eye,Vec3 front,Vec3 right,Vec3 up){
    if(wet_count62||foam_count62){
        // Keep depth tests against solid geometry. All transparent particles
        // sharing a plane must blend with each other without writing Z.
        sceGxmSetFrontDepthFunc(vita2d_get_context(),SCE_GXM_DEPTH_FUNC_LESS);
        sceGxmSetFrontDepthWriteEnable(vita2d_get_context(),SCE_GXM_DEPTH_WRITE_DISABLED);
        draw_wet62(eye,front);
        draw_foam62(eye,front,right,up);
        sceGxmSetFrontDepthWriteEnable(vita2d_get_context(),SCE_GXM_DEPTH_WRITE_ENABLED);
    }
    if(!fx30.count)return;
    world_effects57(eye,front,right,up);
    const unsigned reserve=196608u;
    unsigned space=vita2d_pool_free_space();
    if(space<=reserve+16)return;
    unsigned limit=space-reserve-16;
    if(limit>108*1024)limit=108*1024;
    unsigned index[32],lod[32],count=0,needed=0,texcount=0,fireverts=0,budget=1;
    Floor421 *projected[32]={0};
    locked421=0;
    for(unsigned i=0;i<fx30.count&&i<32;i++){
        FxEmitter30 e=fx30.emit[i];
        if(e.flags&FX_SHOCK_SPARK419)continue;
        Vec3 d=subtract(e.pos,eye);
        float sq=dot(d,d);
        if(!(e.flags&(32767|FX_FIRE_LINE419|FX_SHOCK_SPARK419|FX_SMOKE61|FX_HEAD85|FX_BLAST85))||!isfinite(sq)||!isfinite(e.h)||!isfinite(e.yaw)||e.h<=0||e.h>((e.flags&112)?512.f:100.f)||
           sq>1800.f*1800.f||dot(d,front)<-(2.1f*e.h+108.f))continue;
        unsigned level=sq<450.f*450.f?0:(sq<950.f*950.f?1:2);
        unsigned burning=e.flags&(256|FX_FIRE_LINE419);
        unsigned pool=e.flags==16||e.flags==32;
        Floor421 *floor=pool&&level<2&&sheet414?floor421(e,&budget):NULL;
        for(;level<3;level++){
            unsigned cost=(e.flags==FX_HEAD85?12*((15+(1u<<level)-1)>>level):e.flags==FX_BLAST85?144:0)+
                          ((e.flags&16512)?3*pool_steps45(e.flags,level):0)+
                          ((e.flags&3584)?12*(16>>level)+36:0)+((e.flags&12288)?12*(24>>level):0)+
                          ((e.flags&8)?30:0)+((e.flags&2)?6*(20>>level):0)+
                          0;
            unsigned tex=0,fv=0;
            if(burning){
                const Emitter421 *p=flame421(e);
                unsigned stride;
                if(p->rows&&sheet421)fv=12*particles421(p,e,level,&stride);
            }else if(e.flags&(1|FX_SMOKE61)){
                unsigned stride;
                if((e.flags&1)&&torso57.rows&&sheet421)fv=12*particles421(&torso57,e,level,&stride);
                if(smoke57.rows&&smoke_sheet57)fv+=12*particles421(&smoke57,e,level,&stride);
            }else if((e.flags&(112|3584))&&sheet414){
                if(e.flags&3584)tex+=6*((16>>level)+(e.flags&65536?0:8));
                if(e.flags&112){
                    unsigned count61=pool&&floor&&floor->n?floor->n:(e.flags&64)&&!(e.flags&32768)?54:6;
                    tex+=count61*((e.flags==16&&(gas421.flags&4))?2:1);
                }
            }
            unsigned bytes=(needed+cost)*sizeof(vita2d_color_vertex)+(texcount+tex+fireverts+fv)*sizeof(vita2d_texture_vertex);
            if(bytes<=limit){
                projected[count]=floor;index[count]=i;lod[count++]=level;
                needed+=cost;texcount+=tex;fireverts+=fv;
                break;
            }
            floor=NULL;
        }
    }
    unsigned bytes=needed*sizeof(vita2d_color_vertex)+(texcount+fireverts)*sizeof(vita2d_texture_vertex);
    if(!bytes)return;
    vita2d_color_vertex *dst=vita2d_pool_memalign(bytes,16);
    if(!dst)return;
    vita2d_texture_vertex *tv=texcount?(void *)(dst+needed):NULL;
    vita2d_texture_vertex *fv=(void *)(dst+needed);
    unsigned n=0,tn=0;
    struct { unsigned start,n; const Emitter421 *p; unsigned id; } layers[32];
    unsigned layer_count=0;
    nc421=0;
    const uint64_t now=sceKernelGetProcessTimeWide();
    float tm=(now%60000000ULL)*.000001f;
    for(unsigned i=0;i<count;i++){
        FxEmitter30 e=fx30.emit[index[i]];
        unsigned seed=e.id*137u,level=lod[i];
        float h=e.h;
        if(e.flags==FX_HEAD85 || e.flags==FX_BLAST85){
            trail85(dst,&n,e,eye,front,right,up,level);
            continue;
        }
        if(e.flags&(256|FX_FIRE_LINE419)){
            const Emitter421 *p=flame421(e);
            if(p->rows&&sheet421)spawn421(e,p,level,eye,front,now);
            continue;
        }
        if(e.flags&(1|FX_SMOKE61)){
            if((e.flags&1)&&torso57.rows&&sheet421)spawn421(e,&torso57,level,eye,front,now);
            if(smoke57.rows&&smoke_sheet57)spawn421(e,&smoke57,level,eye,front,now);
        }
        if(tv&&(e.flags&112)){
            unsigned start=tn;
            Floor421 *f=projected[i];
            if(f&&f->n){memcpy(tv+tn,f->v,f->n*sizeof(*tv));tn+=f->n;}
            else stain414(tv,&tn,e,9);
            if(e.flags==32&&f&&f->n)for(unsigned j=start;j<tn;j++)tv[j].u+=.5f;
            if(e.flags==16||e.flags==32){
                layers[layer_count].start=start;
                layers[layer_count].n=tn-start;
                layers[layer_count].p=e.flags==16?&gas421:&urine421;
                layers[layer_count++].id=e.id;
            }
            if(e.flags==16){
                /* Both retail spray frames cover the *same* clipped polygon.
                   Each particle chooses a frame on emission, never mid-life. */
                unsigned end61=tn;
                for(unsigned j=start;j<end61;j++){
                    tv[j].v=(.5f+(tv[j].v*256.f-.5f)*(63.f/127.f))/256.f;
                    if(gas421.flags&4){
                        tv[tn]=tv[j];tv[tn].v+=.25f;++tn;
                    }
                }
            }
        }
        if(e.flags==16384)contact48(dst,&n,e,pool_steps45(e.flags,level));
        else if(e.flags&16512)pool41(dst,&n,e,pool_steps45(e.flags,level));
        if(e.flags&12288)blast41(dst,&n,e,right,age41(e.id),24u>>level);
        if(e.flags&8){
            // Construct in camera coordinates so the flame remains visible at steep pitch.
            unsigned first=n;
            Vec3 p={0,0,0},tail={-3.f,0,-3.f},axis={1,0,0};
            // Use the projected VM velocity for the matchstick. The flame still rises.
            float vx=dot(e.hit,right),vz=dot(e.hit,up),speed2=vx*vx+vz*vz;
            Vec3 side=axis;
            if(speed2>4.f && speed2<1.e9f){
                float speed=sqrtf(speed2),length=clamp(speed/30.f,4.25f,14.f);
                side=(Vec3){-vz/speed,0,vx/speed};
                tail=(Vec3){-vx*length/speed,0,-vz*length/speed};
            }
            quad30(dst,&n,tail,p,side,.75f,0xff612f11,0xffa4d4ff);
            plume31(dst,&n,p,axis,6.f,11.f+1.4f*sinf(tm*37.f+seed),.8f,0xff137bff);
            plume31(dst,&n,p,axis,3.f,6.7f,-.2f,0xffbcffff);
            for(unsigned k=first;k<n;k++){
                float u=dst[k].x,v=dst[k].z;
                dst[k].x=e.pos.x+right.x*u+up.x*v;
                dst[k].y=e.pos.y+right.y*u+up.y*v;
                dst[k].z=e.pos.z+right.z*u+up.z*v;
            }
        }

        if(e.flags&2){
            float x=cosf(e.yaw),y=sinf(e.yaw);
            unsigned segments=12u>>level,drops=8u>>level;
            for(unsigned j=0;j<segments+drops;j++){
                unsigned s=seed+j*41u;
                int drop=j>=segments;
                float age=tm*2.f+unit210(s);
                float t=drop?age-floorf(age):(float)j/segments;
                float u=drop?t+.025f:t+1.f/segments;
                float spread=drop?(unit210(s+1)-.5f)*25.f:0.f;
                float dx=42.f*x-y*spread,dy=42.f*y+x*spread;
                Vec3 p={e.pos.x+9*x+dx*t,e.pos.y+9*y+dy*t,e.pos.z+h*(.74f+.22f*t-1.96f*t*t)};
                Vec3 b={e.pos.x+9*x+dx*u,e.pos.y+9*y+dy*u,e.pos.z+h*(.74f+.22f*u-1.96f*u*u)};
                quad30(dst,&n,p,b,right,drop?.75f:1.55f+1.3f*t,drop?0xdc2bd5f7:0xf215c2e9,drop?0x000fa2c9:0xcc0da6da);
            }
        }
    }
    unsigned jet_start=tn;
    // Blending is ordered. Draw the falling ribbons over their own pools,
    // even when a higher-priority feeder came first in the snapshot.
    for(unsigned i=0;i<count;i++){
        FxEmitter30 e=fx30.emit[index[i]];
        if(!(e.flags&3584))continue;
        if(tv)jet414(tv,&tn,e,right,tm,now,16u>>lod[i]);
        if(!clean421)liquid420(dst,&n,e,right,now,16u>>lod[i],tv!=NULL);
    }
    if(n||tn||nc421){
        sceGxmSetFrontDepthFunc(vita2d_get_context(),SCE_GXM_DEPTH_FUNC_LESS);
        sceGxmSetFrontDepthWriteEnable(vita2d_get_context(),SCE_GXM_DEPTH_WRITE_DISABLED);
        unsigned first=0;
        for(unsigned j=0;j<layer_count;j++){
            unsigned start=layers[j].start;
            if(start>first)vita2d_draw_array_textured(sheet414,SCE_GXM_PRIMITIVE_TRIANGLES,tv+first,start-first,0xffffffff);
            const Emitter421 *p=layers[j].p;
            unsigned copies=p->max_particles? (p->max_particles>4?4:p->max_particles):1;
            for(unsigned k=0;k<copies;k++){
                float life=p->rows?p->life[0]:1.f;
                float age=tm/life+unit210(layers[j].id)+(float)k/copies;
                unsigned alpha=(unsigned)(255.f*fade421(p,(age-floorf(age))*life,life));
                unsigned row61=p==&gas421&&(p->flags&4)&&unit210(layers[j].id+17*k+131*(unsigned)age)>.5f;
                if(alpha)vita2d_draw_array_textured(sheet414,SCE_GXM_PRIMITIVE_TRIANGLES,tv+start+row61*layers[j].n,layers[j].n,0xffffffu|(alpha<<24));
            }
            first=start+layers[j].n*((p==&gas421&&(p->flags&4))?2:1);
        }
        unsigned end=clean421?jet_start:tn;
        if(end>first)vita2d_draw_array_textured(sheet414,SCE_GXM_PRIMITIVE_TRIANGLES,tv+first,end-first,0xffffffff);
        if(clean421&&tv)for(unsigned i=0;i<count;i++){
            unsigned flags=fx30.emit[index[i]].flags;
            if(!(flags&3584))continue;
            unsigned steps=16u>>lod[i];
            drawjet421(tv+jet_start,steps,flags);
            jet_start+=6*(steps+((flags&65536)?0:8));
        }
        if(nc421)draw421(fv+texcount,right,up);
        if(n)vita2d_draw_array(SCE_GXM_PRIMITIVE_TRIANGLES,dst,n);
        sceGxmSetFrontDepthWriteEnable(vita2d_get_context(),SCE_GXM_DEPTH_WRITE_ENABLED);
    }
}


