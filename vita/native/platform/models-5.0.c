/* PVM4, with PVM2/PVM3 compatibility. Decode once into GPU-addressable indexed streams. Interpolated instances use
   bounded temporary space, with the same weights on the head socket. */
extern SceGxmVertexProgram *_vita2d_textureVertexProgram;
extern SceGxmFragmentProgram *_vita2d_textureFragmentProgram;
extern const SceGxmProgramParameter *_vita2d_textureWvpParam;
typedef struct {uint32_t tex;uint16_t count,section;const uint16_t *idx;} ModelPart25;
typedef struct {
    uint32_t key,n,frames,parts,head;
    float socket[12][3];
    unsigned bones,head_bone,has_rig;
    const unsigned char *rig;
    float head_inv[9];
    vita2d_texture_vertex *vertices;
    const int16_t *uv83;
    ModelPart25 batch[32];
} ActorMesh25;
static ActorMesh25 model_meshes[320];
static vita2d_texture model_textures[640];
static unsigned char opacity74[640];
static uint32_t model_skins[1024][2],model_nskins,model_count;
static uint32_t model_u32(const unsigned char *p){
    uint32_t v;memcpy(&v,p,4);return v;
}
#include "rig-cache-4.19.h"
typedef struct {uint16_t *alias;unsigned attempted;} ModelRig419;
static ModelRig419 rig_cache419[320];
static unsigned rig_frame419,rig_active419,rig_slots419,rig_saved419,rig_vertices419,rig_weights419;
enum { RIG_ACTIVE_LIMIT419=8 };
static void begin_rig_cache419(int rws){rig_active419=rws;rig_frame419=0;}
static void end_rig_cache419(void){rig_active419=0;}
static void drop_rig_cache419(void){
    if(!rig_slots419)return;
    for(unsigned i=0;i<model_count;i++){
        free(rig_cache419[i].alias);
        rig_cache419[i]=(ModelRig419){0};
    }
    rig_slots419=0;
}
static const uint16_t *model_alias419(const ActorMesh25 *m){
    if(!rig_active419)return NULL;
    ModelRig419 *cache=&rig_cache419[m-model_meshes];
    if(!cache->attempted&&rig_frame419==0&&rig_slots419<RIG_ACTIVE_LIMIT419){
        cache->attempted=1;
        rig_frame419++;
        rig_slots419++;
        cache->alias=rig_alias419(m->rig,m->n);
    }
    return cache->alias;
}
static void report_rig_cache419(void){
    if(rig_vertices419){
        char line[128];
        snprintf(line,sizeof line,"RIG80 skin vertices=%u reused=%u weight_evaluations_saved=%u",
            rig_vertices419,rig_saved419,rig_weights419);
        runtime_console_line(line);
    }
    rig_vertices419=rig_saved419=rig_weights419=0;
}
/* The first pass bounds-checks the packed file and sizes the GPU allocation.
   The second one expands vertices and copies aligned index lists. */
static size_t model_parse(const unsigned char *p,const unsigned char *end,unsigned meshes,unsigned textures,unsigned char *gpu,int version,unsigned char *cpu,size_t *rig_size){
    size_t bytes=0;
    // On pass two, preserve packed UVs beside the existing immutable CPU rig.
    // No persistent pointers into scratch geometry or the uncached GPU block.
    int16_t *cached83=(gpu&&cpu&&version>=3&&*rig_size)?(int16_t*)(cpu+*rig_size):NULL;
    for(unsigned i=0;i<meshes;i++){
        if(end-p<20)return 0;
        ActorMesh25 *m=model_meshes+i;
        m->key=model_u32(p);m->n=model_u32(p+4);
        const uint32_t frames=model_u32(p+8);
        const unsigned face_rig=version>=4 && (frames>>31);
        m->frames=frames & (face_rig ? 0x7fffffffu : UINT32_MAX);
        m->has_rig=version>=3 && (m->frames!=1 || face_rig);
        m->parts=model_u32(p+12);m->head=model_u32(p+16);
        m->rig=NULL;
        if(face_rig && m->frames!=1)return 0;
        p+=20;
        if(!m->key||!m->n||m->n>8192||!m->parts||m->parts>32||
           (m->frames!=1&&m->frames!=9&&m->frames!=12&&
             !(m->key==2486818659u&&m->frames==4&&!m->head)&&
             !(m->key==2142354685u&&m->frames==6&&!m->head))||(m->head&&m->frames==1))return 0;
        if(m->head){
            if((size_t)(end-p)<6*m->frames)return 0;
            for(unsigned f=0;f<m->frames;f++,p+=6)for(unsigned j=0;j<3;j++)
                m->socket[f][j]=((const int16_t*)p)[j]/32.f;
        }
        unsigned count=m->frames*m->n;
        if((size_t)(end-p)<count*6+m->n*4)return 0;
        const int16_t *v=(const int16_t*)p,*uv=v+count*3;
        p+=count*6+m->n*4;
        bytes=(bytes+15)&~(size_t)15;
        if(gpu){
            m->uv83=NULL;
            if(m->has_rig&&cached83){
                m->uv83=cached83;
                memcpy(cached83,uv,4*m->n);
                cached83+=2*m->n;
            }
            m->vertices=(vita2d_texture_vertex*)(gpu+bytes);
            for(unsigned j=0;j<count;j++,v+=3){
                unsigned t=2*(j%m->n);
                m->vertices[j]=(vita2d_texture_vertex){v[0]/32.f,v[1]/32.f,v[2]/32.f,uv[t]/1024.f,uv[t+1]/1024.f};
            }
        }
        bytes+=count*sizeof(vita2d_texture_vertex);
        unsigned total=0;
        for(unsigned j=0;j<m->parts;j++){
            if(end-p<8||model_u32(p)>=textures)return 0;
            ModelPart25 *b=m->batch+j;
            b->tex=model_u32(p);b->count=(uint16_t)model_u32(p+4);b->section=(uint16_t)(model_u32(p+4)>>16);p+=8;
            unsigned n=b->count;
            if(!n||n%3||n>(m->key==2486818659u?24576u:19500u)-total||(size_t)(end-p)<n*2)return 0;
            if(gpu){
                memcpy(gpu+bytes,p,n*2);
                b->idx=(const uint16_t*)(gpu+bytes);
            }else{
                for(unsigned k=0;k<n;k++)if(((const uint16_t*)p)[k]>=m->n)return 0;
            }
            p+=n*2;total+=n;bytes+=(2*n+3)&~3u;
        }
    }
    if(version<3){*rig_size=0;return p==end?bytes:0;}
    while((uintptr_t)p&3u){if(p==end||*p++)return 0;}
    const unsigned char *start=p;
    *rig_size=(size_t)(end-start);
    if(cpu)memcpy(cpu,start,*rig_size);
    for(unsigned i=0;i<meshes;i++){
        ActorMesh25 *m=model_meshes+i;
        if(!m->has_rig)continue;
        if(end-p<16||model_u32(p)!=m->key||model_u32(p+4)!=m->n)return 0;
        m->bones=model_u32(p+8);m->head_bone=model_u32(p+12);p+=16;
        if(!m->bones||m->bones>(m->frames==1?256u:1024u))return 0;
        if(m->head){
            if(m->head_bone>=m->bones||end-p<36)return 0;
            memcpy(m->head_inv,p,36);p+=36;
            for(int j=0;j<9;j++)if(!isfinite(m->head_inv[j]))return 0;
        }else if(m->head_bone!=UINT32_MAX)return 0;
        if(cpu)m->rig=cpu+(p-start);
        for(unsigned v=0;v<m->n;v++){
            if(end-p<4)return 0;
            unsigned n=model_u32(p);p+=4;
            if(!n||n>256||(size_t)(end-p)<n*20)return 0;
            float sum=0;
            for(unsigned j=0;j<n;j++,p+=20){
                if(model_u32(p)>=m->bones)return 0;
                float w[4];memcpy(w,p+4,16);
                for(int k=0;k<4;k++)if(!isfinite(w[k]))return 0;
                if(w[3]<0.f||w[3]>1.001f)return 0;
                sum+=w[3];
            }
            if(fabsf(sum-1.f)>.002f)return 0;
        }
    }
    return p==end?bytes:0;
}

