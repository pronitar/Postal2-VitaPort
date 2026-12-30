/* One map per allocation. Cached mesh sections are instanced by their UE transforms.
   Transition panels reuse the exact original scene triangles and UVs. */
typedef struct { uint32_t first,n,mat; float radius; Vec3 axes[4]; } Section33;
typedef struct { Vec3 p[3]; uint32_t mat; } Panel33;
typedef struct { char key[32]; uint32_t off,len,hash; } Entry33;
_Static_assert(sizeof(Section33)==64 && sizeof(Panel33)==40 && sizeof(Entry33)==44,"scenery ABI");
static SceUID scenery_uid33;
static uint8_t *scenery_data33;
static unsigned sections33,panels33,base_tex33;
static Section33 *car_parts33;
// Optional trailing hashes bind each baked car section to the current map export.
// Missing in the live actor set means the day script removed the car before the first tick.
static uint32_t *vehicle_keys41;
static unsigned vehicle_index41[512],vehicle_count42;
static unsigned char vehicle_hidden41[512];
// Only the CPU-side section matrices change. No edits to the vertex buffer,
// the on-disk cache or the common W22Pose layout. A graphics reload must
// receive the current matrices even if all cars are asleep.
// Resolve by the live mesh name, never by the level export number. Each
// damaged model is read once per map and shared by matching vehicles.
typedef struct {
    uint32_t key,*data;
    SceUID uid;
    vita2d_texture material[8];
} Wreck416;
static Wreck416 wrecks416[32],*wreck_section416[512];
static unsigned wreck_count416,wreck_bytes416;
static unsigned char wreck_repeat416[512];
static int finite33(Vec3 p);
static int wreck_read416(FILE *file,Wreck416 *w){
    uint32_t h[3],e[4];
    if(fread(h,1,12,file)!=12||memcmp(h,"P2WR4160",8)||!h[2]||h[2]>32)return 0;
    for(unsigned i=0;i<h[2];i++){
        if(fread(e,1,16,file)!=16)return 0;
        if(e[0]!=w->key)continue;
        if(e[1]<12+16*h[2]||e[1]>32u*1024*1024||e[2]<12||e[2]>900000||
           e[2]>2097152-wreck_bytes416||fseek(file,e[1],SEEK_SET))return 0;
        uint32_t *p=w->data=gpu_alloc(SCE_KERNEL_MEMBLOCK_TYPE_USER_RW_UNCACHE,e[2],4096,SCE_GXM_MEMORY_ATTRIB_READ,&w->uid);
        if(!p||fread(p,1,e[2],file)!=e[2]||leaf_hash24((uint8_t*)p,e[2])!=e[3])return 0;
        unsigned n=p[0],nv=p[1],nt=p[2];
        if(!n||n>16||nv>30000||!nt||nt>8||12+12*n+20*nv+32768*nt!=e[2])return 0;
        for(unsigned j=0;j<n;j++){
            uint32_t *s=p+3+3*j;
            if(s[0]>=nv||!s[1]||s[1]%3||s[1]>nv-s[0]||s[2]>=nt)return 0;
        }
        vita2d_texture_vertex *v=(vita2d_texture_vertex*)(p+3+3*n);
        for(unsigned j=0;j<nv;j++)
            if(!finite33((Vec3){v[j].x,v[j].y,v[j].z})||!isfinite(v[j].u)||!isfinite(v[j].v))return 0;
        for(unsigned j=0;j<nt;j++){
            vita2d_texture *t=w->material+j;
            if(sceGxmTextureInitLinear(&t->gxm_tex,(uint8_t*)(v+nv)+32768*j,SCE_GXM_TEXTURE_FORMAT_R5G6B5,128,128,0)<0)return 0;
            vita2d_texture_set_filters(t,SCE_GXM_TEXTURE_FILTER_LINEAR,SCE_GXM_TEXTURE_FILTER_LINEAR);
            sceGxmTextureSetUAddrMode(&t->gxm_tex,SCE_GXM_TEXTURE_ADDR_REPEAT);
            sceGxmTextureSetVAddrMode(&t->gxm_tex,SCE_GXM_TEXTURE_ADDR_REPEAT);
        }
        wreck_bytes416+=e[2];
        return 1;
    }
    return 0;
}
static Wreck416 *wreck_model416(uint32_t key){
    if(!key)return NULL;
    for(unsigned i=0;i<wreck_count416;i++)if(wrecks416[i].key==key)return wrecks416+i;
    if(wreck_count416>=32)return NULL;
    Wreck416 *w=wrecks416+wreck_count416++;
    w->key=key;
    FILE *f=fopen("ux0:data/postal2-vita/wrecks416.bin","rb");
    if(f){
        if(!wreck_read416(f,w)&&w->data){gpu_free(w->uid);w->data=NULL;}
        fclose(f);
    }
    return w;
}
static void wreck_draw416(Wreck416 *w){
    uint32_t *p=w->data;
    vita2d_texture_vertex *v=(vita2d_texture_vertex*)(p+3+3*p[0]);
    for(unsigned i=0;i<p[0];i++){
        uint32_t *s=p+3+i*3;
        for(unsigned j=0;j<s[1];j+=4095){
            unsigned n=s[1]-j;
            vita2d_draw_array_textured(w->material+s[2],SCE_GXM_PRIMITIVE_TRIANGLES,v+s[0]+j,n>4095?4095:n,0xffffffff);
        }
    }
}
static uint32_t vehicle_generation415;
uint32_t scenery_generation415(void){return vehicle_generation415;}
void scenery_vehicle415(uint32_t id,const Vec3 axes[4],uint32_t wreck){
    if(!vehicle_keys41)return;
    Wreck416 *model=wreck_model416(wreck);
    unsigned seen=0;
    for(unsigned i=0;i<sections33;i++){
        if(vehicle_keys41[i]==id){
            memcpy(car_parts33[i].axes,axes,sizeof car_parts33[i].axes);
            wreck_section416[i]=model;
            wreck_repeat416[i]=model&&model->data&&seen;
            seen=1;
        }
    }
}
static void scenery_sync41(const W22Pose *poses,uint32_t count){
    if(!vehicle_keys41)return;
    int changed=count!=vehicle_count42;
    vehicle_count42=count;
    // Retry misses after tracker refresh, even when a removed object has
    // been replaced by another at the same slot and the count is unchanged.
    static unsigned retry42;
    changed|=(++retry42%20)==0;
    for(unsigned i=0;i<sections33;i++){
        unsigned j=vehicle_index41[i];
        if(j==UINT32_MAX&&!changed)continue;
        if(j>=count||poses[j].id!=vehicle_keys41[i]){
            for(j=0;j<count && poses[j].id!=vehicle_keys41[i];j++){}
            vehicle_index41[i]=j==count?UINT32_MAX:j;
        }
        vehicle_hidden41[i]=j==count||poses[j].hidden;
    }
}
static Panel33 *images33;
static vita2d_texture_vertex *local_mesh33;
static unsigned char alpha33[64];
// 5100 Hospital: use original material switch alternatives for individual BSP faces.
// Tables are sorted by the raw bits of the first vertex. No position rounding.
typedef struct {uint16_t group,base,alternate;} SwitchBatch41;
static SwitchBatch41 switches41[1024];
static unsigned switch_count41,face_count41,injured41;
static const Panel33 *faces41;
static unsigned switch_slot41(const Record *r){
    uint32_t first;
    memcpy(&first,r->v,4);
    unsigned lo=0,hi=face_count41;
    while(lo<hi){
        unsigned mid=lo+(hi-lo)/2;
        uint32_t x;memcpy(&x,faces41[mid].p,4);
        if(x<first)lo=mid+1;else hi=mid;
    }
    for(unsigned i=lo;i<face_count41;i++){
        const Panel33 *q=faces41+i;
        if(memcmp(q->p,r->v,4))break;
        if(!memcmp(q->p,r->v,12)&&!memcmp(q->p+1,r->v+1,12)&&!memcmp(q->p+2,r->v+2,12))
            return base_tex33+q->mat;
    }
    return 0;
}
static void switch_scene41(unsigned active){
    if(injured41==active)return;
    for(unsigned i=0;i<switch_count41;i++){
        SwitchBatch41 b=switches41[i];
        groups[b.group].mat=active?b.alternate:b.base;
    }
    injured41=active;
}
static void scenery_release33(void){
    switch_count41=face_count41=injured41=0;faces41=NULL;
    for(unsigned i=0;i<wreck_count416;i++)if(wrecks416[i].data)gpu_free(wrecks416[i].uid);
    wreck_count416=wreck_bytes416=0;
    memset(wrecks416,0,sizeof wrecks416);
    memset(wreck_section416,0,sizeof wreck_section416);
    memset(wreck_repeat416,0,sizeof wreck_repeat416);
    if(scenery_data33)gpu_free(scenery_uid33);
    vehicle_keys41=NULL;scenery_data33=NULL; sections33=panels33=0;
}
static int finite33(Vec3 p){
    return isfinite(p.x)&&isfinite(p.y)&&isfinite(p.z)&&fabsf(p.x)<=1e6f&&fabsf(p.y)<=1e6f&&fabsf(p.z)<=1e6f;
}
static int panel_order45(const void *a,const void *b){return memcmp(a,b,4);}
static int scenery_parse33(unsigned length,unsigned base){
    uint32_t *h=(uint32_t*)scenery_data33;
    unsigned ns=h[0],np=h[1],nv=h[2],nt=h[3];
    if(ns>512 || np>8192 || nv>100000 || nt>64 || base+nt>MAX_TEXTURES)return 0;
    unsigned cursor=16+ns*64+np*40+nv*20;
    if(cursor>length)return 0;
    car_parts33=(Section33*)(h+4);
    images33=(Panel33*)(car_parts33+ns);
    local_mesh33=(vita2d_texture_vertex*)(images33+np);
    for(unsigned i=0;i<ns;i++){
        const Section33 *s=car_parts33+i;
        if(s->mat>=nt || !s->n || s->n%3 || s->first>=nv || s->n>nv-s->first ||
           !isfinite(s->radius) || s->radius<0 || s->radius>1e6f)return 0;
        for(int j=0;j<4;j++)if(!finite33(s->axes[j]))return 0;
    }
    for(unsigned i=0;i<nv;i++){
        const vita2d_texture_vertex *v=local_mesh33+i;
        if(!finite33((Vec3){v->x,v->y,v->z}) || !isfinite(v->u) || !isfinite(v->v))return 0;
    }
    for(unsigned i=0;i<np;i++){
        if(images33[i].mat>=nt)return 0;
        for(int j=0;j<3;j++)if(!finite33(images33[i].p[j]))return 0;
    }
    if(np>1)qsort(images33,np,sizeof(*images33),panel_order45);
    for(unsigned i=0;i<nt;i++){
        if(length-cursor<4)return 0;
        uint32_t tag;memcpy(&tag,scenery_data33+cursor,4);cursor+=4;
        unsigned side=tag&65535u;
        if((side!=128 && side!=256) || (tag>>16)>1 || 2*side*side>length-cursor)return 0;
        alpha33[i]=tag>>16;
        vita2d_texture *t=tex[base+i]=atlas+base+i;
        if(sceGxmTextureInitLinear(&t->gxm_tex,scenery_data33+cursor,
           alpha33[i]?SCE_GXM_TEXTURE_FORMAT_A4R4G4B4:SCE_GXM_TEXTURE_FORMAT_R5G6B5,side,side,0)<0)return 0;
        vita2d_texture_set_filters(t,SCE_GXM_TEXTURE_FILTER_LINEAR,SCE_GXM_TEXTURE_FILTER_LINEAR);
        sceGxmTextureSetUAddrMode(&t->gxm_tex,SCE_GXM_TEXTURE_ADDR_REPEAT);
        sceGxmTextureSetVAddrMode(&t->gxm_tex,SCE_GXM_TEXTURE_ADDR_REPEAT);
        cursor+=2*side*side;
    }
    if(cursor!=length && length-cursor<ns*4)return 0;
    vehicle_keys41=cursor==length||!ns?NULL:(uint32_t*)(scenery_data33+cursor);
    if(vehicle_keys41)cursor+=ns*4;
    if(cursor!=length){
        if(length-cursor<8 || memcmp(scenery_data33+cursor,"SW41",4))return 0;
        memcpy(&face_count41,scenery_data33+cursor+4,4);cursor+=8;
        if(face_count41>40000 || length-cursor!=face_count41*sizeof(Panel33))return 0;
        faces41=(const Panel33*)(scenery_data33+cursor);
        for(unsigned j=0;j<face_count41;j++)if(faces41[j].mat>=nt)return 0;
    }
    memset(vehicle_index41,0,sizeof vehicle_index41);
    memset(vehicle_hidden41,vehicle_keys41?1:0,sizeof vehicle_hidden41);
    ++vehicle_generation415;
    sections33=ns;panels33=np;base_tex33=base;
    return 1;
}
// The terrain grid penetrates the sealed basement corner behind X_Shelving_Lg.
// Subtract only the interior bounded by the room's BSP planes. A crossing
// triangle can leave multiple exterior fragments; retain their original UVs.
typedef vita2d_texture_vertex TV42;
static float axis42(TV42 p,int axis){return axis==0?p.x:axis==1?p.y:p.z;}
static unsigned clip_room45(const Record *src,TV42 *out,const float bounds[6]){
    TV42 a[12],b[12],outer[12];
    unsigned n=3,written=0;
    memcpy(a,src->v,sizeof src->v);
    for(unsigned k=0;k<6 && n>=3;k++){
        unsigned m=0,q=0,inside=0;
        int axis=k/2;
        float sign=(k&1)?-1.f:1.f;
        for(unsigned j=0;j<n;j++){
            TV42 u=a[j],v=a[(j+1)%n];
            float d=(axis42(u,axis)-bounds[k])*sign;
            float e=(axis42(v,axis)-bounds[k])*sign;
            if(d>0)inside++;
            if(d>=0)b[m++]=u;
            if(d<=0)outer[q++]=u;
            if((d<0&&e>0)||(d>0&&e<0)){
                float t=d/(d-e);
                TV42 cut={u.x+t*(v.x-u.x),u.y+t*(v.y-u.y),u.z+t*(v.z-u.z),
                          u.u+t*(v.u-u.u),u.v+t*(v.v-u.v)};
                b[m++]=cut;outer[q++]=cut;
            }
        }
        // No interior area: leave the original record byte for byte.
        if(m<3 || !inside)return UINT32_MAX;
        for(unsigned j=2;j<q;j++){
            out[written++]=outer[0];out[written++]=outer[j-1];out[written++]=outer[j];
        }
        n=m;memcpy(a,b,n*sizeof(*b));
    }
    return written/3;
}
// Suburbs-1 BSP encloses two separate volumes. The floor is at -3744,
// with a 176 x 176 opening down to the bunker ceiling. Only subtract the
// opening from the surviving grid below the floor. Keep the outside UVs.
static unsigned basement42(const Record *src,TV42 *out){
    const float room[6]={-7375,-6992,-2984,-2432,-3744,-3464};
    const float shaft[6]={-7240,-7064,-2720,-2544,-4256,-3744};
    TV42 rest[128];
    unsigned n=clip_room45(src,rest,room),written=0;
    int changed=n!=UINT32_MAX;
    if(!changed){n=1;memcpy(rest,src->v,sizeof src->v);}
    for(unsigned j=0;j<n;j++){
        Record part={0};
        memcpy(part.v,rest+3*j,sizeof part.v);
        TV42 exterior[128];
        unsigned count=clip_room45(&part,exterior,shaft);
        if(count==UINT32_MAX){
            if(written+3>128)return UINT32_MAX;
            memcpy(out+written,part.v,sizeof part.v);
            written+=3;
        }else{
            changed=1;
            if(written+3*count>128)return UINT32_MAX;
            memcpy(out+written,exterior,3*count*sizeof(TV42));
            written+=3*count;
        }
    }
    return changed?written/3:UINT32_MAX;
}
// The next 90-unit terrain grid tile crosses the shelves at the staff entrance.
// Keep the original material, winding and interpolated UVs outside the BSP room.
static void storeclip45(Record *r,unsigned count,unsigned *used){
    const float bounds[6]={-7144,-6992,-4112,-2432,-3744,-3464};
    if(r->v[0].x < -7234 || r->v[0].x > -6902 || r->v[0].y < -4202 || r->v[0].y > -2342)return;
    TV42 exterior[128];
    unsigned n=clip_room45(r,exterior,bounds);
    if(n==UINT32_MAX || *used+n>256)return;
    memcpy(verts+3*(count+192+*used),exterior,n*3*sizeof(*verts));
    *used+=n;
    r->v[1]=r->v[2]=r->v[0];
}
static int scenery_open33(FILE *f,const char *map,unsigned base){
    uint32_t h[4];char key[64];
    if(fread(h,1,16,f)!=16||memcmp(h,"P2SC3300",8)||h[2]<1||h[2]>128||
       h[3]<16+44*h[2]||h[3]>128*1024*1024||fseek(f,0,SEEK_END)||
       ftell(f)!=(long)h[3]||fseek(f,16,SEEK_SET))return 0;
    snprintf(key,sizeof key,"%s%.48s",campaign27==3?"pl/":"",map);
    for(unsigned i=0;i<h[2];i++){
        Entry33 e;
        if(fread(&e,1,44,f)!=44||!memchr(e.key,0,32))return 0;
        if(strcasecmp(e.key,key))continue;
        if(e.off<16+44*h[2]||e.off>h[3]||e.len<16||e.len>2097152||e.len>h[3]-e.off||fseek(f,e.off,SEEK_SET))return 0;
        if(e.len==16)return 1;
        scenery_data33=gpu_alloc(SCE_KERNEL_MEMBLOCK_TYPE_USER_RW_UNCACHE,e.len,4096,SCE_GXM_MEMORY_ATTRIB_READ,&scenery_uid33);
        if(!scenery_data33||fread(scenery_data33,1,e.len,f)!=e.len||leaf_hash24(scenery_data33,e.len)!=e.hash)return 0;
        return scenery_parse33(e.len,base);
    }
    return campaign27==3;
}
static void scenery_load33(const char *map,unsigned base){
    FILE *f=fopen("ux0:data/postal2-vita/scenery33.bin","rb");
    if(!f||!scenery_open33(f,map,base)){
        scenery_release33();
        runtime_console_line("Optional scenery33 unavailable; using base scene");
    }
    if(f)fclose(f);
}
static void scenery_masks33(void){
    for(unsigned i=0;i<face_count41;i++)leaf_mask24[base_tex33+faces41[i].mat]=alpha33[faces41[i].mat];
    for(unsigned i=0;i<panels33;i++)leaf_mask24[base_tex33+images33[i].mat]=alpha33[images33[i].mat];
}
static void scenery_panel33(Record *r){
    unsigned lo=0,hi=panels33;
    while(lo<hi){
        unsigned mid=lo+(hi-lo)/2;
        if(panel_order45(images33+mid,r->v)<0)lo=mid+1;else hi=mid;
    }
    for(unsigned i=lo;i<panels33;i++){
        const Panel33 *q=images33+i;
        if(panel_order45(q,r->v))break;
        if(!memcmp(r->v,q->p,12)&&!memcmp(r->v+1,q->p+1,12)&&!memcmp(r->v+2,q->p+2,12)){
            r->mat=base_tex33+q->mat;break;
        }
    }
}
static void scenery_draw33(Vec3 eye,Vec3 f,Vec3 right,Vec3 up){
    if(!sections33)return;
    float view[16];memcpy(view,_vita2d_ortho_matrix,sizeof view);
    for(unsigned i=0;i<sections33;i++){
        if(vehicle_hidden41[i]||wreck_repeat416[i])continue;
        Wreck416 *wreck=wreck_section416[i];
        const Section33 *s=car_parts33+i;
        Vec3 d=subtract(s->axes[3],eye);
        float z=dot(d,f),r=s->radius;
        if(z+r<near_plane||z-r>far_plane||fabsf(dot(d,right))>z+1.415f*r||fabsf(dot(d,up))*(960.f/544.f)>z+2.16f*r)continue;
        for(int k=0;k<4;k++)for(int j=0;j<4;j++){
            Vec3 v=s->axes[k];
            _vita2d_ortho_matrix[4*k+j]=v.x*view[j]+v.y*view[j+4]+v.z*view[j+8]+(k==3?view[j+12]:0);
        }
        if(wreck&&wreck->data){wreck_draw416(wreck);continue;}
        if(alpha33[s->mat])sceGxmSetFrontDepthWriteEnable(vita2d_get_context(),SCE_GXM_DEPTH_WRITE_DISABLED);
        for(unsigned j=0;j<s->n;){
            unsigned n=s->n-j;if(n>4095)n=4095;
            vita2d_draw_array_textured(tex[base_tex33+s->mat],SCE_GXM_PRIMITIVE_TRIANGLES,local_mesh33+s->first+j,n,wreck?0xff343438:0xffffffff);
            j+=n;
        }
        if(alpha33[s->mat])sceGxmSetFrontDepthWriteEnable(vita2d_get_context(),SCE_GXM_DEPTH_WRITE_ENABLED);
    }
    memcpy(_vita2d_ortho_matrix,view,sizeof view);
}