extern void *models500_open(const char *,int);
extern size_t models500_read(void *,unsigned char *,size_t);
extern void models500_close(void *);
static int read_models341(void *f,void *dst,size_t bytes){
    return models500_read(f,(unsigned char*)dst,bytes)==bytes;
}
#include <psp2/kernel/cpu.h>
#include <stdatomic.h>
// Workers only decode retail packages. Only the owner thread submits GXM commands.
static SceUID model_worker512=-1;
static _Atomic(void *) model_result512;
static int model_bank512;
static void core_note512(const char *name,int wanted){
    char s[120];
    int mask=sceKernelGetThreadCpuAffinityMask(sceKernelGetThreadId());
    snprintf(s,sizeof s,"CORE512 %s mask=0x%x fourth=%d request=%d",name,mask,mask==SCE_KERNEL_CPU_MASK_SYSTEM,wanted);
    runtime_console_line(s);
}
static int decode_models512(SceSize size,void *arg){
    (void)size;(void)arg;
    int request=sceKernelChangeThreadCpuAffinityMask(sceKernelGetThreadId(),SCE_KERNEL_CPU_MASK_SYSTEM);
    core_note512("models",request);
    uint64_t t=sceKernelGetProcessTimeWide();
    void *result=models500_open(root500(),model_bank512);
    atomic_store(&model_result512,result);
    char msg[100];
    snprintf(msg,sizeof msg,"CORE512 model_cpu_ms=%u bank=%d ready=%d",(unsigned)((sceKernelGetProcessTimeWide()-t)/1000),model_bank512,result!=NULL);
    runtime_console_line(msg);
    return 0;
}
static void launch_models512(int pl){
    if(model_count||model_worker512>=0)return;
    model_bank512=pl;
    model_worker512=sceKernelCreateThread("P2ModelRead",decode_models512,0x10000110,768*1024,0,0,NULL);
    if(model_worker512<0||sceKernelStartThread(model_worker512,0,NULL)<0){
        if(model_worker512>=0)sceKernelDeleteThread(model_worker512);
        model_worker512=-1;
        runtime_console_line("CORE512 worker unavailable, synchronous loading");
    }
}
static void *take_models512(int pl){
    if(model_worker512<0)return NULL;
    uint64_t t=sceKernelGetProcessTimeWide();
    int status=0;
    unsigned timeout=1000000;
    /* On final exit no caller will consume the model bank. */
    int rc=sceKernelWaitThreadEnd(model_worker512,&status,pl<0?&timeout:NULL);
    if(rc<0){runtime_console_line("CORE512 cannot join worker");return NULL;}
    sceKernelDeleteThread(model_worker512);model_worker512=-1;
    void *m=atomic_exchange(&model_result512,NULL);
    char msg[96];
    snprintf(msg,sizeof msg,"CORE512 join_ms=%u reuse=%d",(unsigned)((sceKernelGetProcessTimeWide()-t)/1000),model_bank512==pl&&m);
    runtime_console_line(msg);
    if(m&&model_bank512!=pl){models500_close(m);return NULL;}
    return m;
}
static unsigned last_tex512,draw512,merged512,kept512;
static void report_draw512(unsigned fps){
    char s[104];snprintf(s,sizeof s,"PERF512 frames=120 last_fps=%u model_draws=%u merged=%u binds_saved=%u",fps,draw512,merged512,kept512);
    runtime_console_line(s);draw512=merged512=kept512=0;
}

static int models_init(const char *path){
    if(model_count)return model_count;
    void *f=take_models512(campaign27==3);
    if(model_worker512>=0)return 0;
    if(!f)f=models500_open(path,campaign27==3);
    if(!f)return 0; /* Rust logged the package and cause. */

    const char *phase="header";
    unsigned request=20;
    char diagnostic[136];
    uint32_t h[5];
    unsigned char *geometry=NULL,*rgb=NULL,*vbo=NULL,*cpu=NULL;
    size_t rig_size=0;
    SceUID uid,vid;
    if(!read_models341(f,h,20)||(memcmp(h,"PVM2",4)&&memcmp(h,"PVM3",4)&&memcmp(h,"PVM4",4))||!h[1]||h[1]>320||
       !h[2]||h[2]>640||h[3]>1024||!h[4]||h[4]>16u*1024*1024)goto bad;
    phase="skin table";request=8*h[3];
    if(!read_models341(f,model_skins,request))goto bad;
    for(unsigned i=0;i<h[3];i++)if(model_skins[i][1]>=h[2])goto bad;
    phase="geometry RAM";request=h[4];geometry=malloc(h[4]);
    if(!geometry)goto bad;
    phase="geometry read";if(!read_models341(f,geometry,h[4]))goto bad;
    phase="geometry validation";
    const int version=!memcmp(h,"PVM4",4)?4:(!memcmp(h,"PVM3",4)?3:2);
    size_t bytes=model_parse(geometry,geometry+h[4],h[1],h[2],NULL,version,NULL,&rig_size);
    /* Keep this bound identical to build500. Do not change the PVM3 file-size guard. */
    const size_t max_vertex_bytes96=16u*1024*1024+(campaign27==3 ? 256u*1024 : 0u);
    if(!bytes||bytes>max_vertex_bytes96)goto bad;
    phase="rig RAM";request=rig_size;
    size_t uv83=0;
    if(rig_size){
        for(unsigned i=0;i<h[1];i++)if(model_meshes[i].has_rig)uv83+=4*model_meshes[i].n;
        if((rig_size&1)||uv83>512u*1024u)uv83=0;
        cpu=malloc(rig_size+uv83);
        if(!cpu&&uv83){uv83=0;cpu=malloc(rig_size);}
        if(!cpu)goto bad;
    }
    phase="vertex buffer";request=bytes;
    vbo=gpu_alloc(SCE_KERNEL_MEMBLOCK_TYPE_USER_MAIN_PHYCONT_NC_RW,bytes,4096,SCE_GXM_MEMORY_ATTRIB_READ,&vid);
    if(!vbo)goto bad;
    phase="vertex decode";
    size_t pass83=uv83?rig_size:0;
    if(model_parse(geometry,geometry+h[4],h[1],h[2],vbo,version,cpu,&pass83)!=bytes||pass83!=rig_size)goto bad;
    snprintf(diagnostic,sizeof diagnostic,"UV83 cache_bytes=%u",(unsigned)uv83);runtime_console_line(diagnostic);
    free(geometry);geometry=NULL;
    unsigned char sides[640];
    phase="texture sizes";request=h[2];
    if(!read_models341(f,sides,h[2]))goto bad;
    unsigned tex_bytes=0,offset=0;
    for(unsigned i=0;i<h[2];i++){
        opacity74[i]=sides[i]&1u;sides[i]&=254u;
        if(sides[i]!=64&&sides[i]!=128)goto bad;
        tex_bytes+=2u*sides[i]*sides[i];
    }
    snprintf(diagnostic,sizeof diagnostic,"MODELS341 geometry=%u rig=%u vbo=%u textures=%u",h[4],(unsigned)rig_size,(unsigned)bytes,tex_bytes);
    runtime_console_line(diagnostic);
    phase="texture buffer";request=tex_bytes;
    rgb=gpu_alloc(SCE_KERNEL_MEMBLOCK_TYPE_USER_CDRAM_RW,tex_bytes,256*1024,SCE_GXM_MEMORY_ATTRIB_READ,&uid);
    if(!rgb)goto bad;
    phase="texture read";
    if(!read_models341(f,rgb,tex_bytes)||models500_read(f,(unsigned char*)h,1)!=0)goto bad;
    phase="texture init";
    for(unsigned i=0;i<h[2];i++){
        vita2d_texture *t=model_textures+i;
        if(sceGxmTextureInitLinear(&t->gxm_tex,rgb+offset,opacity74[i]?SCE_GXM_TEXTURE_FORMAT_A4R4G4B4:SCE_GXM_TEXTURE_FORMAT_R5G6B5,sides[i],sides[i],0)<0)goto bad;
        offset+=2u*sides[i]*sides[i];
        vita2d_texture_set_filters(t,SCE_GXM_TEXTURE_FILTER_LINEAR,SCE_GXM_TEXTURE_FILTER_LINEAR);
        sceGxmTextureSetUAddrMode(&t->gxm_tex,SCE_GXM_TEXTURE_ADDR_REPEAT);
        sceGxmTextureSetVAddrMode(&t->gxm_tex,SCE_GXM_TEXTURE_ADDR_REPEAT);
    }
    models500_close(f);model_nskins=h[3];model_count=h[1];
    return model_count;
bad:
    snprintf(diagnostic,sizeof diagnostic,"ERROR: original models %s (%u bytes)",phase,request);
    models500_close(f);free(geometry);free(cpu);
    if(rgb)gpu_free(uid);
    if(vbo)gpu_free(vid);
    runtime_console_line(diagnostic);
    return 0;
}
static const ActorMesh25 *model_lookup25(uint32_t key){
    if(!key||!model_count)return NULL;
    // Immutable model pack. Cache misses as well as hits for absent props.
    static uint32_t keys[256];
    static uint16_t indices[256];
    unsigned slot=(key^(key>>16))&255;
    if(keys[slot]!=key){
        unsigned i=0;
        while(i<model_count&&model_meshes[i].key!=key)i++;
        keys[slot]=key;indices[slot]=i;
    }
    return indices[slot]<model_count?model_meshes+indices[slot]:NULL;
}
// The snapshot is ordered by distance. Spend the bounded temporary pool on
// nearby actors first. Distant actors still use an indexed original frame.
typedef struct { uint32_t id,model; float time,phase,walk; unsigned tick; } Gait26;
static Gait26 gait26[MAX_ACTORS*2];
static unsigned gait_tick26;
typedef struct { unsigned a,b,c,d; float step,idle,walk; } Pose26;
static Pose26 pose26(const SceneActor *a,float time,unsigned frames){
    Gait26 *g=NULL,*old=gait26;
    for(unsigned i=0;i<MAX_ACTORS*2;i++){
        Gait26 *v=gait26+i;
        if(v->id==a->id&&v->model==a->model){g=v;break;}
        if(gait_tick26-v->tick>gait_tick26-old->tick)old=v;
    }
    const float moving=a->speed>6.f?1.f:0.f;
    float dt=g?time-g->time:0.f;
    if(dt<0.f)dt+=60.f;
    if(!g||dt>.35f||gait_tick26-g->tick>3){
        if(!g)g=old;
        *g=(Gait26){a->id,a->model,time,(float)(a->id%8),moving,gait_tick26};
        dt=0.f;
    }
    g->time=time;g->tick=gait_tick26;
    float delta=dt*6.f;
    if(moving)g->walk=fminf(1.f,g->walk+delta);
    else g->walk=fmaxf(0.f,g->walk-delta);
    // Eight cached samples span a full stride. Keep sub-walking speeds
    // proportional and never let a velocity spike index outside the cycle.
    float hz=a->kind==1?fminf(16.f,fmaxf(0.f,a->speed*.08f)):10.f;
    // Carry the animation phase over the VM/mesh-cache boundary. The
    // renderer clock remains a fallback for models with no active track.
    if(a->kind==1 && a->stride79g>=0.f && a->stride79g<1.f)
        g->phase=a->stride79g*8.f;
    else g->phase+=dt*hz*g->walk;
    if(g->phase>=8.f)g->phase-=8.f;
    unsigned f=(unsigned)g->phase;
    Pose26 p={1+f,1+(f+1)%8,0,0,g->phase-f,0,g->walk};
    if(frames==4||frames==6){
        unsigned n=frames==4?4:2;
        float x=fmaxf(time,0.f)*(.25f*n)+(a->id%16)*.25f;
        unsigned i=(unsigned)x;
        p.c=i%n;p.d=(i+1)%n;p.idle=x-i;
        if(frames==4){p.a=p.b=0;p.walk=0.f;}
        else{float stride=g->phase*.5f;unsigned j=(unsigned)stride;
             p.a=2+j%4;p.b=2+(j+1)%4;p.step=stride-j;}
    }else if(frames==12){
        float x=time+(a->id%16)*.25f;
        unsigned i=(unsigned)x;
        p.c=i%4?8+i%4:0;
        p.d=(i+1)%4?8+(i+1)%4:0;
        p.idle=x-i;
    }
    return p;
}
static inline float mix26(float a,float b,float w){return a+(b-a)*w;}
static inline float blend26(Pose26 p,float a,float b,float c,float d){
    return mix26(mix26(c,d,p.idle),mix26(a,b,p.step),p.walk);
}
static const vita2d_texture_vertex *morph26(const ActorMesh25 *m,Pose26 *p){
    unsigned bytes=m->n*sizeof(vita2d_texture_vertex);
    vita2d_texture_vertex *v=NULL;
    if((p->walk>0.f||p->c!=p->d)&&vita2d_pool_free_space()>bytes+196640u)
        v=vita2d_pool_memalign(bytes,16);
    if(!v){
        unsigned f=p->walk<.5f?(p->idle<.5f?p->c:p->d):(p->step<.5f?p->a:p->b);
        *p=(Pose26){f,f,f,f,0,0,0};
        return m->vertices+m->n*f;
    }
    const vita2d_texture_vertex *a=m->vertices+m->n*p->a,*b=m->vertices+m->n*p->b;
    const vita2d_texture_vertex *c=m->vertices+m->n*p->c,*d=m->vertices+m->n*p->d;
    if(p->walk==0.f||p->walk==1.f){
        float w=p->walk?p->step:p->idle;
        if(!p->walk){a=c;b=d;}
        for(unsigned i=0;i<m->n;i++)v[i]=(vita2d_texture_vertex){
            mix26(a[i].x,b[i].x,w),mix26(a[i].y,b[i].y,w),mix26(a[i].z,b[i].z,w),a[i].u,a[i].v};
    }else{
        for(unsigned i=0;i<m->n;i++)v[i]=(vita2d_texture_vertex){
            blend26(*p,a[i].x,b[i].x,c[i].x,d[i].x),
            blend26(*p,a[i].y,b[i].y,c[i].y,d[i].y),
            blend26(*p,a[i].z,b[i].z,c[i].z,d[i].z),a[i].u,a[i].v};
    }
    return v;
}
static void models_begin(void){
    last_tex512=UINT32_MAX; // the preceding pass may have changed the binding
    ++gait_tick26;
    if(!model_count)return;
    SceGxmContext *ctx=vita2d_get_context();
    sceGxmSetVertexProgram(ctx,_vita2d_textureVertexProgram);
    sceGxmSetFragmentProgram(ctx,_vita2d_textureFragmentProgram);
    sceGxmSetBackPolygonMode(ctx,SCE_GXM_POLYGON_MODE_TRIANGLE_FILL);
}
// Vita may relocate this table to 16 mod 32. The 3.1b auto-vectorized
// vld2.32 [r1:256] faults there. Read each key as a single 32-bit word.
static __attribute__((noinline)) unsigned skin_texture32(uint32_t skin,unsigned fallback){
    const volatile uint32_t (*pairs)[2]=model_skins;
    if(!skin||!model_nskins)return fallback;
    static uint32_t keys[256];
    static uint16_t indices[256];
    unsigned slot=(skin^(skin>>16))&255;
    if(keys[slot]!=skin){
        unsigned i=0;
        while(i<model_nskins&&pairs[i][0]!=skin)i++;
        keys[slot]=skin;indices[slot]=i;
    }
    return indices[slot]<model_nskins?pairs[indices[slot]][1]:fallback;
}
static unsigned material70(const ModelPart25 *b,unsigned j,uint32_t skin,uint32_t second){
    if(b->section==2)return skin_texture32(second,b->tex);
    if(b->section==1||(!b->section&&!j))return skin_texture32(skin,b->tex);
    return b->tex;
}
static void model_pass70(const ActorMesh25 *m,const vita2d_texture_vertex *vertices,uint32_t skin,uint32_t second,const float *wvp){
    SceGxmContext *ctx=vita2d_get_context();
    void *uniform=NULL;
    if(sceGxmReserveVertexDefaultUniformBuffer(ctx,&uniform)<0||!uniform)return;
    sceGxmSetUniformDataF(uniform,_vita2d_textureWvpParam,0,16,wvp);
    sceGxmSetVertexStream(ctx,0,vertices);
    for(unsigned j=0;j<m->parts;j++){
        const ModelPart25 *b=m->batch+j;
        unsigned tex=material70(b,j,skin,second);
        // Preserve draw order, effective skin, padding and the current transform.
        unsigned n=b->count;
        while(j+1<m->parts){
            const ModelPart25 *next=m->batch+j+1;
            if(material70(next,j+1,skin,second)!=tex||next->idx!=b->idx+n||n+next->count>19500)break;
            n+=next->count;j++;merged512++;
        }
        if(tex!=last_tex512){
            sceGxmSetFragmentTexture(ctx,0,&model_textures[tex].gxm_tex);
            last_tex512=tex;
        }else kept512++;
        if(opacity74[tex])sceGxmSetFrontDepthWriteEnable(ctx,SCE_GXM_DEPTH_WRITE_DISABLED);
        sceGxmDraw(ctx,SCE_GXM_PRIMITIVE_TRIANGLES,SCE_GXM_INDEX_FORMAT_U16,b->idx,n);
        if(opacity74[tex])sceGxmSetFrontDepthWriteEnable(ctx,SCE_GXM_DEPTH_WRITE_ENABLED);
        draw512++;
    }
}
/* World-space transform from the current animated socket. No pickup pivots. */
static void held58(const SceneActor *a){
    if(!(a->flags&32u)||!a->weapon_model||a->kind!=1)return;
    const ActorMesh25 *gun=model_lookup25(a->weapon_model);
    if(!gun||gun->frames!=1)return;
    const float *f=a->weapon_frame;
    float wvp[16];
    for(int i=0;i<4;i++){
        const float x=_vita2d_ortho_matrix[i],y=_vita2d_ortho_matrix[4+i],z=_vita2d_ortho_matrix[8+i];
        for(int j=0;j<3;j++){
            const float *axis=f+3+3*j;
            wvp[4*j+i]=x*axis[0]+y*axis[1]+z*axis[2];
        }
        wvp[12+i]=_vita2d_ortho_matrix[12+i]+x*f[0]+y*f[1]+z*f[2];
    }
    for(unsigned i=0;i<16;i++)if(!isfinite(wvp[i]))return;
    model_pass70(gun,gun->vertices,a->weapon_skin,0,wvp);
}