// Local ambient cover for BSP batches. Only downward-facing horizontal triangles
// from the cached CPU read block enter this temporary 512-unit spatial hash.
typedef struct {float x,y,ax,ay,bx,by,z; unsigned mat;} Roof42;
typedef struct {uint16_t next,roof;} Link42;
typedef struct {
    uint16_t heads[4096];
    Link42 links[24576];
    Roof42 roofs[8192];
    unsigned nr,nl,overflow;
} Cover42;
static unsigned char shade42[MAX_BATCHES];
static unsigned covered42;
static unsigned cell42(int x,int y){return ((unsigned)x&63u)+(((unsigned)y&63u)<<6);}
static void ceiling42(Cover42 *c,const Record *r,int vhouse){
    const vita2d_texture_vertex *v=r->v;
    if(c->overflow||v[0].z!=v[1].z||v[0].z!=v[2].z)return;
    for(int j=0;j<3;j++)if(!(fabsf(v[j].x)<100000.f&&fabsf(v[j].y)<100000.f&&fabsf(v[j].z)<100000.f))return;
    Roof42 a={v[0].x,v[0].y,v[1].x-v[0].x,v[1].y-v[0].y,v[2].x-v[0].x,v[2].y-v[0].y,v[0].z,r->mat};
    if(a.ax*a.by-a.ay*a.bx> -8192.f)return;
    float x0=fminf(v[0].x,fminf(v[1].x,v[2].x)),x1=fmaxf(v[0].x,fmaxf(v[1].x,v[2].x));
    float y0=fminf(v[0].y,fminf(v[1].y,v[2].y)),y1=fmaxf(v[0].y,fmaxf(v[1].y,v[2].y));
    if(x1-x0>2500.f||y1-y0>2500.f)return;
    // VincesHouse uses a dense rectangular grid. Combine only two
    // complementary triangles sharing the same box, diagonal and material.
    // Previously registered hash cells remain valid for the rectangle.
    if(vhouse&&c->nr){
        Roof42 *p=c->roofs+c->nr-1;
        if(p->mat==a.mat&&p->z==a.z&&p->ax*p->by-p->ay*p->bx<0){
            float xs[]={p->x,p->x+p->ax,p->x+p->bx,v[0].x,v[1].x,v[2].x};
            float ys[]={p->y,p->y+p->ay,p->y+p->by,v[0].y,v[1].y,v[2].y};
            unsigned mask[2]={0};
            for(unsigned k=0;k<6;k++){
                if((xs[k]!=x0&&xs[k]!=x1)||(ys[k]!=y0&&ys[k]!=y1))break;
                mask[k/3]|=1u<<((xs[k]==x1)+2*(ys[k]==y1));
            }
            unsigned shared=mask[0]&mask[1];
            if((mask[0]|mask[1])==15&&(shared==6||shared==9)){
                *p=(Roof42){x0,y0,x1-x0,0,0,y1-y0,a.z,a.mat};
                return;
            }
        }
    }
    if(c->nr>=8192){c->overflow=1;return;}
    c->roofs[c->nr]=a;
    for(int j=(int)floorf(y0/512);j<=(int)floorf(y1/512);j++)
    for(int i=(int)floorf(x0/512);i<=(int)floorf(x1/512);i++){
        if(c->nl>=24576){c->overflow=1;return;}
        unsigned h=cell42(i,j);
        c->links[c->nl]=(Link42){c->heads[h],c->nr};
        c->heads[h]=++c->nl;
    }
    c->nr++;
}
static int overhead42(const Cover42 *c,float x,float y,float z){
    if(!(fabsf(x)<100000.f&&fabsf(y)<100000.f&&fabsf(z)<100000.f))return 0;
    unsigned h=cell42((int)floorf(x/512),(int)floorf(y/512));
    for(unsigned i=c->heads[h];i;i=c->links[i-1].next){
        const Roof42 *a=c->roofs+c->links[i-1].roof;
        if(a->z-z<36.f||a->z-z>420.f||leaf_mask24[a->mat])continue;
        float dx=x-a->x,dy=y-a->y;
        if(a->ax>0&&a->by>0&&a->ay==0&&a->bx==0){if(dx>=0&&dy>=0&&dx<=a->ax&&dy<=a->by)return 1;continue;}
        float s=dx*a->by-dy*a->bx,t=a->ax*dy-a->ay*dx;
        if(s<=0.f&&t<=0.f&&s+t>=a->ax*a->by-a->ay*a->bx)return 1;
    }
    return 0;
}
static void shade_level42(const Cover42 *c,unsigned bsp){
    covered42=0;memset(shade42,0,sizeof shade42);
    if(!c||c->overflow)return;
    for(unsigned i=0;i<ng;i++){
        const Batch *b=groups+i;
        Vec3 p=b->mid,r=b->half;
        if(b->first+b->n>bsp||leaf_mask24[b->mat]||r.x>512||r.y>512||r.z>300)continue;
        float x=fminf(120,r.x*.6f),y=fminf(120,r.y*.6f);
        if(!overhead42(c,p.x,p.y,p.z))continue;
        unsigned n=overhead42(c,p.x+x,p.y+y,p.z)+overhead42(c,p.x-x,p.y-y,p.z)
                  +overhead42(c,p.x-x,p.y+y,p.z)+overhead42(c,p.x+x,p.y-y,p.z);
        if(n>=2)shade42[i]=n==4?2:1;
    }
    // Budget new draw boundaries once per map. Keep complete materials and
    // prefer larger contiguous runs, independent of camera movement.
    unsigned budget=16;
    for(unsigned i=0;i<ng;){
        if(!shade42[i]){i++;continue;}
        unsigned start=i,faces=0,grade=2;
        while(i<ng&&shade42[i]&&groups[i].mat==groups[start].mat){
            faces+=groups[i].n;if(shade42[i]<grade)grade=shade42[i];i++;
        }
        unsigned cost=(start&&groups[start-1].mat==groups[start].mat)
                     +(i<ng&&groups[i].mat==groups[start].mat);
        if(cost>budget||faces<cost*14){memset(shade42+start,0,i-start);continue;}
        budget-=cost;
        memset(shade42+start,grade,i-start);covered42+=i-start;
    }
}