/* Frames supplied by the VM are world-space and already scaled. The VM's
   pointers expire when the scene returns. Only pooled vertices and copied
   matrix uniforms are submitted to the GPU. */
/* The model database is allocated once by models_init and lives for the
   process. Do not retain actor, VM, alias-cache, GXM or bone pointers. */
#include <psp2/kernel/cpu.h>
enum { SKIN_JOBS80=24, SKIN_BONES80=112, SKIN_VERTS80=40960 };
enum { SKIN019_PENDING, SKIN019_RUNNING, SKIN019_READY, SKIN019_CANCELLED, SKIN019_FAILED };
typedef struct {
    const unsigned char *rig;
    const int16_t *uv83;
    unsigned n,first,state,mesh95,reused95,weights95;
    float bones[12*SKIN_BONES80];
} SkinJob80;
static struct {
    SkinJob80 jobs[SKIN_JOBS80];
    vita2d_texture_vertex result[SKIN_VERTS80];
    unsigned count,state;
    int request,thread;
} skin80;
/* The index is owned exclusively by the renderer. Detach all results if
   the previous snapshot hasn't finished. Never stall for a late job. */
static SkinJob80 *current_skin80[MAX_ACTORS];
static unsigned skin_sent80,skin_used80,skin_verts80,skin_missed80;

/* The model database is immutable for the life of the skin worker.
   No renderer-owned alias pointers cross the queue. At most one scan per
   snapshot, at most 64 KiB of retained index arrays across all models. */
enum { SKIN_ALIAS_LIMIT95=32768 };
typedef struct { const unsigned char *rig; unsigned n; uint16_t *indices; } SkinAlias95;
static SkinAlias95 skin_cache95[320];
static unsigned skin_cached95;
static const uint16_t *skin_alias95(const SkinJob80 *job,unsigned *built){
    if(job->mesh95>=320||job->n>RIG_VERTICES419)return NULL;
    SkinAlias95 *slot=skin_cache95+job->mesh95;
    if(slot->rig)return slot->rig==job->rig&&slot->n==job->n?slot->indices:NULL;
    if(*built||job->n>SKIN_ALIAS_LIMIT95-skin_cached95)return NULL;
    *built=1;
    slot->rig=job->rig;slot->n=job->n;
    slot->indices=rig_alias419(job->rig,job->n);
    if(slot->indices)skin_cached95+=job->n;
    return slot->indices;
}
static void skin_release95(void){
    for(unsigned i=0;i<320;i++)free(skin_cache95[i].indices);
    memset(skin_cache95,0,sizeof skin_cache95);skin_cached95=0;
}
static unsigned skin_skipped95,skin_reused95,skin_weights95;

/* Readiness and cancellation contend on the same state. A worker whose
   job was cancelled never evaluates that actor. A job that became ready
   while the renderer attempted cancellation is usable immediately. */
static unsigned skin_consume019(unsigned *state){
    unsigned expected=sched015_state(state);
    if(expected!=SKIN019_PENDING)return expected;
    if(__atomic_compare_exchange_n(state,&expected,SKIN019_CANCELLED,0,
                                   __ATOMIC_ACQ_REL,__ATOMIC_ACQUIRE))return SKIN019_CANCELLED;
    return expected;
}

static unsigned skin80_stop91;
static int skin_thread80(SceSize size,void *arg){
    (void)size;(void)arg;
    for(;;){
        if(sceKernelWaitSema(skin80.request,1,NULL)<0)break;
        if(__atomic_load_n(&skin80_stop91,__ATOMIC_ACQUIRE))break;
        if(!sched015_change(&skin80.state,SCHED015_QUEUED,SCHED015_RUNNING))continue;
        unsigned built95=0;
        for(unsigned j=0;j<skin80.count;j++){
            SkinJob80 *job=&skin80.jobs[j];
            if(!sched015_change(&job->state,SKIN019_PENDING,SKIN019_RUNNING))continue;
            const unsigned char *p=job->rig;
            vita2d_texture_vertex *out=skin80.result+job->first;
            const uint16_t *alias95=skin_alias95(job,&built95);
            job->reused95=job->weights95=0;
            unsigned i=0;
            for(;i<job->n;i++){
                unsigned n=model_u32(p);p+=4;
                float xyz[3]={0};
                if(alias95&&alias95[i]<i){
                    const vita2d_texture_vertex *old=out+alias95[i];
                    xyz[0]=old->x;xyz[1]=old->y;xyz[2]=old->z;
                    ++job->reused95;job->weights95+=n;
                }else rig_position419(p,n,job->bones,xyz);
                if(!isfinite(xyz[0])||!isfinite(xyz[1])||!isfinite(xyz[2]))break;
                out[i]=(vita2d_texture_vertex){xyz[0],xyz[1],xyz[2],
                    job->uv83?job->uv83[2*i]/1024.f:0.f,job->uv83?job->uv83[2*i+1]/1024.f:0.f};p+=20*n;
            }
            sched015_release(&job->state,i==job->n?SKIN019_READY:SKIN019_FAILED);
        }
        sched015_release(&skin80.state,SCHED015_IDLE);
    }
    sched015_release(&skin80.state,SCHED015_STOPPED);
    skin_release95();
    return 0;
}
static int init_skin80(void){
    if(skin80.thread)return skin80.thread>0;
    skin80.thread=-1;
    int s=sceKernelCreateSema("P2BonesJob80",0,0,1,NULL);
    if(s<0)return 0;
    skin80.request=s;
    int t=sched015_new_thread("P2Skin80",skin_thread80,48*1024,SCHED015_ALL,&skin_mask015);
    if(t<0){
        sceKernelDeleteSema(s);runtime_console_line("SKIN80 serial");return 0;
    }
    skin_original_mask019=sceKernelGetThreadCpuAffinityMask(t);
    skin80.thread=t;runtime_console_line("SKIN80 worker ready");return 1;
}
static void queue_skin80(void){
    const SkinView95 view95=skin_view95;
    skin_view95.valid=0;
    memset(current_skin80,0,sizeof current_skin80);
    if(!num_actors||skin80.thread<0)return;
    const unsigned state=sched015_state(&skin80.state);
    if(state!=SCHED015_IDLE){
#if P2_DEV29
        if(sched015_busy(state))++skin_work015.busy;
#endif
        return;
    }
    unsigned n=0,verts=0;
    for(unsigned i=0;i<num_actors&&n<SKIN_JOBS80;i++){
        const SceneActor *a=&actors[i];
        if(!(a->flags&2u)||!a->bones||!a->bone_count||a->bone_count>SKIN_BONES80)continue;
        const ActorMesh25 *m=model_lookup25(a->model);
        if(!m||!m->rig||m->bones!=a->bone_count||m->n>SKIN_VERTS80-verts)continue;
        if(view95.valid&&!skin_visible95(a,view95.eye,view95.f,view95.right,view95.up)){
            ++skin_skipped95;continue;
        }
        SkinJob80 *job=&skin80.jobs[n++];
        job->mesh95=(unsigned)(m-model_meshes);
        memcpy(job->bones,a->bones,12*m->bones*sizeof(float));
        job->rig=m->rig;job->uv83=m->uv83;job->first=verts;job->n=m->n;
        __atomic_store_n(&job->state,SKIN019_PENDING,__ATOMIC_RELAXED);
        current_skin80[i]=job;
        verts+=m->n;
    }
    if(!n)return;
    skin80.count=n;
    if(!init_skin80()){
        memset(current_skin80,0,sizeof current_skin80);
        return;
    }
    sched019_skin_affinity(skin80.thread);
    if(!sched015_submit(&skin80.state,SCHED015_IDLE,skin80.request)){
        memset(current_skin80,0,sizeof current_skin80);
        return;
    }
    skin_window019.sent+=n;
#if P2_DEV29
    skin_work015.sent+=n;
#endif
    skin_sent80+=n;
}
static const vita2d_texture_vertex *skin_ready80(const SceneActor *a,const ActorMesh25 *m){
    SkinJob80 *job=current_skin80[a-actors];
    if(!job||job->rig!=m->rig||job->n!=m->n){
        ++skin_missed80;return NULL;
    }
    const unsigned state=skin_consume019(&job->state);
    if(state!=SKIN019_READY){
        if(state==SKIN019_CANCELLED||state==SKIN019_RUNNING){
            ++skin_window019.late;
#if P2_DEV29
            ++skin_work015.late;
            if(state==SKIN019_CANCELLED)++skin_window019.cancelled;
            else ++skin_window019.running;
#endif
        }
        ++skin_missed80;return NULL;
    }
#if P2_DEV29
    ++skin_work015.used;
#endif
    skin_reused95+=job->reused95;skin_weights95+=job->weights95;
    ++skin_used80;skin_verts80+=m->n;return skin80.result+job->first;
}
static void report_skin80(void){
    char line[132];snprintf(line,sizeof line,"SKIN80 sent=%u used=%u fallback=%u vertices=%u",
        skin_sent80,skin_used80,skin_missed80,skin_verts80);
    runtime_console_line(line);
    skin_sent80=skin_used80=skin_missed80=skin_verts80=0;
    snprintf(line,sizeof line,"SKIN95 outside=%u reused=%u weights_saved=%u",
        skin_skipped95,skin_reused95,skin_weights95);
    runtime_console_line(line);
    skin_skipped95=skin_reused95=skin_weights95=0;
}

#if P2_DEV29
static unsigned faces0112[2];
static void report_faces0112(void){
    if(!faces0112[0]&&!faces0112[1])return;
    char line[96];
    snprintf(line,sizeof line,"LIPS0112 draws_body_vm=%u draws_body_lod=%u",faces0112[0],faces0112[1]);
    runtime_console_line(line);
    faces0112[0]=faces0112[1]=0;
}
#endif

static void draw_face0112(const ActorMesh25 *m,const SceneActor *a,const float *wvp,unsigned body_lod){
    const vita2d_texture_vertex *vertices=m->vertices;
    // Never use the pose of a missing model on the body's default head.
    if(m->key==a->head_model && m->rig && a->head_bones && m->bones==a->head_bone_count){
        const unsigned bytes=m->n*sizeof(vita2d_texture_vertex);
        if(vita2d_pool_free_space()>bytes+196640u){
            vita2d_texture_vertex *v=vita2d_pool_memalign(bytes,16);
            if(v){
                const unsigned char *p=m->rig;
                for(unsigned i=0;i<m->n;i++){
                    unsigned n=model_u32(p);p+=4;
                    float pos[3]={0};
                    rig_position419(p,n,a->head_bones,pos);p+=20*n;
                    if(!isfinite(pos[0])||!isfinite(pos[1])||!isfinite(pos[2])){
                        model_pass70(m,vertices,a->head_skin,a->head_skin1,wvp);
                        return;
                    }
                    v[i]=(vita2d_texture_vertex){pos[0],pos[1],pos[2],
                        m->uv83?m->uv83[2*i]/1024.f:m->vertices[i].u,
                        m->uv83?m->uv83[2*i+1]/1024.f:m->vertices[i].v};
                }
                vertices=v;
#if P2_DEV29
                ++faces0112[body_lod];
#endif
            }
        }
    }
    model_pass70(m,vertices,a->head_skin,a->head_skin1,wvp);
}

static int model_physics26(const ActorMesh25 *m,const SceneActor *a){
    if(!m||!m->rig||!a->bones||!a->bone_count||a->bone_count!=m->bones)return 0;
    const unsigned bytes=m->n*sizeof(vita2d_texture_vertex);
    if(vita2d_pool_free_space()<=bytes+196640u)return 0;
    for(unsigned i=0;i<12*m->bones;i++)if(!isfinite(a->bones[i]))return 0;
    vita2d_texture_vertex *v=vita2d_pool_memalign(bytes,16);
    if(!v)return 0;
    const vita2d_texture_vertex *ready80=skin_ready80(a,m);
    if(ready80&&m->uv83){
        memcpy(v,ready80,bytes);
    }else if(ready80){
        for(unsigned i=0;i<m->n;i++)
            v[i]=(vita2d_texture_vertex){ready80[i].x,ready80[i].y,ready80[i].z,m->vertices[i].u,m->vertices[i].v};
    }else{
    const uint16_t *alias=model_alias419(m);
    const unsigned char *p=m->rig;
    unsigned saved=0,weights_saved=0;
    for(unsigned i=0;i<m->n;i++){
        unsigned n=model_u32(p);p+=4;
        float pos[3]={0};
        if(alias&&alias[i]<i){
            const vita2d_texture_vertex *old=v+alias[i];
            pos[0]=old->x;pos[1]=old->y;pos[2]=old->z;
            saved++;weights_saved+=n;
        }else{
            rig_position419(p,n,a->bones,pos);
            if(!isfinite(pos[0])||!isfinite(pos[1])||!isfinite(pos[2]))return 0;
        }
        p+=20*n;
        v[i]=(vita2d_texture_vertex){pos[0],pos[1],pos[2],
            m->uv83?m->uv83[2*i]/1024.f:m->vertices[i].u,
            m->uv83?m->uv83[2*i+1]/1024.f:m->vertices[i].v};
    }
    if(rig_active419){
        rig_vertices419+=m->n;
        rig_saved419+=saved;
        rig_weights419+=weights_saved;
    }
    }
    model_pass70(m,v,a->skin,0,_vita2d_ortho_matrix);
    held58(a);
    if(!m->head||(a->flags&1u))return 1;
    const ActorMesh25 *head=model_lookup25(a->head_model);
    if(!head||head->frames!=1)head=model_lookup25(m->head);
    if(!head||head->frames!=1)return 1;
    const float *f=a->bones+12*m->head_bone;
    float wvp[16];
    for(int i=0;i<4;i++){
        float x=_vita2d_ortho_matrix[i],y=_vita2d_ortho_matrix[4+i],z=_vita2d_ortho_matrix[8+i];
        float axes[3];
        for(int j=0;j<3;j++){
            const float *b=f+3+3*j;
            axes[j]=x*b[0]+y*b[1]+z*b[2];
        }
        for(int j=0;j<3;j++){
            const float *b=m->head_inv+3*j;
            wvp[4*j+i]=axes[0]*b[0]+axes[1]*b[1]+axes[2]*b[2];
        }
        wvp[12+i]=_vita2d_ortho_matrix[12+i]+x*f[0]+y*f[1]+z*f[2];
    }
    draw_face0112(head,a,wvp,0);return 1;
}
static int model_draw(const SceneActor *a,float time){
    const ActorMesh25 *m=model_lookup25(a->model);
    if((a->flags&2u) && (model_physics26(m,a) || !(a->flags&8u)))return 1;
    if(!m||!isfinite(a->scale)||a->scale<=0||a->scale>32)return 0;
    const vita2d_texture_vertex *vertices=m->vertices;
    Pose26 pose={0};
    if(m->frames>1&&!(a->flags&4u)){
        pose=pose26(a,time,m->frames);
        vertices=morph26(m,&pose);
    }
    float c=cosf(a->yaw),s=sinf(a->yaw),p=sinf(a->pitch),q=cosf(a->pitch);
    float r=sinf(a->roll),t=cosf(a->roll),k=a->scale;
    float wvp[16];
    for(int i=0;i<4;i++){
        float x=_vita2d_ortho_matrix[i],y=_vita2d_ortho_matrix[4+i],z=_vita2d_ortho_matrix[8+i];
        wvp[i]=(x*c*q+y*s*q+z*p)*k;
        wvp[4+i]=(x*(r*p*c-t*s)+y*(r*p*s+t*c)-z*r*q)*k;
        wvp[8+i]=(-x*(t*p*c+r*s)+y*(r*c-t*p*s)+z*t*q)*k;
        wvp[12+i]=_vita2d_ortho_matrix[12+i]+x*a->x+y*a->y+z*a->z;
    }
    if(a->kind==2){
        for(int column=0;column<3;column++)
            for(int i=0;i<4;i++)wvp[4*column+i]*=a->pickup_scale[column];
    }
    model_pass70(m,vertices,a->skin,0,wvp);

    if(m->head&&!(a->flags&1u)){
        const ActorMesh25 *head=model_lookup25(a->head_model);
        if(!head||head->frames!=1)head=model_lookup25(m->head);
        if(head){
            float v[3];
            for(int j=0;j<3;j++)v[j]=blend26(pose,m->socket[pose.a][j],m->socket[pose.b][j],
                m->socket[pose.c][j],m->socket[pose.d][j]);
            for(int i=0;i<4;i++)wvp[12+i]+=v[0]*wvp[i]+v[1]*wvp[4+i]+v[2]*wvp[8+i];
            draw_face0112(head,a,wvp,1);
        }
    }
    return 1;
}





extern void view_prepare513(const char *root);
static SceUID weapon_worker513=-1;
static int weapon_decode513(SceSize size,void *arg){
    (void)size;(void)arg;
    int rc=sceKernelChangeThreadCpuAffinityMask(sceKernelGetThreadId(),SCE_KERNEL_CPU_MASK_SYSTEM);
    core_note512("weapons",rc);
    view_prepare513(root500());
    return 0;
}
void weapons_start513(void){
    if(weapon_worker513>=0)return;
    weapon_worker513=sceKernelCreateThread("P2WeaponRead",weapon_decode513,0x10000110,768*1024,0,0,NULL);
    if(weapon_worker513>=0 && sceKernelStartThread(weapon_worker513,0,NULL)<0){
        sceKernelDeleteThread(weapon_worker513);weapon_worker513=-1;
    }
}
void weapons_join513(void){
    if(weapon_worker513<0)return;
    uint64_t t=sceKernelGetProcessTimeWide();
    int status=0;
    if(sceKernelWaitThreadEnd(weapon_worker513,&status,NULL)<0)return;
    sceKernelDeleteThread(weapon_worker513);weapon_worker513=-1;
    char line[96];snprintf(line,sizeof line,"CACHE513 weapon_join_ms=%u",(unsigned)((sceKernelGetProcessTimeWide()-t)/1000));
    runtime_console_line(line);
}
